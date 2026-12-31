--------------------------------- MODULE saga ---------------------------------
(***************************************************************************)
(* The execution of one saga (VER-FORM-0101).                              *)
(*                                                                         *)
(* Verifies: STD-TXN-080, DSN-DVM-564, DSN-DVM-565, DSN-DVM-566,           *)
(*           DSN-NOD-230, FR-TXN-061, FR-TXN-063.                          *)
(*                                                                         *)
(* A coordinator loads the saga object, starts the process of the current  *)
(* step, waits for its outcome and commits the next state of the saga. A   *)
(* coordinator may crash at any point, and another one may take over while *)
(* the first is still working from what it loaded (an expired lease). The  *)
(* process of a step runs on its own: it may commit, fail, vanish in a     *)
(* crash, or commit after its coordinator has given up on it.              *)
(*                                                                         *)
(* The saga object and the target of a step may be in different VAEs, so   *)
(* no commit covers both. An attempt is the key <<phase, step, attempt>>.  *)
(* The target keeps one outcome per attempt, written once and by the first *)
(* writer: "committed", in the commit of the step process itself, "failed",*)
(* or "cancelled" by a coordinator whose timeout passed. A coordinator     *)
(* leaves an attempt only with its recorded outcome.                       *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Coords,       \* coordinators
          N,            \* number of steps
          MaxAttempts,  \* attempts per step under forward recovery
          MaxCrashes,   \* bound on coordinator crashes
          Mutation      \* "none", or a deliberately wrong variant (reports/README.md)

Steps == 1..N
Ended == {"completed", "compensated", "failed"}
NoCur == <<"none", 0, 0>>
Keys == {"forward"} \X Steps \X (1..MaxAttempts) \cup {"compensate"} \X Steps \X {1}

VARIABLES recovery, \* "backward" or "forward"
          withComp, \* steps that declare a compensation
          obj,      \* the saga object: status, done, comp, cur, ver
          mem,      \* coordinator: on, the object loaded, spawned, gaveUp
          run,      \* step processes in flight: set of <<coordinator, key>>
          out,      \* target: attempt -> outcome, "none" when not recorded
          hist,     \* history: the attempts committed, in order
          crashes

vars == <<recovery, withComp, obj, mem, run, out, hist, crashes>>

\* done: steps 1..done completed; comp: the number of them already compensated, last first.
Fresh == [status |-> "pending", done |-> 0, comp |-> 0, cur |-> NoCur, ver |-> 0]
Off == [on |-> FALSE, obj |-> Fresh, spawned |-> FALSE, gaveUp |-> FALSE]

Init == /\ recovery \in {"backward", "forward"}
        /\ withComp \in SUBSET Steps
        /\ obj = Fresh
        /\ mem = [c \in Coords |-> Off]
        /\ run = {}
        /\ out = [k \in Keys |-> "none"]
        /\ hist = <<>>
        /\ crashes = 0

(* ---- step processes ---- *)

\* The commit of a step process records its outcome; it fails if one exists.
ProcCommit(c, k) ==
    /\ <<c, k>> \in run
    /\ run' = run \ {<<c, k>>}
    /\ IF out[k] = "none" \/ (Mutation = "no_attempt_key" /\ out[k] = "committed")
       THEN /\ out' = [out EXCEPT ![k] = "committed"]
            /\ hist' = Append(hist, k)
       ELSE UNCHANGED <<out, hist>>
    /\ UNCHANGED <<recovery, withComp, obj, mem, crashes>>

ProcFail(c, k) ==
    /\ <<c, k>> \in run
    /\ run' = run \ {<<c, k>>}
    /\ out' = IF out[k] = "none" THEN [out EXCEPT ![k] = "failed"] ELSE out
    /\ UNCHANGED <<recovery, withComp, obj, mem, hist, crashes>>

\* The process vanishes with its node and records nothing.
ProcVanish(c, k) ==
    /\ <<c, k>> \in run
    /\ run' = run \ {<<c, k>>}
    /\ UNCHANGED <<recovery, withComp, obj, mem, out, hist, crashes>>

(* ---- coordinators ---- *)

\* Start, resume after a crash, or take over from a coordinator that may still be working.
Load(c) ==
    /\ ~mem[c].on /\ obj.status \notin Ended
    /\ Mutation = "no_takeover" => crashes = 0
    /\ mem' = [mem EXCEPT ![c] = [on |-> TRUE, obj |-> obj, spawned |-> FALSE, gaveUp |-> FALSE]]
    /\ UNCHANGED <<recovery, withComp, obj, run, out, hist, crashes>>

Crash(c) ==
    /\ mem[c].on /\ crashes < MaxCrashes
    /\ mem' = [mem EXCEPT ![c] = Off]
    /\ crashes' = crashes + 1
    /\ UNCHANGED <<recovery, withComp, obj, run, out, hist>>

\* Start the process of the current attempt unless its outcome is already recorded.
Spawn(c) ==
    LET m == mem[c] IN
    /\ m.on /\ m.obj.cur # NoCur /\ ~m.spawned
    /\ Mutation = "no_attempt_key" \/ out[m.obj.cur] = "none"
    /\ run' = run \cup {<<c, m.obj.cur>>}
    /\ mem' = [mem EXCEPT ![c].spawned = TRUE]
    /\ UNCHANGED <<recovery, withComp, obj, out, hist, crashes>>

\* The timeout of the attempt passes: record it as cancelled unless it has an outcome.
Cancel(c) ==
    LET m == mem[c] IN
    /\ m.on /\ m.spawned /\ ~m.gaveUp /\ out[m.obj.cur] = "none"
    /\ mem' = [mem EXCEPT ![c].gaveUp = TRUE]
    /\ out' = IF Mutation = "timeout_without_cancel" THEN out
              ELSE [out EXCEPT ![m.obj.cur] = "cancelled"]
    /\ UNCHANGED <<recovery, withComp, obj, run, hist, crashes>>

\* The step to compensate next, and the attempt that follows the state b.
CompStep(b) == IF Mutation = "comp_in_order" THEN b.comp + 1 ELSE b.done - b.comp

\* The state after b, where v is the outcome of the current attempt.
NextObj(b, v) ==
    IF b.status = "pending" THEN [b EXCEPT !.status = "running"]
    ELSE IF b.status = "running" THEN
        IF b.done = N THEN [b EXCEPT !.status = "completed"]
        ELSE IF b.cur = NoCur THEN [b EXCEPT !.cur = <<"forward", b.done + 1, 1>>]
        ELSE IF v = "committed" THEN [b EXCEPT !.done = @ + 1, !.cur = NoCur]
        ELSE IF recovery = "backward" THEN
            [b EXCEPT !.status = IF Mutation = "skip_compensation" THEN "compensated" ELSE "compensating",
                      !.cur = NoCur]
        ELSE IF b.cur[3] < MaxAttempts /\ Mutation # "give_up_early"
        THEN [b EXCEPT !.cur = <<"forward", b.done + 1, b.cur[3] + 1>>]
        ELSE [b EXCEPT !.status = "failed", !.cur = NoCur]
    ELSE \* compensating
        IF b.comp = b.done THEN [b EXCEPT !.status = "compensated"]
        ELSE IF CompStep(b) \notin withComp THEN [b EXCEPT !.comp = @ + 1]
        ELSE IF b.cur = NoCur THEN [b EXCEPT !.cur = <<"compensate", CompStep(b), 1>>]
        ELSE IF v = "committed" THEN [b EXCEPT !.comp = @ + 1, !.cur = NoCur]
        ELSE [b EXCEPT !.status = "failed", !.cur = NoCur]

\* Commit the next state of the saga, based on the version loaded. A coordinator whose base
\* moved has been replaced; it drops what it loaded.
Advance(c) ==
    LET m == mem[c]
        v == IF m.obj.cur = NoCur THEN "none"
             ELSE IF out[m.obj.cur] = "none" /\ m.gaveUp THEN "cancelled" ELSE out[m.obj.cur]
        b == [NextObj(m.obj, v) EXCEPT !.ver = obj.ver + 1]
    IN /\ m.on
       /\ m.obj.cur # NoCur => v # "none"
       /\ IF m.obj.ver = obj.ver \/ Mutation = "no_state_cas"
          THEN /\ obj' = b
               /\ mem' = [mem EXCEPT ![c] = IF b.status \in Ended THEN Off
                            ELSE [on |-> TRUE, obj |-> b, spawned |-> FALSE, gaveUp |-> FALSE]]
          ELSE /\ mem' = [mem EXCEPT ![c] = Off]
               /\ UNCHANGED obj
       /\ UNCHANGED <<recovery, withComp, run, out, hist, crashes>>

