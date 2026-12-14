#![cfg(test)]
extern crate std;

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    Address, BytesN, Env,
};

const AMOUNT: i128 = 10_000_000; // 1 unit with 7 decimals
const T0: u64 = 1_000_000;

struct Ctx {
    env: Env,
    vault: TaskVaultClient<'static>,
    token: TokenClient<'static>,
    poster: Address,
    worker: Address,
    arbiter: Address,
    vault_addr: Address,
}

fn h(env: &Env, b: u8) -> BytesN<32> {
    BytesN::from_array(env, &[b; 32])
}

fn setup() -> Ctx {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(T0);
    let admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(admin);
    let token = TokenClient::new(&env, &sac.address());
    let poster = Address::generate(&env);
    let worker = Address::generate(&env);
    let arbiter = Address::generate(&env);
    StellarAssetClient::new(&env, &sac.address()).mint(&poster, &(AMOUNT * 10));
    let vault_addr = env.register(TaskVault, ());
    let vault = TaskVaultClient::new(&env, &vault_addr);
    Ctx { env, vault, token, poster, worker, arbiter, vault_addr }
}

impl Ctx {
    fn create(&self) -> u64 {
        self.vault.create_task(
            &self.poster,
            &self.arbiter,
            &self.token.address,
            &AMOUNT,
            &(T0 + 1000),
            &100,
            &h(&self.env, 1),
        )
    }
    fn at(&self, t: u64) {
        self.env.ledger().set_timestamp(t);
    }
    fn to_submitted(&self) -> u64 {
        let id = self.create();
        self.vault.claim(&self.worker, &id);
        self.vault.submit(&self.worker, &id, &h(&self.env, 2));
        id
    }
    fn to_disputed(&self) -> u64 {
        let id = self.to_submitted();
        self.vault.reject(&id);
        id
    }
}

// ------------------------------------------------------------------ create

#[test]
fn create_locks_funds_and_stores_task() {
    let c = setup();
    let id = c.create();
    assert_eq!(id, 1);
    assert_eq!(c.vault.task_count(), 1);
    assert_eq!(c.token.balance(&c.vault_addr), AMOUNT);
    assert_eq!(c.token.balance(&c.poster), AMOUNT * 9);
    let t = c.vault.get_task(&id);
    assert_eq!(t.status, Status::Open);
    assert_eq!(t.amount, AMOUNT);
    assert_eq!(t.worker, None);
    assert_eq!(t.spec_hash, h(&c.env, 1));
}

#[test]
fn ids_increment() {
    let c = setup();
    assert_eq!(c.create(), 1);
    assert_eq!(c.create(), 2);
    assert_eq!(c.create(), 3);
    assert_eq!(c.vault.task_count(), 3);
    assert_eq!(c.token.balance(&c.vault_addr), AMOUNT * 3);
}

#[test]
fn create_rejects_bad_inputs() {
    let c = setup();
    let s = h(&c.env, 1);
    let mk = |amount: i128, deadline: u64, review: u64, arb: &Address| {
        c.vault.try_create_task(&c.poster, arb, &c.token.address, &amount, &deadline, &review, &s)
    };
    assert_eq!(mk(0, T0 + 10, 10, &c.arbiter).unwrap_err().unwrap(), Error::InvalidAmount);
    assert_eq!(mk(-5, T0 + 10, 10, &c.arbiter).unwrap_err().unwrap(), Error::InvalidAmount);
    assert_eq!(mk(5, T0, 10, &c.arbiter).unwrap_err().unwrap(), Error::InvalidDeadline);
    assert_eq!(mk(5, T0 + 10, 0, &c.arbiter).unwrap_err().unwrap(), Error::InvalidReviewWindow);
    assert_eq!(
        mk(5, T0 + 10, MAX_REVIEW_SECS + 1, &c.arbiter).unwrap_err().unwrap(),
        Error::InvalidReviewWindow
    );
    assert_eq!(mk(5, T0 + 10, 10, &c.poster).unwrap_err().unwrap(), Error::InvalidParties);
    assert_eq!(c.vault.task_count(), 0);
}

