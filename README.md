# TaskVault — trust-minimised escrow for agent & human micro-tasks on Stellar (Soroban)

Built for **Stellar Hacks: Full Orbit** (DoraHacks) by **OTCMGrove** / Perpetual Grove Software Engineering and Research (PG-SER).
All code in this repo was written during the submission period (Dec 14 2026, after 11:00 AM ET). License: MIT.

## The problem
AI agents, DAOs and freelancers increasingly buy small pieces of work from each other (label 50 images, write tests, summarise docs). Today either the buyer pays first and risks getting nothing, or the worker delivers first and risks never being paid. For a $5 task nobody will pay a lawyer or a big escrow platform, and an *agent* can't "chase" a silent client.

## The solution
**TaskVault** is a single Soroban contract that holds the payment from the moment a task is posted and releases it by simple, predictable rules:

* **Optimistic payment** — after the worker submits, the poster has a review window (`review_secs`). If the poster says nothing, **anyone** can call `auto_release` and the worker is paid. Silence never traps money.
* **Bounded disputes** — the poster can `reject`, but only a pre-agreed `arbiter` can split the funds (`resolve`, in basis points). If the arbiter disappears for 7 days, **anyone** can trigger a 50/50 split. Money can never be stuck forever.
* **No worker rug / no poster rug** — poster can cancel only while the task is unclaimed; if a worker misses the deadline, the poster is refunded and the worker gets an `expired` mark.
* **On-chain reputation** — per-address counters (completed, disputes won/lost, expired, rejections) readable by anyone, so an agent can choose counterparties programmatically.
* **Any SEP-41 token** — each task names its own token (XLM, USDC, EURC, PYUSD ...). Results are committed as 32-byte hashes, so the work itself stays off-chain and private.

Who is it for: agent builders (x402/MPP-style agent payments need a "pay when delivered" primitive), small DAOs / bounty programs, and freelancers who work with strangers. It is a building block: front-ends, bots or other contracts can sit on top.

## Architecture
```mermaid
stateDiagram-v2
    [*] --> Open: create_task (funds locked)
    Open --> Claimed: claim (worker)
    Open --> Cancelled: cancel (poster, full refund)
    Open --> Expired: reclaim_unclaimed (after deadline)
    Claimed --> Submitted: submit(result_hash) (worker, before deadline)
    Claimed --> Expired: reclaim_expired (after deadline, refund + worker "expired" mark)
    Submitted --> Paid: approve (poster) / auto_release (anyone after review window)
    Submitted --> Disputed: reject (poster, inside review window)
    Disputed --> Resolved: resolve(worker_bps) (arbiter)
    Disputed --> Resolved: settle_stale_dispute (anyone, 7 days, 50/50)
```
```
 poster ──create_task(token, amount)──►┌────────────────────────┐
 worker ──claim / submit(hash)────────►│   TaskVault contract    │──transfer──► worker / poster
 arbiter ─resolve(bps)────────────────►│ tasks + reputation (SC) │
 anyone ──auto_release / settle_stale─►└───────────┬────────────┘
                                                   │ SEP-41 token interface
                                         native XLM SAC / USDC / any token
```
Single contract crate: `contracts/task-vault` (`src/lib.rs` contract, `src/test.rs` tests). No admin keys, no upgrade hooks, no fees, no global config, so no privileged party can touch escrowed funds.

## Contract API
| function | who signs | what it does |
|---|---|---|
| `create_task(poster, arbiter, token, amount, deadline, review_secs, spec_hash) -> id` | poster | locks `amount`; `deadline` = unix secs for submission; `review_secs` 1..30 days; arbiter must differ from poster |
| `claim(worker, id)` | worker | first come first served; worker ≠ poster/arbiter; before deadline |
| `submit(worker, id, result_hash)` | assigned worker | commits result hash on/before deadline, starts review window |
| `approve(id)` | poster | pays worker in full |
| `auto_release(id)` | nobody | after `submitted_at + review_secs`, pays worker in full |
| `reject(id)` | poster | inside review window → `Disputed` |
| `resolve(id, worker_bps)` | arbiter | `worker_bps` 0..10000; worker gets `amount*bps/10000` (floor), poster the rest |
| `settle_stale_dispute(id)` | nobody | 7 days after dispute → 50/50 (no win/loss recorded) |
| `cancel(id)` | poster | refund of an unclaimed task |
| `reclaim_expired(id)` | nobody | claimed but undelivered after deadline → refund poster, worker `expired += 1` |
| `reclaim_unclaimed(id)` | nobody | unclaimed after deadline → refund poster |
| `get_task(id)`, `task_count()`, `reputation(who)` | – | views |

