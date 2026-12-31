------------------------------ MODULE approvals ------------------------------
(***************************************************************************)
(* Approvals and deferred commits on one target branch (VER-FORM-0100).    *)
(*                                                                         *)
(* Verifies: STD-TXN-060, STD-VER-021, STD-LGS-042, DSN-DVM-221, -550,    *)
(*           -551, -741, -746, FR-FLOW-043, FR-FLOW-045.                   *)
(*                                                                         *)
(* A request is a pending change ("pending") or a change set ("changeset").*)
(* It names objects of the target branch, records the versions they had    *)
(* and collects approvals of its preview. Editors change the same objects  *)
(* directly, revise the source of a change set, and perform duties: calls  *)
(* of a port that the approval requirement declares incompatible, which do *)
(* not change the object. Reading a request, deciding on it and applying   *)
(* it are separate steps, so every other step can fall between them.       *)
(*                                                                         *)
(* The preview of a pending change covers the base versions; it is fixed   *)
(* when the change is requested. The preview of a change set covers the    *)
(* source revision and the contents of the objects on the target; it       *)
(* follows both. The content of an object is the parity of its version, so *)
(* two edits restore the content under a new version.                      *)
(*                                                                         *)
(* A change to a request (decision, application) is one commit that is     *)
(* validated against the current state of the request (STD-TXN-021).       *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Approvers,   \* principals eligible to approve
          Editors,     \* principals that edit objects; not eligible to approve
          Objs,        \* objects of the target branch
          Reqs,        \* requests
          MaxEdits,    \* bound on direct edits of objects
          MaxRevs,     \* bound on revisions of change-set sources
          MaxDuties,   \* bound on incompatible duties performed
          NoReq, NoOne, \* model values
          Mutation     \* "none", or a deliberately wrong variant (reports/README.md)

People == Approvers \cup Editors

VARIABLES ver,      \* object: version on the target branch
          duties,   \* set of <<principal, object>>: incompatible duty committed
          req,      \* request: its record
          seen,     \* approver: [r, pv], the request and preview last read
          edits,    \* number of direct edits
          revs,     \* number of source revisions
          log,      \* history: per request, the facts at each application
          unjust    \* history: requests invalidated although no subject changed

vars == <<ver, duties, req, seen, edits, revs, log, unjust>>

Symm == Permutations(Approvers) \cup Permutations(Editors)
        \cup Permutations(Objs) \cup Permutations(Reqs)

NoView == [r |-> NoReq, pv |-> <<>>]
Blank == [state |-> "none", kind |-> "pending", maker |-> NoOne, objs |-> {},
          src |-> 0, need |-> 0, late |-> FALSE, appr |-> {}, pv |-> <<>>]

Init == /\ ver = [o \in Objs |-> 0]
        /\ duties = {}
        /\ req = [r \in Reqs |-> Blank]
        /\ seen = [a \in Approvers |-> NoView]
        /\ edits = 0
        /\ revs = 0
        /\ log = [r \in Reqs |-> <<>>]
        /\ unjust = {}

(* ---- previews ---- *)

Content(o) == ver[o] % 2

\* The preview a request has against the current state of the target branch.
LivePreview(q) ==
    <<q.src, [o \in q.objs |-> IF q.kind = "pending" THEN ver[o] ELSE Content(o)]>>

Live(q) == q.state \in {"pending", "submitted"}

\* The state in which a request waits for approvals.
Waiting(q) == IF q.kind = "pending" THEN "pending" ELSE "submitted"

Current(q) == LivePreview(q) = q.pv

(* ---- separation of duties (STD-LGS-042) ---- *)

Actors(a) == {a.by} \cup (IF a.for = NoOne THEN {} ELSE {a.for})

Clean(q, a) == /\ q.maker \notin Actors(a)
               /\ \A p \in Actors(a), o \in q.objs : <<p, o>> \notin duties

Fresh(q, a) == \A b \in q.appr : Actors(a) \cap Actors(b) = {}

(* ---- environment ---- *)

\* A direct edit of one object by anyone.
Edit(o) ==
    /\ edits < MaxEdits
    /\ ver' = [ver EXCEPT ![o] = @ + 1]
    /\ edits' = edits + 1
    /\ UNCHANGED <<duties, req, seen, revs, log, unjust>>

\* A committed call of an incompatible port; it leaves the object's version unchanged.
Duty(p, o) ==
    /\ Cardinality(duties) < MaxDuties
    /\ <<p, o>> \notin duties
    /\ duties' = duties \cup {<<p, o>>}
    /\ UNCHANGED <<ver, req, seen, edits, revs, log, unjust>>

\* A commit on the source branch of a change set.
Revise(r) ==
    /\ revs < MaxRevs
    /\ req[r].kind = "changeset" /\ Live(req[r])
    /\ req' = [req EXCEPT ![r].src = @ + 1]
    /\ revs' = revs + 1
    /\ UNCHANGED <<ver, duties, seen, edits, log, unjust>>

\* The expiry time of a pending change passes.
Elapse(r) ==
    /\ req[r].state = "pending" /\ ~req[r].late
    /\ req' = [req EXCEPT ![r].late = TRUE]
    /\ UNCHANGED <<ver, duties, seen, edits, revs, log, unjust>>

(* ---- requests ---- *)

Request(r, p, k, O, n) ==
    /\ req[r].state = "none"
    /\ LET q == [Blank EXCEPT !.kind = k, !.maker = p, !.objs = O, !.need = n,
                               !.state = IF k = "pending" THEN "pending" ELSE "submitted"]
       IN req' = [req EXCEPT ![r] = [q EXCEPT !.pv = LivePreview(q)]]
    /\ UNCHANGED <<ver, duties, seen, edits, revs, log, unjust>>

\* What a request becomes when it is read or acted on: an expired pending change ends, one
\* whose bases moved ends invalidated, a change set whose preview changed loses its
\* approvals and waits again (STD-TXN-060, STD-VER-021).
Refreshed(q) ==
    IF ~Live(q) THEN q
    ELSE IF q.kind = "pending" /\ q.late /\ Mutation # "ignore_expiry"
         THEN [q EXCEPT !.state = "expired", !.appr = {}]
    ELSE IF Mutation = "any_head_move" /\ q.kind = "pending" /\ edits > 0
         THEN [q EXCEPT !.state = "invalidated", !.appr = {}]
    ELSE IF Current(q) THEN q
    ELSE IF q.kind = "pending" THEN [q EXCEPT !.state = "invalidated", !.appr = {}]
    ELSE [q EXCEPT !.pv = LivePreview(q),
                   !.appr = IF Mutation = "keep_approvals" THEN @ ELSE {}]

MarkUnjust(r) ==
    unjust' = IF Live(req[r]) /\ Refreshed(req[r]).state = "invalidated" /\ Current(req[r])
              THEN unjust \cup {r} ELSE unjust

\* An approver opens a request and sees its preview.
View(a, r) ==
    /\ Live(req[r])
    /\ LET q == Refreshed(req[r]) IN
         /\ req' = [req EXCEPT ![r] = q]
         /\ seen' = [seen EXCEPT ![a] = IF Live(q) THEN [r |-> r, pv |-> q.pv] ELSE NoView]
    /\ MarkUnjust(r)
    /\ UNCHANGED <<ver, duties, edits, revs, log>>

\* The approver decides on what they saw, for themselves or on behalf of a delegator.
\* The decision names the preview seen and is refused when it is no longer the current one.
Decide(a, d) ==
    /\ seen[a].r # NoReq
    /\ LET r == seen[a].r
           q == Refreshed(req[r])
           x == [by |-> a, for |-> d,
                 pv |-> IF Mutation = "blind_approval" THEN q.pv ELSE seen[a].pv,
                 saw |-> seen[a].pv]
           ok == /\ Live(q)
                 /\ Cardinality(q.appr) < q.need
                 /\ x.pv = q.pv
                 /\ \/ Mutation = "no_sod"
                    \/ Clean(q, IF Mutation = "ignore_delegator" THEN [x EXCEPT !.for = NoOne] ELSE x)
                 /\ Mutation = "repeat_approver" \/ Fresh(q, x)
       IN /\ req' = [req EXCEPT ![r] = IF ok THEN [q EXCEPT !.appr = @ \cup {x}] ELSE q]
          /\ MarkUnjust(r)
    /\ seen' = [seen EXCEPT ![a] = NoView]
    /\ UNCHANGED <<ver, duties, edits, revs, log>>

Reject(a) ==
    /\ seen[a].r # NoReq
    /\ LET q == Refreshed(req[seen[a].r]) IN
         req' = [req EXCEPT ![seen[a].r] =
                   IF Live(q) THEN [q EXCEPT !.state = "rejected", !.appr = {}] ELSE q]
    /\ MarkUnjust(seen[a].r)
    /\ seen' = [seen EXCEPT ![a] = NoView]
    /\ UNCHANGED <<ver, duties, edits, revs, log>>

