#!/usr/bin/env sh
# Model-check the formal models with TLC (VER-FORM-0001..0004, -0100, -0101; EXIT-0-02, EXIT-1-07,
# EXIT-2-02).
#
# Usage: sh verify/models/check.sh [ci|full] [model ...]
#   ci   - reduced bounds from <model>.ci.cfg and <model>.ci2.cfg, used by CI (a few minutes)
#   full - the bounds of the verification items from <model>.cfg (see reports/)
# Models default to: commit_cas merge timeline group_commit approvals saga.
# Needs Java 11 or later. TLC is downloaded once into verify/models/.tools/ and its
# SHA-256 is verified. Exits non-zero if any property is violated.
set -e
DIR="$(cd "$(dirname "$0")" && pwd)"
MODE="${1:-ci}"
[ $# -gt 0 ] && shift
MODELS="${*:-commit_cas merge timeline group_commit approvals saga}"
TLA_VERSION="1.7.4"
TLA_SHA256="936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88"
JAR="$DIR/.tools/tla2tools-$TLA_VERSION.jar"

if [ ! -f "$JAR" ]; then
    mkdir -p "$DIR/.tools"
    curl -sSfL -o "$JAR.tmp" \
        "https://github.com/tlaplus/tlaplus/releases/download/v$TLA_VERSION/tla2tools.jar"
    echo "$TLA_SHA256  $JAR.tmp" | sha256sum -c - >/dev/null
    mv "$JAR.tmp" "$JAR"
fi

WORKERS="${TLC_WORKERS:-auto}"
STATUS=0
RUNS=""
for m in $MODELS; do
    case "$MODE" in
        ci) RUNS="$RUNS $m:$m.ci.cfg"
            [ -f "$DIR/$m.ci2.cfg" ] && RUNS="$RUNS $m:$m.ci2.cfg" ;;
        full) RUNS="$RUNS $m:$m.cfg" ;;
        *) echo "unknown mode $MODE"; exit 2 ;;
    esac
done
for r in $RUNS; do
    m="${r%%:*}"
    CFG="${r#*:}"
    OUT="$(mktemp -d)"
    echo "== $m ($CFG)"
    if (cd "$DIR" && java -XX:+UseParallelGC -cp "$JAR" tlc2.TLC -workers "$WORKERS" \
            -lncheck final -metadir "$OUT" -config "$CFG" "$m.tla") > "$OUT/tlc.txt" 2>&1 \
        && grep -q "No error has been found" "$OUT/tlc.txt"; then
        grep -E "states generated|depth of the complete" "$OUT/tlc.txt"
        echo "   ok"
    else
        grep -v "JAVA_TOOL_OPTIONS" "$OUT/tlc.txt" | tail -40
        echo "   FAILED"
        STATUS=1
    fi
    rm -rf "$OUT"
done
exit $STATUS
