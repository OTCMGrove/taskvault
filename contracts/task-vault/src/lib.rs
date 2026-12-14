#![no_std]
//! # TaskVault
//!
//! Trust-minimised escrow for micro-tasks between a *poster* (a person, a DAO, or an
//! AI agent that needs work done) and a *worker* (a person or an AI agent).
//!
//! Money is locked in the contract when the task is created and can only leave by one of
//! the rules below, so neither side has to trust the other:
//!
//! ```text
//! Open --claim--> Claimed --submit--> Submitted --approve / auto_release--> Paid
//!   |                |                    |
//!   |                |                    +--reject--> Disputed --resolve--> Resolved
//!   |                |                                     +--settle_stale_dispute--> Resolved (50/50)
//!   |                +--reclaim_expired (deadline passed, no work)--> Expired (refund)
//!   +--cancel--> Cancelled (refund)
//! ```
//!
//! Key ideas:
//! * **Optimistic payment** – if the poster stays silent for `review_secs` after the worker
//!   submits, *anyone* can call `auto_release` and the worker is paid. Silence never traps funds.
//! * **Bounded dispute** – a poster can `reject`, but a named `arbiter` must split the funds
//!   (`resolve`). If the arbiter vanishes for 7 days the funds are split 50/50 by anyone.
//! * **On-chain reputation** – per-address counters (completed, disputes won/lost, expired,
//!   rejections) are kept in the contract so agents can pick counterparties programmatically.
//! * **Any SEP-41 token** – each task names its own token (native XLM, USDC, ...).
//!
//! Results are committed as 32-byte hashes (`spec_hash`, `result_hash`), e.g. SHA-256 of the
//! task description and of the delivered artefact, so the actual content can live off-chain.

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, Address, BytesN,
    Env,
};

/// If the arbiter does not resolve a dispute within this many seconds, anyone may settle 50/50.
pub const ARBITER_GRACE_SECS: u64 = 7 * 24 * 60 * 60;
/// Longest allowed review window (30 days).
pub const MAX_REVIEW_SECS: u64 = 30 * 24 * 60 * 60;

const DAY_LEDGERS: u32 = 17_280; // ~5s ledgers
const TTL_THRESHOLD: u32 = 30 * DAY_LEDGERS;
const TTL_EXTEND_TO: u32 = 90 * DAY_LEDGERS;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    InvalidAmount = 1,
    InvalidDeadline = 2,
    InvalidReviewWindow = 3,
    InvalidParties = 4,
    TaskNotFound = 5,
    WrongStatus = 6,
    DeadlinePassed = 7,
    DeadlineNotPassed = 8,
    NotAssignedWorker = 9,
    ReviewWindowClosed = 10,
    ReviewWindowOpen = 11,
    InvalidSplit = 12,
    ArbiterStillActive = 13,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Status {
    /// Funded, waiting for a worker.
    Open,
    /// A worker has claimed it and is working.
    Claimed,
    /// Worker delivered a result hash; poster is reviewing.
    Submitted,
    /// Poster rejected the result; arbiter must split the funds.
    Disputed,
    /// Worker paid in full (approved or auto-released).
    Paid,
    /// Dispute settled by split (arbiter or stale-dispute fallback).
    Resolved,
    /// Poster cancelled before anyone claimed; refunded.
    Cancelled,
    /// Worker missed the deadline; poster refunded.
    Expired,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Task {
    pub id: u64,
    pub poster: Address,
    pub arbiter: Address,
    pub worker: Option<Address>,
    pub token: Address,
    pub amount: i128,
    /// Unix time (seconds) by which the worker must submit.
    pub deadline: u64,
    /// Seconds the poster has to review before `auto_release` becomes callable.
    pub review_secs: u64,
    /// Hash of the task specification (set by poster).
    pub spec_hash: BytesN<32>,
    /// Hash of the delivered result (set by worker).
    pub result_hash: Option<BytesN<32>>,
    pub submitted_at: u64,
    pub disputed_at: u64,
    pub status: Status,
}

/// Per-address track record, readable by anyone via `reputation`.
#[contracttype]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Reputation {
    /// Tasks where this address, as worker, was paid in full.
    pub completed: u32,
    /// Disputes where the worker received at least 50%.
    pub disputes_won: u32,
    /// Disputes where the worker received less than 50%.
    pub disputes_lost: u32,
    /// Tasks this address claimed but did not deliver by the deadline.
    pub expired: u32,
    /// Times this address, as poster, rejected a submission.
    pub rejections: u32,
}