\* The process started by the final approval, or the merge of an approved change set. One
\* commit validates the request, the preview and the approvals, installs the changes and
\* ends the request. A failed check ends a pending change as invalidated and voids the
\* approvals of a change set.
Satisfied(q) == Cardinality(q.appr) >= (IF Mutation = "one_is_enough" THEN 1 ELSE q.need)

Apply(r) ==
    LET q0 == req[r]
        q == IF Mutation = "no_revalidation" THEN q0 ELSE Refreshed(q0)
        sod == \/ Mutation \in {"no_sod", "sod_at_decision_only"}
               \/ \A a \in q.appr : Clean(q, IF Mutation = "ignore_delegator"
                                             THEN [a EXCEPT !.for = NoOne] ELSE a)
        fact == [appr |-> q.appr, maker |-> q.maker, need |-> q.need, objs |-> q.objs,
                 live |-> LivePreview(q), late |-> q.late, duties |-> duties]
        end == IF q.kind = "pending" THEN "applied" ELSE "merged"
    IN /\ Live(q0) /\ Satisfied(q0)
       /\ IF ~(Live(q) /\ Satisfied(q))
          THEN /\ req' = [req EXCEPT ![r] = q]
               /\ MarkUnjust(r)
               /\ UNCHANGED <<ver, log>>
          ELSE IF ~sod
          THEN /\ req' = [req EXCEPT ![r] =
                            IF q.kind = "pending"
                            THEN [q EXCEPT !.state = "invalidated", !.appr = {}]
                            ELSE [q EXCEPT !.appr = {}]]
               /\ UNCHANGED <<ver, log, unjust>>
          ELSE /\ ver' = [o \in Objs |-> IF o \in q.objs THEN ver[o] + 1 ELSE ver[o]]
               /\ log' = [log EXCEPT ![r] = Append(@, fact)]
               \* "split_apply": the changes and the end of the request are two commits,
               \* and a crash falls between them
               /\ \/ /\ Mutation = "split_apply" /\ Len(log[r]) = 0
                     /\ req' = [req EXCEPT ![r] = [q EXCEPT !.pv = <<q.src, [o \in q.objs |->
                                              IF q.kind = "pending" THEN ver[o] + 1
                                              ELSE (ver[o] + 1) % 2]>>]]
                  \/ /\ Mutation # "split_apply" \/ Len(log[r]) > 0
                     /\ req' = [req EXCEPT ![r] = [q EXCEPT !.state = end]]
               /\ UNCHANGED unjust
       /\ UNCHANGED <<duties, seen, edits, revs>>