#[test]
fn create_fails_without_balance() {
    let c = setup();
    let broke = Address::generate(&c.env);
    let r = c.vault.try_create_task(
        &broke, &c.arbiter, &c.token.address, &AMOUNT, &(T0 + 10), &10, &h(&c.env, 1),
    );
    assert!(r.is_err());
    assert_eq!(c.vault.task_count(), 0);
}

// ------------------------------------------------------------------- claim

#[test]
fn claim_assigns_worker() {
    let c = setup();
    let id = c.create();
    c.vault.claim(&c.worker, &id);
    let t = c.vault.get_task(&id);
    assert_eq!(t.status, Status::Claimed);
    assert_eq!(t.worker, Some(c.worker.clone()));
}

#[test]
fn claim_is_first_come_only() {
    let c = setup();
    let id = c.create();
    c.vault.claim(&c.worker, &id);
    let other = Address::generate(&c.env);
    assert_eq!(c.vault.try_claim(&other, &id).unwrap_err().unwrap(), Error::WrongStatus);
}

#[test]
fn claim_blocks_conflicts_and_late_claims() {
    let c = setup();
    let id = c.create();
    assert_eq!(c.vault.try_claim(&c.poster, &id).unwrap_err().unwrap(), Error::InvalidParties);
    assert_eq!(c.vault.try_claim(&c.arbiter, &id).unwrap_err().unwrap(), Error::InvalidParties);
    c.at(T0 + 1000);
    assert_eq!(c.vault.try_claim(&c.worker, &id).unwrap_err().unwrap(), Error::DeadlinePassed);
    assert_eq!(c.vault.try_claim(&c.worker, &99).unwrap_err().unwrap(), Error::TaskNotFound);
}

// ------------------------------------------------------------------ submit

#[test]
fn submit_records_hash_and_time() {
    let c = setup();
    let id = c.create();
    c.vault.claim(&c.worker, &id);
    c.at(T0 + 500);
    c.vault.submit(&c.worker, &id, &h(&c.env, 7));
    let t = c.vault.get_task(&id);
    assert_eq!(t.status, Status::Submitted);
    assert_eq!(t.result_hash, Some(h(&c.env, 7)));
    assert_eq!(t.submitted_at, T0 + 500);
}

#[test]
fn submit_guards() {
    let c = setup();
    let id = c.create();
    // not claimed yet
    assert_eq!(
        c.vault.try_submit(&c.worker, &id, &h(&c.env, 2)).unwrap_err().unwrap(),
        Error::WrongStatus
    );
    c.vault.claim(&c.worker, &id);
    // wrong worker
    let imposter = Address::generate(&c.env);
    assert_eq!(
        c.vault.try_submit(&imposter, &id, &h(&c.env, 2)).unwrap_err().unwrap(),
        Error::NotAssignedWorker
    );
    // exactly at deadline is still OK, after is not
    c.at(T0 + 1001);
    assert_eq!(
        c.vault.try_submit(&c.worker, &id, &h(&c.env, 2)).unwrap_err().unwrap(),
        Error::DeadlinePassed
    );
}

#[test]
fn submit_allowed_exactly_at_deadline() {
    let c = setup();
    let id = c.create();
    c.vault.claim(&c.worker, &id);
    c.at(T0 + 1000);
    c.vault.submit(&c.worker, &id, &h(&c.env, 2));
    assert_eq!(c.vault.get_task(&id).status, Status::Submitted);
}

// ------------------------------------------------------ approve / auto-pay

#[test]
fn approve_pays_worker_in_full() {
    let c = setup();
    let id = c.to_submitted();
    c.vault.approve(&id);
    assert_eq!(c.token.balance(&c.worker), AMOUNT);
    assert_eq!(c.token.balance(&c.vault_addr), 0);
    assert_eq!(c.vault.get_task(&id).status, Status::Paid);
    assert_eq!(c.vault.reputation(&c.worker).completed, 1);
}

