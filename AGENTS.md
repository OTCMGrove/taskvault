# Run instructions (for judges and agents)
Prereqs: Rust stable + `rustup target add wasm32v1-none`, `stellar` CLI >= 23 (tested 30.0.1). No secrets or env vars are needed.

    cargo test                      # 33 unit/integration tests, no network
    ./scripts/verify.sh             # re-check every tx hash in DEPLOYMENT.md on Horizon testnet
    ./scripts/demo.sh               # THE demo: new testnet identities + 4 task flows (~2 min, free test XLM)
    CONTRACT_ID=CDSI...UH2I ./scripts/demo.sh   # same, against the already-deployed contract

See README.md for details.
