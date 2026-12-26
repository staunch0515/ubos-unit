#!/usr/bin/env bash
# Build the `leave` Buk, versions 1.0, 1.1 (DEC-111, PH-2 step 22a), 2.0 (DEC-120,
# PH-3 step 4) and 2.1 (DEC-138, PH-4 step 2; its first batch, part 2a — 2.1 is released
# once, after part 2e):
#
#   forge check, forge test, forge pack, forge sign and forge verify for every version,
#   then forge verify --previous for 1.1 (the upgrade from 1.0), for 2.0 (the upgrade
#   from 1.1) and for 2.1 (the upgrade from 2.0): lenses and scenarios.
#
# The tests of 2.0 and 2.1 are the scenarios the Buk ships (tests/shipped.yaml): `forge
# test` runs them on a VAE in which the packed archive is installed, `forge verify` again.
#
# The archives, the publisher document and the verification records are written to
# dist/ (not committed). The build is reproducible: the same sources give the same
# archive roots, which are printed at the end.
#
#   FORGE=<path to forge>   use this binary instead of building crates/ubos-forge
#   AT=<instant>            the instant of forge verify (default 2026-01-01T00:00:00.000000Z)
set -euo pipefail
cd "$(dirname "$0")"
ROOT=$(cd ../.. && pwd)
AT=${AT:-2026-01-01T00:00:00.000000Z}
if [ -z "${FORGE:-}" ]; then
  (cd "$ROOT" && CARGO_PROFILE_DEV_DEBUG=0 cargo build --quiet --locked -p ubos-forge --bin forge)
  FORGE=$ROOT/target/debug/forge
fi

# Version 1.1 is version 1.0 plus the reason of a request: only these files may differ.
ALLOWED='forge.toml logic/leave.yaml model/leave.yaml model/organisation.yaml tests/reason.yaml'
differing=$({ diff -rq v1.0 v1.1 || true; } | sed -E 's#^Files v1\.0/(.*) and v1\.1/.* differ$#\1#; s#^Only in v1\.[01]/?(.*): (.*)$#\1/\2#; s#^/##' | sort | tr '\n' ' ' | sed 's/ $//')
if [ "$differing" != "$ALLOWED" ]; then
  echo "build: v1.0 and v1.1 differ in [$differing], expected [$ALLOWED]" >&2
  exit 1
fi

# Version 2.1 is version 2.0 with the fixes of PH-4 step 2: only these files may differ.
ALLOWED='forge.toml logic/leave.yaml model/leave.yaml model/organisation.yaml tests/shipped.yaml'
differing=$({ diff -rq v2.0 v2.1 || true; } | sed -E 's#^Files v2\.0/(.*) and v2\.1/.* differ$#\1#; s#^Only in v2\.[01]/?(.*): (.*)$#\1/\2#; s#^/##' | sort | tr '\n' ' ' | sed 's/ $//')
if [ "$differing" != "$ALLOWED" ]; then
  echo "build: v2.0 and v2.1 differ in [$differing], expected [$ALLOWED]" >&2
  exit 1
fi

mkdir -p dist
rm -f dist/leave-*.buk dist/leave-*.verification.json dist/publisher.json dist/verifier.json
for v in 1.0 1.1 2.0 2.1; do
  echo "== leave $v =="
  "$FORGE" check "v$v"
  "$FORGE" test "v$v"
  "$FORGE" pack "v$v" --out "dist/leave-$v.0.buk"
  "$FORGE" sign "dist/leave-$v.0.buk" --key keys/demo-publisher.key --publisher dist/publisher.json
  "$FORGE" verify "dist/leave-$v.0.buk" --publishers dist/publisher.json \
    --key keys/demo-verifier.key --did did:web:verifier.leave.ubos.example --verifier dist/verifier.json \
    --at "$AT" --out "dist/leave-$v.0.verification.json"
done
echo "== leave 1.1 as the upgrade of 1.0 =="
"$FORGE" verify dist/leave-1.1.0.buk --previous dist/leave-1.0.0.buk --publishers dist/publisher.json \
  --key keys/demo-verifier.key --did did:web:verifier.leave.ubos.example --verifier dist/verifier.json \
  --at "$AT" --out dist/leave-1.1.0.upgrade.verification.json
echo "== leave 2.0 as the upgrade of 1.1 =="
"$FORGE" verify dist/leave-2.0.0.buk --previous dist/leave-1.1.0.buk --publishers dist/publisher.json \
  --key keys/demo-verifier.key --did did:web:verifier.leave.ubos.example --verifier dist/verifier.json \
  --at "$AT" --out dist/leave-2.0.0.upgrade.verification.json
echo "== leave 2.1 as the upgrade of 2.0 =="
"$FORGE" verify dist/leave-2.1.0.buk --previous dist/leave-2.0.0.buk --publishers dist/publisher.json \
  --key keys/demo-verifier.key --did did:web:verifier.leave.ubos.example --verifier dist/verifier.json \
  --at "$AT" --out dist/leave-2.1.0.upgrade.verification.json

echo "== built =="
for v in 1.0 1.1 2.0 2.1; do
  python3 - "dist/leave-$v.0.buk" <<'PY'
import json, sys
a = json.load(open(sys.argv[1]))
print(f"{sys.argv[1]}: {a['manifest']['name']} {a['manifest']['version']} root {a['root']}")
PY
done