Next == \/ \E c \in Coords : Load(c) \/ Crash(c) \/ Spawn(c) \/ Cancel(c) \/ Advance(c)
        \/ \E x \in run : \/ ProcCommit(x[1], x[2]) \/ ProcFail(x[1], x[2])
                          \/ ProcVanish(x[1], x[2])

\* A coordinator that can act eventually acts; step processes owe nothing.
Fairness == \A c \in Coords : WF_vars(Load(c)) /\ WF_vars(Spawn(c)) /\ WF_vars(Cancel(c))
                              /\ WF_vars(Advance(c))

Spec == Init /\ [][Next]_vars /\ Fairness

\* Keeps the state space of the wrong variant "no_state_cas" finite.
Bound == obj.ver <= 6 * N + 4

(* ---- properties ---- *)

Committed(ph) == {i \in 1..Len(hist) : hist[i][1] = ph}
StepsOf(ph) == {hist[i][2] : i \in Committed(ph)}

TypeOK == /\ obj.status \in {"pending", "running", "compensating"} \cup Ended
          /\ obj.done \in 0..N /\ obj.comp \in 0..obj.done
          /\ obj.cur \in Keys \cup {NoCur}
          /\ out \in [Keys -> {"none", "committed", "failed", "cancelled"}]

\* A step commits at most once over all its attempts, and so does its compensation.
AtMostOnce == \A i, j \in 1..Len(hist) : i # j => <<hist[i][1], hist[i][2]>> # <<hist[j][1], hist[j][2]>>