#[test]
fn approve_only_when_submitted_and_only_once() {
    let c = setup();
    let id = c.create();
    assert_eq!(c.vault.try_approve(&id).unwrap_err().unwrap(), Error::WrongStatus);
    c.vault.claim(&c.worker, &id);
    assert_eq!(c.vault.try_approve(&id).unwrap_err().unwrap(), Error::WrongStatus);
    c.vault.submit(&c.worker, &id, &h(&c.env, 2));
    c.vault.approve(&id);
    assert_eq!(c.vault.try_approve(&id).unwrap_err().unwrap(), Error::WrongStatus);
    assert_eq!(c.token.balance(&c.worker), AMOUNT); // no double pay
}

#[test]
fn auto_release_after_review_window() {
    let c = setup();
    let id = c.to_submitted(); // submitted at T0, review 100s
    c.at(T0 + 99);
    assert_eq!(c.vault.try_auto_release(&id).unwrap_err().unwrap(), Error::ReviewWindowOpen);
    c.at(T0 + 100);
    c.vault.auto_release(&id); // permissionless
    assert_eq!(c.token.balance(&c.worker), AMOUNT);
    assert_eq!(c.vault.get_task(&id).status, Status::Paid);
    assert_eq!(c.vault.reputation(&c.worker).completed, 1);
}

#[test]
fn auto_release_needs_submission() {
    let c = setup();
    let id = c.create();
    assert_eq!(c.vault.try_auto_release(&id).unwrap_err().unwrap(), Error::WrongStatus);
}

// ----------------------------------------------------------------- dispute

#[test]
fn reject_moves_to_dispute_and_counts_rejection() {
    let c = setup();
    let id = c.to_disputed();
    let t = c.vault.get_task(&id);
    assert_eq!(t.status, Status::Disputed);
    assert_eq!(t.disputed_at, T0);
    assert_eq!(c.vault.reputation(&c.poster).rejections, 1);
    assert_eq!(c.token.balance(&c.vault_addr), AMOUNT); // still locked
}

#[test]
fn reject_after_window_fails_and_worker_can_be_paid() {
    let c = setup();
    let id = c.to_submitted();
    c.at(T0 + 100);
    assert_eq!(c.vault.try_reject(&id).unwrap_err().unwrap(), Error::ReviewWindowClosed);
    c.vault.auto_release(&id);
    assert_eq!(c.token.balance(&c.worker), AMOUNT);
}

#[test]
fn resolve_splits_by_basis_points() {
    let c = setup();
    let id = c.to_disputed();
    c.vault.resolve(&id, &7_500);
    assert_eq!(c.token.balance(&c.worker), AMOUNT * 3 / 4);
    assert_eq!(c.token.balance(&c.poster), AMOUNT * 9 + AMOUNT / 4);
    assert_eq!(c.token.balance(&c.vault_addr), 0);
    assert_eq!(c.vault.get_task(&id).status, Status::Resolved);
    let r = c.vault.reputation(&c.worker);
    assert_eq!((r.disputes_won, r.disputes_lost, r.completed), (1, 0, 0));
}

#[test]
fn resolve_zero_refunds_poster_and_marks_loss() {
    let c = setup();
    let id = c.to_disputed();
    c.vault.resolve(&id, &0);
    assert_eq!(c.token.balance(&c.worker), 0);
    assert_eq!(c.token.balance(&c.poster), AMOUNT * 10);
    let r = c.vault.reputation(&c.worker);
    assert_eq!((r.disputes_won, r.disputes_lost), (0, 1));
}

#[test]
fn resolve_full_pays_worker_and_counts_win() {
    let c = setup();
    let id = c.to_disputed();
    c.vault.resolve(&id, &10_000);
    assert_eq!(c.token.balance(&c.worker), AMOUNT);
    assert_eq!(c.vault.reputation(&c.worker).disputes_won, 1);
}