Errors (`u32`): 1 InvalidAmount, 2 InvalidDeadline, 3 InvalidReviewWindow, 4 InvalidParties, 5 TaskNotFound, 6 WrongStatus, 7 DeadlinePassed, 8 DeadlineNotPassed, 9 NotAssignedWorker, 10 ReviewWindowClosed, 11 ReviewWindowOpen, 12 InvalidSplit, 13 ArbiterStillActive. Events are emitted for create/claim/submit/dispute/settle.

## Live on Stellar Testnet
* **Contract:** [`CDSIOXZ2F6CO6TRUFJBRDAGIKNSLRE6EFXIOA4FSP3VAC5J6NNZZUH2I`](https://stellar.expert/explorer/testnet/contract/CDSIOXZ2F6CO6TRUFJBRDAGIKNSLRE6EFXIOA4FSP3VAC5J6NNZZUH2I)
* Wasm hash `73fce79d…a889f` — identical to the locally built `task_vault.wasm` (`sha256sum`) and to `stellar contract fetch` of the on-chain code.
* Deploy txs and all 15 demo txs (4 complete task lifecycles, with links): **[DEPLOYMENT.md](DEPLOYMENT.md)**. Examples:
  * create_task #1: [`aa05434d…2a7d`](https://stellar.expert/explorer/testnet/tx/aa05434d0f86de1795f19089c5d27081525187ca5b8825294bf2b8ce7b142a7d)
  * approve #1 (5 XLM paid to worker): [`532c4735…250a`](https://stellar.expert/explorer/testnet/tx/532c4735f636d6b4d00fab71995e1d3f7c3f796946280a34e82193d810a9250a)
  * auto_release #2 (third party triggers payout): [`33784b29…9a4f`](https://stellar.expert/explorer/testnet/tx/33784b29eeaa4bdff1b36d5cd5512b891a926829dd55893b5238aba131269a4f)
  * resolve 70/30 #3: [`dd87c3cb…e8b6`](https://stellar.expert/explorer/testnet/tx/dd87c3cba4a3152e27d18a0d2b2e0efe9e530934246e1e5e1eb02651cddee8b6)
* There is no separate `initialize` — the contract has no admin/config; the first `create_task` creates task #1.

## How to run
Prereqs: Rust stable, `rustup target add wasm32v1-none`, [`stellar` CLI](https://github.com/stellar/stellar-cli) ≥ 23 (built/tested with Rust 1.100, soroban-sdk 30, stellar-cli 30.0.1). No env vars or secrets.

```bash
cargo test                  # 33 tests, offline
stellar contract build      # -> target/wasm32v1-none/release/task_vault.wasm (16 KB)
./scripts/verify.sh         # re-checks every tx in DEPLOYMENT.md against Horizon testnet
./scripts/demo.sh           # THE one-command demo (fresh testnet accounts via Friendbot, ~2 min)
```
`demo.sh` deploys a fresh contract (or uses `CONTRACT_ID=...`), then runs four flows with real testnet transactions and prints stellar.expert links: **A** approve, **B** silent poster → `auto_release` by a third party, **C** reject → arbiter 70/30 split, **D** cancel. It ends by printing task statuses, reputation and that the vault balance is back to 0.

### Manual walkthrough (exact commands)
```bash
stellar keys generate poster  --network testnet --fund
stellar keys generate worker  --network testnet --fund
stellar keys generate arbiter --network testnet --fund
ID=$(stellar contract deploy --wasm target/wasm32v1-none/release/task_vault.wasm --source poster --network testnet)
XLM=$(stellar contract id asset --asset native --network testnet)
SPEC=$(printf 'Summarise 10 docs pages' | sha256sum | cut -d' ' -f1)

stellar contract invoke --id $ID --source poster --network testnet -- create_task \
  --poster $(stellar keys address poster) --arbiter $(stellar keys address arbiter) --token $XLM \
  --amount 50000000 --deadline $(( $(date +%s) + 3600 )) --review_secs 600 --spec_hash $SPEC     # -> 1
stellar contract invoke --id $ID --source worker --network testnet -- claim  --worker $(stellar keys address worker) --id 1
stellar contract invoke --id $ID --source worker --network testnet -- submit --worker $(stellar keys address worker) --id 1 \
  --result_hash $(printf 'my result' | sha256sum | cut -d' ' -f1)
stellar contract invoke --id $ID --source poster --network testnet -- approve --id 1
stellar contract invoke --id $ID --source poster --network testnet --send=no -- reputation --who $(stellar keys address worker)
```

## Tests (33, all passing)
`cargo test` covers: funds locking and id counter; every input validation; claim races/conflicts; submit guards incl. deadline boundary; approve/auto-release timing boundaries (99s vs 100s) and no double pay; reject window; arbiter splits at 0 / 75 / 100% and rounding with conservation of funds (101 stroops @ 33.33%); stale-dispute 50/50 boundary (grace−1 vs grace); cancel/expire/refund paths; reputation counters; task independence; and **authorisation** (approve fails with no signature or the wrong signer, passes with the poster's; recorded auths for claim/submit/reject/resolve). Escrow is a real Stellar Asset Contract inside the tests, not a mock. `cargo clippy --all-targets` is clean.

## Judging criteria mapping (official rubric, 100 pts)
| Criterion | Evidence |
|---|---|
| **Working product (30)** | Builds with one command, 33 passing tests, deployed on testnet with 17 verified transactions (`./scripts/verify.sh`), one-command demo (`./scripts/demo.sh`) that exercises all four settlement paths with real XLM-SAC transfers. On-chain wasm hash equals the local build. |
| **Innovation (25)** | "Silence-pays" optimistic release + permissionless 50/50 fallback means *neither* side and no admin can freeze funds — designed for autonomous agents that cannot chase or lobby. Per-address on-chain reputation derived from settlement outcomes (not self-reported). Hash-committed spec/result keep work private. |
| **Market fit (25)** | Agent-to-agent and DAO micro-bounties ($1–$500) where traditional escrow is too heavy; natural fit with Stellar's low fees, stablecoins (USDC/EURC/PYUSD via SEP-41) and the 2026 agent-payment push (x402/MPP). Generic primitive others can embed. |
| **Code quality (20)** | ~470 lines contract (incl. docs) + ~500 lines tests, typed errors, events, documented state machine, checked arithmetic (`overflow-checks`), TTL management, no admin/upgrade surface, clippy clean, MIT license. |

## Honest limitations / not done
* **Not audited**; testnet only. Do not use with real funds before a review.
* The arbiter is chosen by the poster at creation and is trusted to be neutral; the worker should check the arbiter before `claim` (the arbiter address is public in `get_task`). A multi-arbiter/DAO arbiter is future work.
* No front-end: interaction is via the Stellar CLI / SDKs (kept scope tight and fully verified). No demo video.
* Hashes are not verified on-chain against actual content (by design — content lives off-chain); the parties/arbiter compare them.
* One task = one token and one worker; no partial milestones yet. Reputation counts events; it is not weighted by value.
* The demo identities are throw-away testnet accounts; secret keys live only in the local stellar-cli keystore and are not in this repo.

## Repo layout
```
Cargo.toml  contracts/task-vault/{Cargo.toml,src/lib.rs,src/test.rs}
scripts/demo.sh  scripts/verify.sh   DEPLOYMENT.md  demo-tx-log.md  AGENTS.md  LICENSE
```
