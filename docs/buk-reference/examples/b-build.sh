#!/usr/bin/env bash
# Build the archives of the examples b-logic, b-ledger and b-upgrade-v1 … -v3
# (docs/buk-reference/09-upgrades.md, 10-external-interfaces.md):
#
#   forge check, forge test, forge pack, forge sign, forge verify for every example;
#   forge verify --previous for b-upgrade 1.1.0 over 1.0.0 and 2.0.0 over 1.1.0.
#
# Usage:  b-build.sh [OUT]            (default OUT: ${TMPDIR:-/tmp}/ubos-b-dist)
#   FORGE=<path to forge>             (default: forge on the PATH)
#
# OUT then holds <name>-<version>.buk, <name>-<version>.verification.json,
# publisher.json and verifier.json: what `ubos-dev-install` and b-upgrade.py take.
# The two keys are made here and are throw-away keys of the example.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=${1:-${TMPDIR:-/tmp}/ubos-b-dist}
FORGE=${FORGE:-forge}
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd)
# a key file is an Ed25519 seed: 64 hexadecimal characters
for k in publisher verifier; do
  [ -f "$OUT/$k.key" ] || head -c 32 /dev/urandom | od -An -v -tx1 | tr -d ' \n' > "$OUT/$k.key"
done
VERIFIER=did:web:verifier.reference.ubos.example

build() {  # build <dir> <name> <version> [previous archive]
  local dir=$HERE/$1 buk=$OUT/$2-$3.buk
  echo "== $2 $3 =="
  "$FORGE" check "$dir" | tail -n 1
  "$FORGE" test "$dir" | tail -n 1
  "$FORGE" pack "$dir" --out "$buk" > /dev/null
  "$FORGE" sign "$buk" --key "$OUT/publisher.key" --publisher "$OUT/publisher.json" > /dev/null
  "$FORGE" verify "$buk" ${4:+--previous "$4"} --publishers "$OUT/publisher.json" \
    --key "$OUT/verifier.key" --did "$VERIFIER" --verifier "$OUT/verifier.json" \
    --out "$OUT/$2-$3.verification.json" | tail -n 1
}

build b-logic b-logic 1.0.0
build b-ledger b-ledger 1.0.0
build b-upgrade-v1 b-upgrade 1.0.0
build b-upgrade-v2 b-upgrade 1.1.0 "$OUT/b-upgrade-1.0.0.buk"
build b-upgrade-v3 b-upgrade 2.0.0 "$OUT/b-upgrade-1.1.0.buk"
echo "archives in $OUT"
