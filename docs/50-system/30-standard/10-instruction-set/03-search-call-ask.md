---
id: UBS-STD-10-03
title: BPA Standard — Instructions search.*, call.* and ask.*
status: draft
phase: PH-0
depends_on: [UBS-STD-10]
---

# Instructions `search.*`, `call.*` and `ask.*`

## 1. `search.*`

### STD-ISA-080 — `search.query`
- **Clause:** Evaluates a criteria query (STD-EXPR query form) at the process snapshot or at explicit coordinates, with authorization inside the evaluation (FR-QRY-012).

  | Aspect | Value |
  |---|---|
  | Params | `query: query-object`, `coordinates: {branch?, commit?, tag?, time?, asof?}?`, `limit`, `cursor` |
  | Result | `{items, cursor, evaluated_at}` |
  | Errors | `QRY.SCAN_LIMIT`, `QRY.INVALID_QUERY`, `IAM.DENIED` |
  | Determinism | `snapshot` |
  | Cost | 20 + 1 per row examined |
  | Authorization | `read` per row, with masking |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3600…3639
- **Satisfies:** FR-QRY-011, FR-QRY-013, FR-QRY-015, FR-QRY-071
- **Notes:** Since 1.0-rc2 (DEC-067): `query` is a `DAT-Query` or its textual form (STD-EXPR-010); `limit` and `cursor` are its members; `items` are the object identifiers in order; explicit `coordinates` follow in PH-2.

### STD-ISA-081 — `search.aggregate`
- **Clause:** Evaluates grouped aggregates (`count`, `sum`, `avg`, `min`, `max`, `percentile`) with currency-safe money semantics (STD-FND-023).

  | Aspect | Value |
  |---|---|
  | Params | `query: query-object`, `group_by: list?`, `aggregates: list`, `convert: {currency, rates}?` |
  | Result | `{groups, evaluated_at}` |
  | Errors | as for `search.query`, plus `MODEL.CURRENCY_MISMATCH` |
  | Determinism | `snapshot` |
  | Cost | 20 + 1 per row examined |
  | Authorization | `read` per row (only visible rows count) |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3640…3659
- **Satisfies:** FR-QRY-041, FR-QRY-042
- **Part:** `Search` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc8 (DEC-095):
  - **Parameters.** They are declared in 1.0-rc8; the descriptor vector of 1.0-rc3 is superseded (STD-CONF-030).
  - **Aggregates.** `aggregates` are `{fn, field, as, p}`; `count` without `field` counts rows. `group_by` names fields of the queried class. Rows are all rows of the query, subclasses included, that the principal may read (STD-LGS-051).
  - **Money.** Without `convert`, money is grouped by currency as well (`key.currency`). `convert: {currency, rates}` converts each amount by its rate, rounded half-even to the target's minor units; a currency without a rate fails with `MODEL.CURRENCY_MISMATCH`.
  - **Stored rates.** Since 1.0-rc9 (DEC-101, finding L-4): `convert` MAY be `{currency, source?, rate_type?}` without `rates`. Each source currency is then converted by the rate that STD-KIND-029 selects at the coordinates of the query (its branch, commit and valid date) for `source` and `rate_type`, and the result carries `rates`, the rate references (`DAT-RateReference`) used, in the order of the source currencies. A currency without a rate in force fails with `MODEL.CURRENCY_MISMATCH`. The rows of the parameter table are unchanged: `rates` becomes optional.
  - **Results.**
    - `sum` keeps the largest input scale.
    - `avg` adds four digits to it (money: minor units), rounded half-even.
    - `percentile` takes the nearest rank `ceil(p / 100 · n)`.
    - `min` and `max` compare numbers numerically and other values by canonical JSON.
  - **Groups.** They are `{key, rows, values}` in the order of the canonical JSON of `key`.
  - **Errors.** Fields unknown, masked for the principal (STD-LGS-052), or not numeric for `sum` and `avg` fail with `QRY.INVALID_QUERY`. The principal's clearances come from the adapter's directory (`principal`), default `internal`.

### STD-ISA-082 — `search.traverse`
- **Clause:** Traverses declared relationships from a start object with a direction, a depth limit (maximum 8) and class filters, authorising each step.

  | Aspect | Value |
  |---|---|
  | Params | `start: uri`, `fields: list?`, `direction: out \| in \| both?`, `depth: integer?`, `classes: list?`, `limit: integer?` |
  | Result | `{nodes, truncated, evaluated_at}` |
  | Errors | `MODEL.INVALID_VALUE`, `IAM.NOT_FOUND` |
  | Determinism | `snapshot` |
  | Cost | 10 + 2 per node |
  | Authorization | `read` per node |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3660…3669
