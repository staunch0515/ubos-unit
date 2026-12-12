-- PH-2 step 4d (DEC-101): tasks, SLAs, escalation and delegation (DSN-DVM-743…745, -751;
-- DSN-NOD-227, -231; FR-FLOW-051…053, -081, -082, -091…093).
--
-- work_timer: the due timers of work items. The work items themselves are System-kind
-- objects of the VAE; a row is the runtime hint that an item has a step to take at an
-- instant (step 0: the item becomes overdue; step n: the n-th step of its escalation
-- chain). `target` is the object identifier of the item, `due_at` the canonical instant
-- text (fixed width, compared bytewise like the valid times of the kernel). A row is
-- removed when its step has been applied or the item ended; the rows are rebuildable from
-- the items.
--
-- delegation: the delegation directory of a VAE (STD-LGS-041, DSN-DVM-745). A row is one
-- revision of the delegation of a pair `(delegator, delegate)`; the revision with the
-- largest number is the one in force, earlier ones are kept as the history of the pair
-- (FR-FLOW-093). `record` is `{delegator, delegate, from?, until?, scope?, revoked_at?,
-- recorded_at, recorded_by}`.
CREATE TABLE work_timer (
  tenant_id  uuid    NOT NULL,
  vae_id     uuid    NOT NULL,
  target     uuid    NOT NULL,
  step       integer NOT NULL,
  due_at     text    COLLATE "C" NOT NULL,
  PRIMARY KEY (tenant_id, vae_id, target, step));
CREATE INDEX work_timer_due ON work_timer (tenant_id, vae_id, due_at);

CREATE TABLE delegation (
  tenant_id  uuid    NOT NULL,
  vae_id     uuid    NOT NULL,
  delegator  text    COLLATE "C" NOT NULL,
  delegate   text    COLLATE "C" NOT NULL,
  revision   bigint  NOT NULL,
  record     jsonb   NOT NULL,
  PRIMARY KEY (tenant_id, vae_id, delegator, delegate, revision));
CREATE INDEX delegation_delegate ON delegation (tenant_id, vae_id, delegate);

DO $$
DECLARE t text;
BEGIN
  FOREACH t IN ARRAY ARRAY['work_timer', 'delegation'] LOOP
    EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', t);
    EXECUTE format('CREATE POLICY tenant_isolation ON %I USING (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid) WITH CHECK (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid)', t);
    EXECUTE format('GRANT SELECT, INSERT, UPDATE, DELETE, TRUNCATE ON %I TO ubos_app', t);
  END LOOP;
END $$;
