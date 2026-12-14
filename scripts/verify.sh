#!/usr/bin/env bash
# Re-checks every transaction hash listed in the given markdown file(s) against Horizon (testnet)
# and prints OK/FAIL per hash. Default: DEPLOYMENT.md
set -uo pipefail
cd "$(dirname "$0")/.."
files=("${@:-DEPLOYMENT.md}")
fail=0; n=0
for h in $(grep -ohE '/tx/[0-9a-f]{64}' "${files[@]}" | cut -d/ -f3 | sort -u); do
  r=$(curl -s "https://horizon-testnet.stellar.org/transactions/$h")
  ok=$(printf '%s' "$r" | grep -o '"successful": *[a-z]*' | head -1 | awk '{print $2}')
  ledger=$(printf '%s' "$r" | grep -E '^  "ledger": [0-9]+' | head -1 | tr -dc '0-9')
  n=$((n+1))
  if [ "$ok" = "true" ]; then echo "OK    $h ledger=$ledger"; else echo "FAIL  $h"; fail=$((fail+1)); fi
done
echo "$((n-fail))/$n transactions confirmed successful on Stellar testnet"
exit $fail