- **Satisfies:** FR-MODEL-065
- **Part:** `Search` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc8 (DEC-095):
  - **Walk.** The walk is breadth-first from `start` over live references; `fields` restricts the reference fields followed. Within a level, sources are taken in object order and their references in `(field, target)` order; each object is visited once.
  - **Nodes.** A node is `{object_id, uri, class, depth, via: {from, field, direction}}`. `classes` filters the nodes returned, not the walk. `limit` (default 100) sets `truncated`.
  - **Authorization.** Nodes the principal may not read (STD-LGS-051) are neither returned nor expanded, and a start it may not read is not found.

### STD-ISA-083 — `search.text` `[since ABI 1.0, available from PH-2]`
- **Clause:** Performs ranked full-text search over declared text-indexed fields. Results carry the index watermark. When the index lags the snapshot, results MAY omit the newest changes, and the response MUST say so.

  | Aspect | Value |
  |---|---|
  | Params | `text: text`, `classes: list?`, `limit: integer?` |
  | Result | `{items, watermark, lagging}` |
  | Errors | `MODEL.INVALID_VALUE` |
  | Determinism | `journaled` (index state is outside the snapshot, so the result is journaled) |
  | Cost | 30 + 1 per result |
  | Authorization | `read` per result, with snippet masking |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3670…3679
- **Satisfies:** FR-QRY-021, FR-QRY-022, FR-QRY-023
- **Part:** `Search` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Journaling keeps replays deterministic even though indexes are asynchronous.

  Since 1.0-rc8 (DEC-095):
  - **Index.** Fields declared `text_index: true` are indexed. Analysis applies NFKC, lower case and word splitting, and strips plural endings (`ies` → `y`; `es` after s, x, z, ch, sh; a final `s` except `ss`).
  - **Ranking.** Results are ranked by the number of distinct query words matched, then by their total frequency, then by object ID. Each item is `{object_id, class, score, field, snippet}`; the snippet is the first matching field with matched words in `<em>`, cut to 160 characters around the first match.
  - **Visibility.** Fields masked for the principal are not searched, and objects it may not read are not found.
  - **Watermark.** `watermark` is the cseq the index reflects; `lagging` is true when it is behind the head. The adapter operation `index_lag {branch, cseq}` freezes the index of the reference model.

### STD-ISA-084 — `search.vector` `[since ABI 1.0, available from PH-3]`
- **Clause:** Performs similarity search (optionally hybrid with text and criteria) over declared vector indexes. The embedding model version is returned. The result is journaled.

  | Aspect | Value |
  |---|---|
  | Determinism | `journaled` |
  | Cost | 50 + 1 per result |
  | Authorization | `read` per result |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3680…3689
- **Satisfies:** FR-QRY-031, FR-QRY-032
- **Notes:** —

## 2. `call.*`

### STD-ISA-090 — `call.connector`
- **Clause:** Invokes a declared operation of a connector object. The host resolves credentials (CTR-002) and enforces the egress allow-list, classification rules, rate limits and circuit breakers. The request and response are journaled, with the connector's redaction rules applied to the stored copy. By default the call is made after commit through the outbox (`when: after_commit`). `when: now` makes a pre-commit call and requires a declared compensation, or `compensation: none` accepted by policy.

  | Aspect | Value |
  |---|---|
  | Params | `connector: uri`, `operation: text`, `request: map`, `when: now \| after_commit`, `idempotency_key: text?` |
  | Result | `now`: the response (validated against the operation schema); `after_commit`: `{effect_id}` |
  | Errors | `LOGIC.CONNECTOR_UNAVAILABLE`, `LOGIC.CLASSIFICATION_EGRESS_DENIED`, `LOGIC.EGRESS_NOT_ALLOWED`, `LOGIC.CONNECTOR_ERROR` (with the external status), `IAM.DENIED` |
  | Determinism | `journaled` (`now`) or `deferred` (`after_commit`) |
  | Cost | 100 |
  | Authorization | `invoke` on the connector operation |
