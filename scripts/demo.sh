#!/usr/bin/env bash
# TaskVault end-to-end demo on Stellar TESTNET (free test XLM only).
# Usage:  CONTRACT_ID=C... ./scripts/demo.sh      (deploys a fresh contract if CONTRACT_ID is unset)
# Needs:  stellar CLI >= 23, sha256sum, internet. Creates 3 throw-away testnet identities
#         (poster / worker / arbiter) funded by Friendbot. Keys stay in the stellar-cli keystore.
set -euo pipefail
cd "$(dirname "$0")/.."
NET=testnet
EXPLORER=https://stellar.expert/explorer/testnet/tx
PREFIX=${PREFIX:-pgser}
AMOUNT=${AMOUNT:-50000000}     # 5 XLM in stroops (testnet XLM, no value)
REVIEW=${REVIEW:-20}           # seconds of review window used for the auto-release demo
TXLOG=${TXLOG:-demo-tx-log.md}

for who in poster worker arbiter; do
  stellar keys address "${PREFIX}-$who" >/dev/null 2>&1 || stellar keys generate "${PREFIX}-$who" --network $NET --fund >/dev/null 2>&1
done
POSTER=$(stellar keys address ${PREFIX}-poster)
WORKER=$(stellar keys address ${PREFIX}-worker)
ARBITER=$(stellar keys address ${PREFIX}-arbiter)

if [ -z "${CONTRACT_ID:-}" ]; then
  stellar contract build >/dev/null 2>&1
  CONTRACT_ID=$(stellar contract deploy --wasm target/wasm32v1-none/release/task_vault.wasm \
      --source ${PREFIX}-poster --network $NET 2>/dev/null | tail -1)
fi
TOKEN=$(stellar contract id asset --asset native --network $NET)   # native XLM Stellar Asset Contract
echo "contract=$CONTRACT_ID token(XLM SAC)=$TOKEN"
{ echo "# Demo transaction log ($(date -u +%FT%TZ))"; echo; echo "Contract: \`$CONTRACT_ID\`"; echo; echo "| step | tx |"; echo "|---|---|"; } > "$TXLOG"

# call <identity> <label> <fn> [args...]  -> prints result, logs tx hash
call() {
  local src=$1 label=$2 fn=$3; shift 3
  local out err; err=$(mktemp)
  out=$(stellar contract invoke --id "$CONTRACT_ID" --source "${PREFIX}-$src" --network $NET -- "$fn" "$@" 2>"$err") || { cat "$err" >&2; exit 1; }
  local tx; tx=$(grep -o 'Signing transaction: [0-9a-f]*' "$err" | awk '{print $3}' | tail -1)
  [ -n "$tx" ] && echo "| $label | [\`$tx\`]($EXPLORER/$tx) |" >> "$TXLOG" && echo "  $label -> $out  ($EXPLORER/$tx)"
  [ -z "$tx" ] && echo "  $label -> $out  (read-only)"
  LAST="$out"; rm -f "$err"
}
view() { stellar contract invoke --id "$CONTRACT_ID" --source ${PREFIX}-poster --network $NET --send=no -- "$@" 2>/dev/null; }
hash() { printf '%s' "$1" | sha256sum | cut -d' ' -f1; }
now() { date +%s; }
bal() { stellar contract invoke --id "$TOKEN" --source ${PREFIX}-poster --network $NET --send=no -- balance --id "$1" 2>/dev/null; }

create() { # $1=review_secs $2=spec text
  call poster "create_task($2)" create_task --poster "$POSTER" --arbiter "$ARBITER" --token "$TOKEN" \
     --amount $AMOUNT --deadline $(( $(now) + 3600 )) --review_secs "$1" --spec_hash "$(hash "$2")"
  ID=$LAST
}

echo "== Flow A: happy path (claim -> submit -> approve)"
create 600 "Summarise 10 Stellar docs pages into bullet points"; A=$ID
call worker claim claim --worker "$WORKER" --id "$A"
call worker submit submit --worker "$WORKER" --id "$A" --result_hash "$(hash 'summary v1')"
call poster approve approve --id "$A"

echo "== Flow B: poster goes silent -> anyone calls auto_release after ${REVIEW}s"
create "$REVIEW" "Label 50 images"; B=$ID
call worker claim claim --worker "$WORKER" --id "$B"
call worker submit submit --worker "$WORKER" --id "$B" --result_hash "$(hash 'labels v1')"
echo "  (waiting $((REVIEW+8))s for review window...)"; sleep $((REVIEW+8))
call arbiter "auto_release (called by a third party)" auto_release --id "$B"

echo "== Flow C: dispute -> arbiter splits 70/30"
create 600 "Write unit tests for a parser"; C=$ID
call worker claim claim --worker "$WORKER" --id "$C"
call worker submit submit --worker "$WORKER" --id "$C" --result_hash "$(hash 'tests v1')"
call poster reject reject --id "$C"
call arbiter "resolve 70%" resolve --id "$C" --worker_bps 7000

echo "== Flow D: poster cancels an unclaimed task (full refund)"
create 600 "Translate README to Spanish"; D=$ID
call poster cancel cancel --id "$D"

echo "== Final state"
for t in $A $B $C $D; do echo "task $t: $(view get_task --id "$t" | tr -d '\n' | grep -o '"status":[^,}]*' || true)"; done
echo "worker reputation: $(view reputation --who "$WORKER")"
echo "poster reputation: $(view reputation --who "$POSTER")"
echo "vault XLM balance (should be 0): $(bal "$CONTRACT_ID")"
echo "tx log written to $TXLOG"