#[test]
fn resolve_guards() {
    let c = setup();
    let id = c.to_submitted();
    assert_eq!(c.vault.try_resolve(&id, &5_000).unwrap_err().unwrap(), Error::WrongStatus);
    c.vault.reject(&id);
    assert_eq!(c.vault.try_resolve(&id, &10_001).unwrap_err().unwrap(), Error::InvalidSplit);
    c.vault.resolve(&id, &5_000);
    assert_eq!(c.vault.try_resolve(&id, &5_000).unwrap_err().unwrap(), Error::WrongStatus);
}

#[test]
fn resolve_rounds_in_favour_of_poster_and_conserves_funds() {
    let c = setup();
    let id = c.vault.create_task(
        &c.poster, &c.arbiter, &c.token.address, &101, &(T0 + 1000), &100, &h(&c.env, 1),
    );
    c.vault.claim(&c.worker, &id);
    c.vault.submit(&c.worker, &id, &h(&c.env, 2));
    c.vault.reject(&id);
    c.vault.resolve(&id, &3_333); // 101*3333/10000 = 33 (floor)
    assert_eq!(c.token.balance(&c.worker), 33);
    assert_eq!(c.token.balance(&c.vault_addr), 0);
    assert_eq!(c.token.balance(&c.poster) + c.token.balance(&c.worker), AMOUNT * 10);
}

#[test]
fn stale_dispute_splits_50_50_after_grace() {
    let c = setup();
    let id = c.to_disputed();
    c.at(T0 + ARBITER_GRACE_SECS - 1);
    assert_eq!(
        c.vault.try_settle_stale_dispute(&id).unwrap_err().unwrap(),
        Error::ArbiterStillActive
    );
    c.at(T0 + ARBITER_GRACE_SECS);
    c.vault.settle_stale_dispute(&id);
    assert_eq!(c.token.balance(&c.worker), AMOUNT / 2);
    assert_eq!(c.token.balance(&c.vault_addr), 0);
    assert_eq!(c.vault.get_task(&id).status, Status::Resolved);
    // fallback is nobody's fault: no win/loss recorded
    let r = c.vault.reputation(&c.worker);
    assert_eq!((r.disputes_won, r.disputes_lost), (0, 0));
}

#[test]
fn stale_settle_only_for_disputes() {
    let c = setup();
    let id = c.to_submitted();
    c.at(T0 + ARBITER_GRACE_SECS * 2);
    assert_eq!(
        c.vault.try_settle_stale_dispute(&id).unwrap_err().unwrap(),
        Error::WrongStatus
    );
}

// ----------------------------------------------------------- cancel/expire

#[test]
fn cancel_refunds_open_task() {
    let c = setup();
    let id = c.create();
    c.vault.cancel(&id);
    assert_eq!(c.token.balance(&c.poster), AMOUNT * 10);
    assert_eq!(c.token.balance(&c.vault_addr), 0);
    assert_eq!(c.vault.get_task(&id).status, Status::Cancelled);
}

#[test]
fn cancel_not_allowed_after_claim() {
    let c = setup();
    let id = c.create();
    c.vault.claim(&c.worker, &id);
    assert_eq!(c.vault.try_cancel(&id).unwrap_err().unwrap(), Error::WrongStatus);
}

#[test]
fn reclaim_expired_refunds_poster_and_marks_worker() {
    let c = setup();
    let id = c.create();
    c.vault.claim(&c.worker, &id);
    c.at(T0 + 1000);
    assert_eq!(c.vault.try_reclaim_expired(&id).unwrap_err().unwrap(), Error::DeadlineNotPassed);
    c.at(T0 + 1001);
    c.vault.reclaim_expired(&id);
    assert_eq!(c.token.balance(&c.poster), AMOUNT * 10);
    assert_eq!(c.vault.get_task(&id).status, Status::Expired);
    assert_eq!(c.vault.reputation(&c.worker).expired, 1);
}