Next == \/ \E o \in Objs : Edit(o)
        \/ \E p \in People, o \in Objs : Duty(p, o)
        \/ \E r \in Reqs : Revise(r) \/ Elapse(r) \/ Apply(r)
        \/ \E r \in Reqs, p \in People, k \in {"pending", "changeset"},
              O \in SUBSET Objs \ {{}}, n \in 1..Cardinality(Approvers) : Request(r, p, k, O, n)
        \/ \E a \in Approvers, r \in Reqs : View(a, r)
        \/ \E a \in Approvers, d \in People \cup {NoOne} : d # a /\ Decide(a, d)
        \/ \E a \in Approvers : Reject(a)

Spec == Init /\ [][Next]_vars

(* ---- properties ---- *)

Facts == {<<r, i>> \in Reqs \X (1..2) : i <= Len(log[r])}
Fact(x) == log[x[1]][x[2]]

TypeOK == /\ ver \in [Objs -> Nat]
          /\ duties \subseteq People \X Objs
          /\ \A r \in Reqs : req[r].state \in {"none", "pending", "submitted", "applied", "merged",
                                               "rejected", "expired", "invalidated"}
          /\ \A r \in Reqs : req[r].appr \subseteq
                [by : Approvers, for : People \cup {NoOne}, pv : {a.pv : a \in req[r].appr},
                 saw : {a.saw : a \in req[r].appr}]

\* No commit without the required number of approvals, given by different principals.
ApprovedBeforeCommit == \A x \in Facts : LET f == Fact(x) IN Cardinality(f.appr) >= f.need

\* Stale approvals never count: each approval used is of the preview valid at the commit.
NoStaleApproval == \A x \in Facts : \A a \in Fact(x).appr : a.pv = Fact(x).live

\* What was committed is what each approver saw.
ApprovedAsSeen == \A x \in Facts : \A a \in Fact(x).appr : a.saw = Fact(x).live

\* An expired pending change is never applied.
NoExpiredCommit == \A x \in Facts : ~Fact(x).late

\* Separation of duties holds at the commit, for approvers and their delegators.
SoDHolds ==
    \A x \in Facts : LET f == Fact(x) IN
        /\ \A a \in f.appr : /\ f.maker \notin Actors(a)
                             /\ \A p \in Actors(a), o \in f.objs : <<p, o>> \notin f.duties
        /\ \A a, b \in f.appr : a # b => Actors(a) \cap Actors(b) = {}

\* A request takes effect at most once, and exactly when it ends applied or merged.
AppliedOnce == \A r \in Reqs :
    /\ Len(log[r]) <= 1
    /\ (Len(log[r]) = 1) <=> (req[r].state \in {"applied", "merged"})

\* The versions are exactly those of the direct edits and of the requests that ended applied
\* or merged, so a request that waits or ended otherwise has no effect on the target, and an
\* applied one changed all its objects in one commit.
RECURSIVE Sum(_, _)
Sum(f, S) == IF S = {} THEN 0 ELSE LET x == CHOOSE x \in S : TRUE IN f[x] + Sum(f, S \ {x})

NoEffectBeforeApproval ==
    Sum(ver, Objs) = edits + Sum([r \in Reqs |-> IF req[r].state \in {"applied", "merged"}
                                                 THEN Cardinality(req[r].objs) ELSE 0], Reqs)

\* An edit of an unrelated object never invalidates a request.
InvalidationJustified == unjust = {}
===============================================================================