\* Steps commit in their order, compensations after them in the reverse order.
Ordered == \A i, j \in 1..Len(hist) : i < j =>
              /\ hist[i][1] = "forward" /\ hist[j][1] = "forward" => hist[i][2] < hist[j][2]
              /\ hist[i][1] = "compensate" =>
                    hist[j][1] = "compensate" /\ hist[i][2] > hist[j][2]

\* The state of the saga accounts for every commit: between attempts the commits are exactly
\* the steps recorded, and during one attempt at most that attempt is ahead of the record.
Accounted ==
    LET F == 1..obj.done
        C == ((obj.done - obj.comp + 1)..obj.done) \cap withComp
        extra == IF obj.cur # NoCur /\ out[obj.cur] = "committed" THEN {obj.cur[2]} ELSE {}
    IN /\ StepsOf("forward") = F \cup (IF obj.cur[1] = "forward" THEN extra ELSE {})
       /\ StepsOf("compensate") = C \cup (IF obj.cur[1] = "compensate" THEN extra ELSE {})

\* How a saga ends: completed with every step, or compensated with nothing left to undo.
EndsClean == /\ obj.status = "completed" => StepsOf("forward") = Steps /\ StepsOf("compensate") = {}
             /\ obj.status = "compensated" =>
                    StepsOf("compensate") = StepsOf("forward") \cap withComp

\* A saga fails only by a failed compensation or by the last attempt of forward recovery.
FailedJustified == obj.status = "failed" =>
    \/ \E s \in Steps : out[<<"compensate", s, 1>>] \in {"failed", "cancelled"}
    \/ /\ recovery = "forward"
       /\ \E s \in Steps : \A a \in 1..MaxAttempts : out[<<"forward", s, a>>] \in {"failed", "cancelled"}

\* Every saga ends, whatever step processes do and wherever coordinators crash.
Terminates == <>(obj.status \in Ended)

\* An ended saga never changes again.
EndIsFinal == [][obj.status \in Ended => obj' = obj]_vars
===============================================================================
