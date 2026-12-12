-- PH-2 step 4b (DEC-101): pending changes of deferred commits (STD-TXN-060;
-- DSN-DVM-550, -551, -552). A decision that requires approval stores the intended
-- changes of its process instead of committing them; the final approval applies them in
-- a new process, after re-validation at the head the branch has then.
--
-- pending_change: one row per pending change, keyed by the process that requested it.
-- The record itself (the changes with their bases, the preview, the requirements, the
-- approvals and the evidence of the ending) is a chunk in the stored form of every other
-- chunk (`record`), so bodies are encrypted like object versions; the columns are what
-- the kernel selects and compares:
--   * `state` is the state of DSN-DVM-550: `pending` (awaiting), `applying` (the
--     application window of DSN-DVM-551), and the final states `applied`, `rejected`,
--     `expired`, `invalidated` and `withdrawn`;
--   * `revision` counts the transitions and decisions; every write is a compare-and-set
--     on it, so that a pending change is applied or ended once whatever the number of
--     nodes;
--   * `expires_at` is always set (DSN-DVM-552); the sweep selects by `(state, expires_at)`;
--   * `supersedes` and `superseded_by` link a re-run to the invalidated pending change it
--     re-runs (STD-TXN-060, since 1.0-rc9).
CREATE TABLE pending_change (
  tenant_id         uuid NOT NULL,
  vae_id            uuid NOT NULL,
  pending_change_id uuid NOT NULL,
  seq               bigint GENERATED ALWAYS AS IDENTITY,
  target_branch     text NOT NULL,
  state             text NOT NULL CHECK (state IN
                      ('pending', 'applying', 'applied', 'rejected', 'expired', 'invalidated', 'withdrawn')),
  initiator         text NOT NULL,
  expires_at        timestamptz NOT NULL,
  supersedes        uuid,
  superseded_by     uuid,
  revision          bigint NOT NULL,
  record            bytea NOT NULL,                -- content ID of the record chunk
  created_at        timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (tenant_id, vae_id, pending_change_id));
CREATE INDEX pending_change_order ON pending_change (tenant_id, vae_id, seq);
CREATE INDEX pending_change_due ON pending_change (tenant_id, vae_id, state, expires_at);

ALTER TABLE pending_change ENABLE ROW LEVEL SECURITY;
CREATE POLICY tenant_isolation ON pending_change
  USING (tenant_id = nullif(current_setting('ubos.tenant', true), '')::uuid)
  WITH CHECK (tenant_id = nullif(current_setting('ubos.tenant', true), '')::uuid);
GRANT SELECT, INSERT, UPDATE, DELETE, TRUNCATE ON pending_change TO ubos_app;