#[test]
fn reclaim_unclaimed_after_deadline() {
    let c = setup();
    let id = c.create();
    c.at(T0 + 1000);
    assert_eq!(c.vault.try_reclaim_unclaimed(&id).unwrap_err().unwrap(), Error::DeadlineNotPassed);
    c.at(T0 + 1001);
    c.vault.reclaim_unclaimed(&id);
    assert_eq!(c.token.balance(&c.poster), AMOUNT * 10);
    assert_eq!(c.vault.get_task(&id).status, Status::Expired);
}

#[test]
fn reclaim_wrong_status() {
    let c = setup();
    let id = c.to_submitted();
    c.at(T0 + 5000);
    assert_eq!(c.vault.try_reclaim_expired(&id).unwrap_err().unwrap(), Error::WrongStatus);
    assert_eq!(c.vault.try_reclaim_unclaimed(&id).unwrap_err().unwrap(), Error::WrongStatus);
}

// ------------------------------------------------------------- reputation

#[test]
fn reputation_defaults_to_zero_and_accumulates() {
    let c = setup();
    assert_eq!(c.vault.reputation(&c.worker), Reputation::default());
    for _ in 0..3 {
        let id = c.to_submitted();
        c.vault.approve(&id);
    }
    assert_eq!(c.vault.reputation(&c.worker).completed, 3);
}

#[test]
fn tasks_are_independent() {
    let c = setup();
    let a = c.create();
    let b = c.create();
    c.vault.claim(&c.worker, &a);
    c.vault.cancel(&b);
    assert_eq!(c.vault.get_task(&a).status, Status::Claimed);
    assert_eq!(c.vault.get_task(&b).status, Status::Cancelled);
    assert_eq!(c.token.balance(&c.vault_addr), AMOUNT);
}

// ------------------------------------------------------------ authorisation

/// A call that lacks the required signature must fail; with the right signer it must pass.
#[test]
fn approve_requires_the_posters_signature() {
    use soroban_sdk::{testutils::{MockAuth, MockAuthInvoke}, IntoVal};
    let c = setup();
    let id = c.to_submitted();
    // Drop every mocked authorisation: nobody has signed anything now.
    c.env.set_auths(&[]);
    assert!(c.vault.try_approve(&id).is_err());
    // A signature from the *worker* (wrong party) is not enough either.
    let wrong = MockAuth {
        address: &c.worker,
        invoke: &MockAuthInvoke {
            contract: &c.vault_addr,
            fn_name: "approve",
            args: (id,).into_val(&c.env),
            sub_invokes: &[],
        },
    };
    assert!(c.vault.mock_auths(&[wrong]).try_approve(&id).is_err());
    assert_eq!(c.vault.get_task(&id).status, Status::Submitted);
    // The poster's signature works.
    let right = MockAuth {
        address: &c.poster,
        invoke: &MockAuthInvoke {
            contract: &c.vault_addr,
            fn_name: "approve",
            args: (id,).into_val(&c.env),
            sub_invokes: &[],
        },
    };
    c.vault.mock_auths(&[right]).approve(&id);
    assert_eq!(c.vault.get_task(&id).status, Status::Paid);
}

#[test]
fn only_poster_can_approve_only_arbiter_can_resolve() {
    let c = setup();
    let id = c.to_submitted();
    c.vault.reject(&id);
    assert_eq!(c.env.auths()[0].0, c.poster);
    c.vault.resolve(&id, &5_000);
    assert_eq!(c.env.auths()[0].0, c.arbiter);
}

#[test]
fn only_worker_can_claim_and_submit() {
    let c = setup();
    let id = c.create();
    c.vault.claim(&c.worker, &id);
    assert_eq!(c.env.auths()[0].0, c.worker);
    c.vault.submit(&c.worker, &id, &h(&c.env, 2));
    assert_eq!(c.env.auths()[0].0, c.worker);
}
