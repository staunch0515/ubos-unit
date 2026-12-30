#!/usr/bin/env sh
# Regenerate all generated files of docs/50-system and validate the volume.
# Run from anywhere; exits non-zero if validation fails.
set -e
DIR="$(cd "$(dirname "$0")" && pwd)"
python3 "$DIR/gen_phase_features.py"
python3 "$DIR/gen_traceability.py"
python3 "$DIR/gen_results.py"
python3 "$DIR/gen_indexes.py"
python3 "$DIR/check_system.py"
python3 "$DIR/check_system.py" --json | python3 -c "import json,sys; r=json.load(sys.stdin); sys.exit(1 if r['errors'] else 0)"
# BPA release build (standard/, DEC-032): vectors from the oracle, clauses, schemas, coverage, manifest
python3 "$DIR/../../standard/tools/genvectors.py"
python3 "$DIR/../../standard/tools/build_release.py"
# Instruction catalogue, error registry and profiles embedded in ubos-runtime (DEC-056)
python3 "$DIR/../../standard/tools/gen_isa_json.py"
# Finance requirements (self-contained folder docs/finance-requirements, own tools)
sh "$DIR/../finance-requirements/tools/regen.sh"
# Leave sample organisation (buks/leave/sample, DEC-110): the expected results must be current
python3 "$DIR/../../buks/leave/sample/tools/expected.py" --check
# Rooms sample organisation (buks/rooms/sample, DEC-138): the expected outcomes must be current
python3 "$DIR/../../buks/rooms/sample/tools/expected.py" --check
# Traceability with evidence (verify/tools, DEC-132 item 4): the accepted PH-2 report and the PH-3
# report must be current and their inputs sound — evidence paths exist, the regression runs they
# name passed. Standard library only, no build, no database, under a second each.
python3 "$DIR/../../verify/tools/trace_ph2.py" --check
python3 "$DIR/../../verify/tools/trace_ph3.py" --check
# No line of the Web client, the node or the kernel names a business package (MET-BIZ-008; SCN-707
# A3): the names the Buks under buks/ declare are searched in the tracked sources. Standard
# library only, no build, about a second.
python3 "$DIR/../../verify/tools/package_scan.py" --check
# Buk developer reference (docs/buk-reference, DEC-147): the keyword inventory extracted
# from the source of Forge and the kernel must be current, every keyword must be explained
# in its chapter, the quoted blocks must stand in the examples, and — when a Forge binary
# has been built — every example must pass `forge check` and `forge test`. Standard
# library only; without the binary the examples are skipped (CI runs them in the job that
# builds Forge).
python3 "$DIR/../buk-reference/tools/inventory.py" --check
if [ -x "$DIR/../../target/debug/forge" ]; then
  python3 "$DIR/../buk-reference/tools/check_reference.py" --forge "$DIR/../../target/debug/forge"
else
  python3 "$DIR/../buk-reference/tools/check_reference.py"
fi
