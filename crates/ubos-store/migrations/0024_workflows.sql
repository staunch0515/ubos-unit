-- PH-2 step 6d (DEC-105): workflows, timers in the flush with leases, event correlation
-- (STD-TXN-090, -091; DSN-DVM-750…752; DSN-NOD-227; IF-DVM-034; findings W-2, W-3).
--
-- work_timer: the timers of work items are now written in the flush of the commit that
-- writes the item (W-2), on the branch of that commit: tasks live on `main`, a workflow
-- instance on the branch it runs on. `step` is the step of a task (0: due, n: the n-th
-- escalation step) or the number of the waiting token of a workflow instance. A due timer
-- is claimed by the host scheduler under a lease (W-3): `lease_holder` holds it until
-- `lease_until` (canonical instant text), and `lease_token` grows with every claim, so a
-- holder whose lease ended is fenced.
--
-- workflow_wait: the correlation index of waiting steps (DSN-DVM-752). A row says that
-- the token `token` of the instance waits for an event of `event_type` with the
-- correlation key whose hash is `key`, since the commit with ordinal `since` (the steps
-- that wait for the same type and key are woken in that order, STD-TXN-091). The rows of
-- an instance are replaced in the flush of every commit that writes it.
--
-- workflow_event: delivered events by identifier (STD-TXN-091): `delivered` (it woke a
-- step), `buffered` (it woke none and may be taken by a step that starts waiting within
-- its buffer window) or `consumed` (a step took it from the buffer). `record` is the
-- content ID of the record chunk (the event with its payload, the hash of what was
-- delivered and the result), stored like every other chunk; `seq` is the arrival order.
ALTER TABLE work_timer
  ADD COLUMN branch       text   COLLATE "C" NOT NULL DEFAULT 'main',
  ADD COLUMN lease_holder text,
  ADD COLUMN lease_until  text   COLLATE "C",
  ADD COLUMN lease_token  bigint NOT NULL DEFAULT 0;
ALTER TABLE work_timer DROP CONSTRAINT work_timer_pkey;
ALTER TABLE work_timer ADD PRIMARY KEY (tenant_id, vae_id, branch, target, step);

CREATE TABLE workflow_wait (
  tenant_id  uuid    NOT NULL,
  vae_id     uuid    NOT NULL,
  branch     text    COLLATE "C" NOT NULL,
  instance   uuid    NOT NULL,
  token      integer NOT NULL,
  event_type text    COLLATE "C" NOT NULL,
  key        bytea   NOT NULL,
  since      bigint  NOT NULL,
  PRIMARY KEY (tenant_id, vae_id, branch, instance, token));
CREATE INDEX workflow_wait_key ON workflow_wait (tenant_id, vae_id, branch, event_type, key, since);

CREATE TABLE workflow_event (
  tenant_id  uuid   NOT NULL,
  vae_id     uuid   NOT NULL,
  event_id   text   COLLATE "C" NOT NULL,
  seq        bigint GENERATED ALWAYS AS IDENTITY,
  branch     text   COLLATE "C" NOT NULL,
  event_type text   COLLATE "C" NOT NULL,
  key        bytea  NOT NULL,
  state      text   NOT NULL CHECK (state IN ('delivered', 'buffered', 'consumed')),
  arrived_at text   COLLATE "C" NOT NULL,
  record     bytea  NOT NULL,
  PRIMARY KEY (tenant_id, vae_id, event_id));
CREATE INDEX workflow_event_buffer ON workflow_event (tenant_id, vae_id, branch, event_type, key, seq)
  WHERE state = 'buffered';
CREATE INDEX workflow_event_arrived ON workflow_event (tenant_id, vae_id, arrived_at);

DO $$
DECLARE t text;
BEGIN
  FOREACH t IN ARRAY ARRAY['workflow_wait', 'workflow_event'] LOOP
    EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', t);
    EXECUTE format('CREATE POLICY tenant_isolation ON %I USING (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid) WITH CHECK (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid)', t);
    EXECUTE format('GRANT SELECT, INSERT, UPDATE, DELETE, TRUNCATE ON %I TO ubos_app', t);
  END LOOP;
END $$;
