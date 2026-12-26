#!/usr/bin/env bash
# Build the `rooms` Buk, version 1.0 (DEC-137, DEC-138; PH-4 step 3, part 3b):
#
#   forge check, forge test, forge pack, forge sign and forge verify.
#
# The tests are the scenarios the Buk ships (tests/shipped.yaml: SCN-701 … SCN-704 and
# SCN-706) and the tests on the installed fixture (tests/rooms.yaml,
# tests/concurrency.yaml): `forge test` runs the shipped ones on a VAE in which the packed
# archive is installed, `forge verify` again.
#
# The archive, the publisher document and the verification record are written to dist/
# (not committed). The build is reproducible: the same sources give the same archive
# root, which is printed at the end.
#
#   FORGE=<path to forge>   use this binary instead of building crates/ubos-forge
#   AT=<instant>            the instant of forge verify (default 2026-01-01T00:00:00.000000Z)
#   DATABASE=<connection>   also run forge test on PostgreSQL, e.g.
#                           "host=127.0.0.1 user=u dbname=d" (the password in PGPASSWORD)
set -euo pipefail
cd "$(dirname "$0")"
ROOT=$(cd ../.. && pwd)
AT=${AT:-2026-01-01T00:00:00.000000Z}
if [ -z "${FORGE:-}" ]; then
  (cd "$ROOT" && CARGO_PROFILE_DEV_DEBUG=0 cargo build --quiet --locked -p ubos-forge --bin forge)
  FORGE=$ROOT/target/debug/forge
fi

mkdir -p dist
rm -f dist/rooms-*.buk dist/rooms-*.verification.json dist/publisher.json dist/verifier.json
for v in 1.0; do
  echo "== rooms $v =="
  "$FORGE" check "v$v"
  "$FORGE" test "v$v"
  if [ -n "${DATABASE:-}" ]; then
    "$FORGE" test "v$v" --backend postgres --database "$DATABASE"
  fi
  "$FORGE" pack "v$v" --out "dist/rooms-$v.0.buk"
  "$FORGE" sign "dist/rooms-$v.0.buk" --key keys/demo-publisher.key --publisher dist/publisher.json
  "$FORGE" verify "dist/rooms-$v.0.buk" --publishers dist/publisher.json \
    --key keys/demo-verifier.key --did did:web:verifier.rooms.ubos.example --verifier dist/verifier.json \
    --at "$AT" --out "dist/rooms-$v.0.verification.json"
done

echo "== built =="
for v in 1.0; do
  python3 - "dist/rooms-$v.0.buk" <<'PY'
import json, sys
a = json.load(open(sys.argv[1]))
print(f"{sys.argv[1]}: {a['manifest']['name']} {a['manifest']['version']} root {a['root']}")
PY
done
