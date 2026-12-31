#!/usr/bin/env sh
# Sensitivity of the properties: run the deliberately wrong variants of a model and check
# that TLC finds a violation of the named property (reports/README.md).
#
# Usage: sh verify/models/mutate.sh approvals|saga [mutation:property ...]
# Runs at the CI bounds. Exits non-zero if a mutation is not detected.
set -e
DIR="$(cd "$(dirname "$0")" && pwd)"
MODEL="$1"
shift
case "$MODEL" in
    approvals) ALL="blind_approval:ApprovedAsSeen keep_approvals:NoStaleApproval
        no_revalidation:NoStaleApproval ignore_expiry:NoExpiredCommit no_sod:SoDHolds
        sod_at_decision_only:SoDHolds ignore_delegator:SoDHolds repeat_approver:SoDHolds
        one_is_enough:ApprovedBeforeCommit split_apply:AppliedOnce
        split_apply:NoEffectBeforeApproval any_head_move:InvalidationJustified" ;;
    saga) ALL="no_attempt_key:AtMostOnce timeout_without_cancel:Accounted
        timeout_without_cancel:EndsClean no_state_cas:Accounted no_state_cas:EndIsFinal
        comp_in_order:Ordered skip_compensation:EndsClean give_up_early:FailedJustified
        no_takeover:Terminates" ;;
    *) echo "no mutations for $MODEL"; exit 2 ;;
esac
JAR="$DIR/.tools/tla2tools-1.7.4.jar"
[ -f "$JAR" ] || { echo "run check.sh first: it downloads TLC"; exit 2; }
STATUS=0
for x in ${*:-$ALL}; do
    M="${x%%:*}"
    P="${x#*:}"
    OUT="$(mktemp -d)"
    CFG="$MODEL.ci.cfg"
    # two compensations need three steps
    [ "$M" = comp_in_order ] && CFG="$MODEL.ci2.cfg"
    sed -e "s/Mutation = \"none\"/Mutation = \"$M\"/" -e '/^INVARIANTS/d' -e '/^PROPERT/d' \
        "$DIR/$CFG" > "$OUT/m.cfg"
    # keeps the state space of "no_state_cas" finite
    [ "$MODEL" = saga ] && echo "CONSTRAINT Bound" >> "$OUT/m.cfg"
    KIND=INVARIANT
    grep -q "^PROPERTIES.*\b$P\b" "$DIR/$CFG" && KIND=PROPERTY
    echo "$KIND $P" >> "$OUT/m.cfg"
    (cd "$DIR" && java -XX:+UseParallelGC -cp "$JAR" tlc2.TLC -workers "${TLC_WORKERS:-auto}" \
        -metadir "$OUT/meta" -config "$OUT/m.cfg" "$MODEL.tla") > "$OUT/tlc.txt" 2>&1 || true
    if grep -qE "Invariant $P is violated|Action property $P is violated|Temporal properties were violated" "$OUT/tlc.txt"; then
        echo "$M: $P violated ($(grep -c '^State ' "$OUT/tlc.txt") states)"
    else
        echo "$M: $P NOT violated"
        grep -v JAVA_TOOL "$OUT/tlc.txt" | tail -5
        STATUS=1
    fi
    [ -n "$KEEP" ] && cp "$OUT/tlc.txt" "$KEEP/$MODEL.$M.$P.txt"
    rm -rf "$OUT"
done
exit $STATUS