- **Grammar / Schema:** `DAT-Connector`
- **Conformance vectors:** VER-CONF-3700…3739
- **Satisfies:** FR-LOGIC-101 … FR-LOGIC-105, FR-TXN-053
- **Notes:** In replay, `now` calls return the journaled response and make no network call (FR-LOGIC-103).

  Since 1.0-rc8 (DEC-094):
  - **Connectors.** A connector is an object of the genesis class `Connector` (`DAT-Connector`). Its endpoint host must be on the VAE's egress allow-list when it is committed and when it is called (`LOGIC.EGRESS_NOT_ALLOWED`). Its credential is a handle `secret://…`, never the secret (`MODEL.INVALID_VALUE`). An operation marked `now` declares a `compensation` operation, or `none` with `compensation_reason` (`MODEL.DECLARATION_INCOMPLETE`).
  - **Checks of a call.** In order:
    - the asset names the connector among its capabilities as `connector:<uri>` (`LOGIC.FORBIDDEN_CAPABILITY`, FR-LOGIC-102);
    - the principal holds `invoke` on `Connector`;
    - the operation exists and the request conforms to its schema (`MODEL.INVALID_VALUE`);
    - request fields whose classification the connector does not allow are refused (`LOGIC.CLASSIFICATION_EGRESS_DENIED`, `details.fields`);
    - the host is allowed;
    - a `now` call needs an operation marked `now` (`LOGIC.FORBIDDEN_CAPABILITY`).
  - **Resilience.**
    - An open breaker fails fast with `LOGIC.CONNECTOR_UNAVAILABLE` (`details.breaker`), and so does a call beyond the rate limit per window (`details.rate_limited`).
    - An unavailable endpoint is retried up to `retry.max_attempts`.
    - An error status fails with `LOGIC.CONNECTOR_ERROR` and `details.status`, and so does a response outside the operation schema (`details.invalid_response`).
    - `breaker.failures` consecutive failures open the breaker for `breaker.open_for`.
  - **Records.** Each exchange is recorded with the declared `redact` fields replaced by `"[redacted]"`. `now` calls count toward the profile's `connector_calls` and its metering.
  - **After commit.** An `after_commit` call releases an effect `connector.call` with the operation, the request and the idempotency key.
  - **Conformance.** Adapters simulate the outside world by `connector_stub`, which scripts responses `{status, body}` or `{unavailable: true}`, and set the allow-list by `egress_allow`; `exchanges` returns the records.

```yaml
DAT-Connector:
  name: { type: text, required: true, description: "name" }
  endpoint: { type: composite, required: true, description: "{protocol: https | sftp | smtp | amqp | kafka, host, path}" }
  auth: { type: composite, required: false, description: "{method, credential}; credential is a handle secret://..." }
  operations: { type: composite, required: true, description: "name -> {request, response, now, compensation, compensation_reason, redact}" }
  timeout_ms: { type: integer, required: false, description: "timeout of one attempt" }
  rate_limit: { type: composite, required: false, description: "{per: second | minute | hour | day, count}" }
  retry: { type: composite, required: false, description: "{max_attempts}" }
  breaker: { type: composite, required: false, description: "{failures, open_for}" }
  allowed_classifications: { type: list, required: false, description: "levels that may leave (default public, internal)" }
```

## 3. `ask.*`

### STD-ISA-100 — `ask.model` `[available from PH-3]`
- **Clause:** Calls the model gateway (CTR-020) on a named route with a prompt template, bound variables and an output schema. The output MUST be validated against the schema before it is returned. The call is journaled with the model and template versions.

  | Aspect | Value |
  |---|---|
  | Params | `route: text`, `template: uri`, `vars: map`, `output_schema: schema`, `max_tokens: integer?` |
  | Result | a value conforming to `output_schema`, plus `{model, template_version, usage}` |
  | Errors | `AI.OUTPUT_INVALID`, `AI.CLASSIFICATION_BLOCKED`, `AI.BUDGET_EXHAUSTED`, `AI.PROVIDER_UNAVAILABLE`, `LOGIC.LIMIT_EXCEEDED` |
  | Determinism | `journaled` |
  | Cost | 200 + 1 per 100 tokens |
  | Authorization | `ask` on the route; classification clearance of the route covers the variables |
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-3800…3829
- **Satisfies:** FR-AI-091, FR-AI-092, FR-AI-093, FR-AI-013
- **Notes:** Conformance uses a deterministic stub model adapter.

### STD-ISA-101 — `ask.input`
- **Clause:** Asks the caller of the process for input: a request with a name, a message and a typed form. When the call carries answers for the request, the instruction MUST validate them against the form and return them. Otherwise the process MUST end without a commit: its unit of work is discarded, no effect is released, its pre-commit calls are compensated (STD-TXN-051), and the caller receives the request (`needs_input`) instead of a result. The caller continues by repeating the call with the answers, within the time the request states. Nothing MUST be committed before the call completes.

  | Aspect | Value |
  |---|---|
  | Params | `name: text`, `message: text`, `form: list`, `expires_in: duration?` |
  | Result | a map of the answers, one member per answered field of the form, in canonical form |
  | Errors | `MODEL.DECLARATION_INCOMPLETE`, `MODEL.INVALID_VALUE`, `MODEL.CONSTRAINT_VIOLATED`, `MODEL.UNKNOWN_TYPE`, `LOGIC.NOT_AVAILABLE` |
  | Determinism | `journaled` |
  | Cost | 10 |
  | Authorization | none of its own: the request is answered to the principal of the process |
