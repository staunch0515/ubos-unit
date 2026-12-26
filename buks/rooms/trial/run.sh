#!/usr/bin/env bash
# The trial of PH-4 part 3a (verify/reports/ph4-3a/README.md), from start to end:
#
#   1. forge check, forge test in memory;
#   2. the upgrade check of finding RM-8 (upgrade.py);
#   3. the trial on a Server in memory (server.py);
#   with DATABASE set, also on PostgreSQL 16:
#   4. forge test — the `concurrent` steps run in parallel, every writer on a connection
#      of its own;
#   5. the control of finding RM-1 (control/unguarded.yaml): the same submissions without
#      the serializable mode — its first test is expected to FAIL, which shows the
#      anomaly, and its second fails on purpose to print the numbers of the guarded race;
#   6. the trial on a Server on PostgreSQL.
#
#   DATABASE="host=127.0.0.1 user=<role> dbname=<database>" PGPASSWORD=… bash run.sh
#
# The role is a member of `ubos_app` (crates/ubos-node/packaging/INSTALL.md, section 3).
#   FORGE=<forge>  SERVER=<ubos-server>   use these binaries instead of building them
#   WORK=<dir>                            working directory (default: a temporary one)
set -euo pipefail
cd "$(dirname "$0")"
ROOT=$(cd ../../.. && pwd)
if [ -z "${FORGE:-}" ] || [ -z "${SERVER:-}" ]; then
  (cd "$ROOT" && CARGO_PROFILE_DEV_DEBUG=0 cargo build --quiet --locked -p ubos-forge --bin forge -p ubos-node --bin ubos-server)
fi
FORGE=${FORGE:-$ROOT/target/debug/forge}
SERVER=${SERVER:-$ROOT/target/debug/ubos-server}
WORK=${WORK:-$(mktemp -d -t rooms-trial-XXXXXX)}
mkdir -p "$WORK"

echo "== forge check =="
"$FORGE" check .
echo "== forge test (memory) =="
"$FORGE" test .
echo "== RM-8: the upgrade check =="
python3 upgrade.py "$FORGE" "$WORK/upgrade"
echo "== the trial on a Server (memory) =="
mkdir -p "$WORK/server-memory"
python3 server.py --binary "$SERVER" --forge "$FORGE" --work "$WORK/server-memory" --report "$WORK/server-memory.json"

if [ -n "${DATABASE:-}" ]; then
  echo "== forge test (PostgreSQL) =="
  "$FORGE" test . --backend postgres --database "$DATABASE"
  echo "== RM-1: the control without the serializable mode (PostgreSQL; FAIL is the expected result) =="
  rm -rf "$WORK/control" && mkdir -p "$WORK/control/tests"
  cp -r forge.toml model logic sheets seed "$WORK/control/"
  cp control/unguarded.yaml "$WORK/control/tests/"
  "$FORGE" test "$WORK/control" --backend postgres --database "$DATABASE" | sed -E 's/"metering":\{[^}]*\{[^}]*\}[^}]*\},//g' | cut -c1-600 || true
  echo "== the trial on a Server (PostgreSQL) =="
  mkdir -p "$WORK/server-postgres"
  python3 server.py --binary "$SERVER" --forge "$FORGE" --work "$WORK/server-postgres" --report "$WORK/server-postgres.json" --database "$DATABASE"
fi
echo "== done: the reports are in $WORK =="
