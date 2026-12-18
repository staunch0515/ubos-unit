-- PH-2 step 6c (DEC-105): the recorded outcomes of saga attempts (STD-TXN-081;
-- DSN-DVM-564, -565; findings S-1, S-2 of the saga model).
--
-- saga_outcome: the outcome of a step process or compensation process of a saga, recorded
-- once under the key (branch, saga, step, attempt, phase):
--   * `ok` is written in the flush of the commit of the process, so the effect and its
--     outcome are one storage transaction; a process that made no change records it alone;
--   * `error` is written when the process failed, `timed_out` by the saga's execution when
--     the timeout of the attempt passed without an outcome;
--   * the first row under a key stands. A flush that carries an outcome whose key is taken
--     fails like a moved head: a step process that would still commit after its attempt
--     timed out does nothing (the fence, S-1).
-- `seq` is the order recorded. `record` is the content ID of the record chunk (the outcome
-- with the result of the process, its identifier and its commit), stored like every other
-- chunk.
CREATE TABLE saga_outcome (
  tenant_id  uuid    NOT NULL,
  vae_id     uuid    NOT NULL,
  branch     text    COLLATE "C" NOT NULL,
  saga       uuid    NOT NULL,
  step       text    COLLATE "C" NOT NULL,
  attempt    integer NOT NULL CHECK (attempt >= 1),
  phase      text    NOT NULL CHECK (phase IN ('forward', 'compensate')),
  seq        bigint  GENERATED ALWAYS AS IDENTITY,
  outcome    text    NOT NULL CHECK (outcome IN ('ok', 'error', 'timed_out')),
  record     bytea   NOT NULL,
  PRIMARY KEY (tenant_id, vae_id, branch, saga, step, attempt, phase));

DO $$
BEGIN
  EXECUTE 'ALTER TABLE saga_outcome ENABLE ROW LEVEL SECURITY';
  EXECUTE 'CREATE POLICY tenant_isolation ON saga_outcome USING (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid) WITH CHECK (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid)';
  EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE, TRUNCATE ON saga_outcome TO ubos_app';
END $$;