#[contracttype]
enum DataKey {
    Count,
    Task(u64),
    Rep(Address),
}

#[contractevent]
pub struct TaskCreated {
    #[topic]
    pub id: u64,
    pub poster: Address,
    pub token: Address,
    pub amount: i128,
    pub deadline: u64,
}
#[contractevent]
pub struct TaskClaimed {
    #[topic]
    pub id: u64,
    pub worker: Address,
}
#[contractevent]
pub struct ResultSubmitted {
    #[topic]
    pub id: u64,
    pub result_hash: BytesN<32>,
}
#[contractevent]
pub struct TaskSettled {
    #[topic]
    pub id: u64,
    pub status: Status,
    pub to_worker: i128,
    pub to_poster: i128,
}
#[contractevent]
pub struct TaskDisputed {
    #[topic]
    pub id: u64,
}

#[contract]
pub struct TaskVault;

fn load(env: &Env, id: u64) -> Result<Task, Error> {
    let key = DataKey::Task(id);
    let task: Task = env.storage().persistent().get(&key).ok_or(Error::TaskNotFound)?;
    env.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
    Ok(task)
}

fn save(env: &Env, task: &Task) {
    let key = DataKey::Task(task.id);
    env.storage().persistent().set(&key, task);
    env.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

fn rep_of(env: &Env, who: &Address) -> Reputation {
    env.storage().persistent().get(&DataKey::Rep(who.clone())).unwrap_or_default()
}

fn update_rep(env: &Env, who: &Address, f: impl FnOnce(&mut Reputation)) {
    let key = DataKey::Rep(who.clone());
    let mut r = rep_of(env, who);
    f(&mut r);
    env.storage().persistent().set(&key, &r);
    env.storage().persistent().extend_ttl(&key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

fn require_status(task: &Task, s: Status) -> Result<(), Error> {
    if task.status == s {
        Ok(())
    } else {
        Err(Error::WrongStatus)
    }
}

/// Move funds out of the vault, finalise the task and emit the event.
fn settle(
    env: &Env,
    task: &mut Task,
    status: Status,
    to_worker: i128,
) -> Result<(), Error> {
    let to_poster = task.amount - to_worker;
    let client = token::Client::new(env, &task.token);
    let vault = env.current_contract_address();
    if to_worker > 0 {
        let worker = task.worker.clone().ok_or(Error::NotAssignedWorker)?;
        client.transfer(&vault, &worker, &to_worker);
    }
    if to_poster > 0 {
        client.transfer(&vault, &task.poster, &to_poster);
    }
    task.status = status;
    save(env, task);
    TaskSettled { id: task.id, status, to_worker, to_poster }.publish(env);
    Ok(())
}

#[contractimpl]
impl TaskVault {
    /// Create a task and lock `amount` of `token` from `poster` in the vault.
    ///
    /// * `deadline` – unix seconds; worker must `submit` before it.
    /// * `review_secs` – poster's review window after a submission (1 ..= 30 days).
    /// * `arbiter` – neutral third party who splits funds if the poster rejects.
    ///
    /// Returns the new task id (starting at 1).
    #[allow(clippy::too_many_arguments)]
    pub fn create_task(
        env: Env,
        poster: Address,
        arbiter: Address,
        token: Address,
        amount: i128,
        deadline: u64,
        review_secs: u64,
        spec_hash: BytesN<32>,
    ) -> Result<u64, Error> {
        poster.require_auth();
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        if deadline <= env.ledger().timestamp() {
            return Err(Error::InvalidDeadline);
        }
        if review_secs == 0 || review_secs > MAX_REVIEW_SECS {
            return Err(Error::InvalidReviewWindow);
        }
        if arbiter == poster {
            return Err(Error::InvalidParties);
        }

        token::Client::new(&env, &token).transfer(
            &poster,
            env.current_contract_address(),
            &amount,
        );

        let id: u64 = env.storage().instance().get(&DataKey::Count).unwrap_or(0u64) + 1;
        env.storage().instance().set(&DataKey::Count, &id);
        env.storage().instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);

        let task = Task {
            id,
            poster: poster.clone(),
            arbiter,
            worker: None,
            token: token.clone(),
            amount,
            deadline,
            review_secs,
            spec_hash,
            result_hash: None,
            submitted_at: 0,
            disputed_at: 0,
            status: Status::Open,
        };
        save(&env, &task);
        TaskCreated { id, poster, token, amount, deadline }.publish(&env);
        Ok(id)
    }

    /// First worker to call this gets the task. The worker may not be the poster or arbiter.
    pub fn claim(env: Env, worker: Address, id: u64) -> Result<(), Error> {
        worker.require_auth();
        let mut task = load(&env, id)?;
        require_status(&task, Status::Open)?;
        if env.ledger().timestamp() >= task.deadline {
            return Err(Error::DeadlinePassed);
        }
        if worker == task.poster || worker == task.arbiter {
            return Err(Error::InvalidParties);
        }
        task.worker = Some(worker.clone());
        task.status = Status::Claimed;
        save(&env, &task);
        TaskClaimed { id, worker }.publish(&env);
        Ok(())
    }

    /// Worker delivers: commits the hash of the result before the deadline.
    pub fn submit(
        env: Env,
        worker: Address,
        id: u64,
        result_hash: BytesN<32>,
    ) -> Result<(), Error> {
        worker.require_auth();
        let mut task = load(&env, id)?;
        require_status(&task, Status::Claimed)?;
        if task.worker.as_ref() != Some(&worker) {
            return Err(Error::NotAssignedWorker);
        }
        let now = env.ledger().timestamp();
        if now > task.deadline {
            return Err(Error::DeadlinePassed);
        }
        task.result_hash = Some(result_hash.clone());
        task.submitted_at = now;
        task.status = Status::Submitted;
        save(&env, &task);
        ResultSubmitted { id, result_hash }.publish(&env);
        Ok(())
    }

    /// Poster accepts the result: worker is paid in full.
    pub fn approve(env: Env, id: u64) -> Result<(), Error> {
        let mut task = load(&env, id)?;
        task.poster.require_auth();
        require_status(&task, Status::Submitted)?;
        Self::pay_worker(&env, &mut task)
    }

    /// Permissionless: once the review window has elapsed without a rejection, pay the worker.
    pub fn auto_release(env: Env, id: u64) -> Result<(), Error> {
        let mut task = load(&env, id)?;
        require_status(&task, Status::Submitted)?;
        if env.ledger().timestamp() < task.submitted_at + task.review_secs {
            return Err(Error::ReviewWindowOpen);
        }
        Self::pay_worker(&env, &mut task)
    }

    /// Poster rejects the result inside the review window; the arbiter must now split the funds.
    pub fn reject(env: Env, id: u64) -> Result<(), Error> {
        let mut task = load(&env, id)?;
        task.poster.require_auth();
        require_status(&task, Status::Submitted)?;
        let now = env.ledger().timestamp();
        if now >= task.submitted_at + task.review_secs {
            return Err(Error::ReviewWindowClosed);
        }
        task.status = Status::Disputed;
        task.disputed_at = now;
        save(&env, &task);
        update_rep(&env, &task.poster, |r| r.rejections += 1);
        TaskDisputed { id }.publish(&env);
        Ok(())
    }

    /// Arbiter splits a disputed task. `worker_bps` is the worker's share in basis points
    /// (0 = poster gets everything, 10_000 = worker gets everything).
    pub fn resolve(env: Env, id: u64, worker_bps: u32) -> Result<(), Error> {
        let mut task = load(&env, id)?;
        task.arbiter.require_auth();
        require_status(&task, Status::Disputed)?;
        if worker_bps > 10_000 {
            return Err(Error::InvalidSplit);
        }
        let to_worker = task.amount * worker_bps as i128 / 10_000;
        Self::finish_dispute(&env, &mut task, to_worker, worker_bps >= 5_000, true)
    }

    /// Permissionless fallback: if the arbiter is silent for `ARBITER_GRACE_SECS`, split 50/50.
    pub fn settle_stale_dispute(env: Env, id: u64) -> Result<(), Error> {
        let mut task = load(&env, id)?;
        require_status(&task, Status::Disputed)?;
        if env.ledger().timestamp() < task.disputed_at + ARBITER_GRACE_SECS {
            return Err(Error::ArbiterStillActive);
        }
        let to_worker = task.amount / 2;
        Self::finish_dispute(&env, &mut task, to_worker, false, false)
    }

    /// Poster withdraws an unclaimed task and gets the full refund.
    pub fn cancel(env: Env, id: u64) -> Result<(), Error> {
        let mut task = load(&env, id)?;
        task.poster.require_auth();
        require_status(&task, Status::Open)?;
        settle(&env, &mut task, Status::Cancelled, 0)
    }

    /// Permissionless: a claimed task whose deadline passed with no submission refunds the
    /// poster and records an `expired` mark against the worker.
    pub fn reclaim_expired(env: Env, id: u64) -> Result<(), Error> {
        let mut task = load(&env, id)?;
        require_status(&task, Status::Claimed)?;
        if env.ledger().timestamp() <= task.deadline {
            return Err(Error::DeadlineNotPassed);
        }
        if let Some(w) = task.worker.clone() {
            update_rep(&env, &w, |r| r.expired += 1);
        }
        settle(&env, &mut task, Status::Expired, 0)
    }

    /// Permissionless: an *open* task nobody claimed before its deadline refunds the poster.
    pub fn reclaim_unclaimed(env: Env, id: u64) -> Result<(), Error> {
        let mut task = load(&env, id)?;
        require_status(&task, Status::Open)?;
        if env.ledger().timestamp() <= task.deadline {
            return Err(Error::DeadlineNotPassed);
        }
        settle(&env, &mut task, Status::Expired, 0)
    }

    // ---------------------------------------------------------------- views

    pub fn get_task(env: Env, id: u64) -> Result<Task, Error> {
        load(&env, id)
    }

    pub fn task_count(env: Env) -> u64 {
        env.storage().instance().get(&DataKey::Count).unwrap_or(0)
    }

    pub fn reputation(env: Env, who: Address) -> Reputation {
        rep_of(&env, &who)
    }

    // ------------------------------------------------------------- internals

    fn pay_worker(env: &Env, task: &mut Task) -> Result<(), Error> {
        let amount = task.amount;
        if let Some(w) = task.worker.clone() {
            update_rep(env, &w, |r| r.completed += 1);
        }
        settle(env, task, Status::Paid, amount)
    }

    fn finish_dispute(
        env: &Env,
        task: &mut Task,
        to_worker: i128,
        worker_won: bool,
        count_rep: bool,
    ) -> Result<(), Error> {
        if count_rep {
            if let Some(w) = task.worker.clone() {
                update_rep(env, &w, |r| {
                    if worker_won {
                        r.disputes_won += 1
                    } else {
                        r.disputes_lost += 1
                    }
                });
            }
        }
        settle(env, task, Status::Resolved, to_worker)
    }
}

#[cfg(test)]
mod test;
