#!/usr/bin/env bash
# Re-tests the SUNAT BETA daily-summary free-amount cases.
#
# Run after 2027-01-01, when catalog 11 is expected to accept instructions
# 06-09 (free taxed, exonerated, unaffected and exported). Instruction 05
# remains available only until 2026-12-31; the example skips it afterwards.
#
# Required environment variables:
#   GREENTER_PFX, GREENTER_PFX_PASSWORD
#   GREENTER_SOL_RUC, GREENTER_SOL_USER, GREENTER_SOL_PASSWORD
set -euo pipefail

required=(
  GREENTER_PFX
  GREENTER_PFX_PASSWORD
  GREENTER_SOL_RUC
  GREENTER_SOL_USER
  GREENTER_SOL_PASSWORD
)
for name in "${required[@]}"; do
  if [[ -z "${!name:-}" ]]; then
    echo "missing required environment variable: $name" >&2
    exit 1
  fi
done

cd "$(dirname "$0")/.."

for case in free05 free06 free07 free08 free09; do
  echo "== $case =="
  GREENTER_BETA_CASE="$case" cargo run --quiet --example beta_r2
done