- **Grammar / Schema:** `DAT-InputRequest`, `DAT-FormField`
- **Conformance vectors:** VER-CONF-3830…3869
- **Satisfies:** FR-FLOW-071
- **Part:** `Dialogues` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc11 (DEC-107, DEC-106 item 2; finding WF-2 of PH-2 step 6). The instruction belongs to the family `ask`, which an asset names among its capabilities.
  - **Form.** `form` is a list of fields `{name, type, constraints, required, label, description}` (`DAT-FormField`) with distinct names; `type` is a value type of STD-FND-022 and `constraints` are its constraints. A form that is empty or malformed fails with `MODEL.DECLARATION_INCOMPLETE`, an unknown type with `MODEL.UNKNOWN_TYPE`.
  - **Request.** The process that ends with a request has the state `aborted`; its metering record and its journal have the outcome `needs_input`, and the journal's `outputs.needs_input` names the request. The caller receives `needs_input` (`DAT-InputRequest`): the `dialogue`, the `name`, `message` and `form` of the request, `expires_at` and the number of the `round`. This is a result, not an error.
  - **Dialogue.** The first request of a call opens a dialogue, identified by the process identifier of that call. The caller continues with the same call — the same branch, target, port and parameters — and the members `dialogue` and `answers`, a map from request name to a map of field values. Every continuation is a new process with a new snapshot that executes the logic from its start; the dialogue keeps the answers given so far, and `ask.input` returns those of its name, so a port MAY ask several requests in turn, each depending on the answers before it. Answers are validated when the instruction reads them: an unknown field fails with `MODEL.INVALID_VALUE`, a missing required field with `MODEL.DECLARATION_INCOMPLETE`, a value outside its type or constraints with the code of STD-FND-022, each with `details` `{request, field}`. A continuation that fails leaves the dialogue open with the answers accepted before it.
  - **Continuation refused.** A continuation fails with `IAM.NOT_FOUND` for an unknown dialogue or the dialogue of another principal, with `TXN.IDEMPOTENCY_MISMATCH` for another call than the one that opened it, with `FLOW.DIALOGUE_EXPIRED` after `expires_at`, and with `FLOW.TRANSITION_NOT_ALLOWED` once the dialogue has completed. `answers` without `dialogue` fail with `MODEL.DECLARATION_INCOMPLETE`.
  - **Expiry.** Every request sets `expires_at` to the clock plus `expires_in`, by default 30 minutes. A dialogue holds answers only; nothing of it is in a commit, and an expired dialogue leaves nothing to undo.
  - **Completion.** The call that completes returns its result with `dialogue`. The answers are journaled as the results of the instruction, and the recorded request of the process holds every answer of the dialogue, so a replay (STD-CTX-012) and a re-run of the recorded request reproduce it without the caller.
  - **Callers.** A request is answered to the caller of an action whose trigger is `user` or `external`. In a process without such a caller — a job, a handler, a step of a workflow or a saga, a simulation or another re-run of a recorded request — a request without an answer fails with `LOGIC.NOT_AVAILABLE` (`details.request`). A workflow asks a person with a `human_task` step (STD-TXN-091).
  - **Deferred processes.** A process answers a request before it can be deferred (STD-TXN-060): the pending change of a deferring call holds the answers with its recorded request.
  - **Adapter.** `execute` takes `dialogue` and `answers` and returns `{needs_input, attempts}` for a request; `dialogue {dialogue}` returns `{dialogue, state, principal, request, round, expires_at, answered}` with `state` `open`, `completed` or `expired`.

```yaml
DAT-InputRequest:
  dialogue: { type: text, required: true, description: "identifier of the dialogue: the process identifier of the call that opened it" }
  name: { type: text, required: true, description: "name of the request" }
  message: { type: text, required: true, description: "message for the person asked" }
  form: { type: list, required: true, description: "fields of the form (DAT-FormField)" }
  expires_at: { type: instant, required: true, description: "instant until which the dialogue can be continued" }
  round: { type: integer, required: true, description: "number of the request within the dialogue, from 1" }

DAT-FormField:
  name: { type: text, required: true, description: "member name of the answer" }
  type: { type: text, required: true, description: "value type (STD-FND-022)" }
  constraints: { type: map, required: false, description: "constraints of the value type" }
  required: { type: boolean, required: false, description: "the field must be answered (default false)" }
  label: { type: text, required: false, description: "label shown with the field" }
  description: { type: text, required: false, description: "help text" }
```
