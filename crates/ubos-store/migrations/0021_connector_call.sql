-- PH-2 step 6b (DEC-105): calls of connectors made before the commit of a process and
-- the record of exchanges (STD-TXN-051, STD-ISA-090; DSN-DVM-536).
--
-- connector_call: one row per process that called a connector before its commit. The row
-- is written outside the commit of the process — before the first call is made — so that
-- the calls of a process that fails, or that never ends, are known and compensated. The
-- record (the calls with their requests and the compensations made) is a chunk in the
-- stored form of every other chunk, so requests are encrypted like object versions; the
-- columns are what the kernel selects and compares:
--   * `state`: `open` while the process runs, `committing` from the fence before its
--     commit, `settled` when it ended without compensation, `compensated` when its calls
--     were compensated (made, queued in the outbox or declared without compensation);
--   * `lease_until` is a canonical instant, compared bytewise: an `open` or `committing`
--     row whose lease passed belongs to a process that did not end, and the sweep
--     decides it;
--   * `revision` counts the writes; every write is a compare-and-set on it, so the
--     calls of a process are compensated once whatever the number of nodes.
--
-- connector_exchange: the exchanges with the outside world in order (FR-LOGIC-103), each
-- record a chunk with the declared fields redacted.
CREATE TABLE connector_call (
  tenant_id   uuid   NOT NULL,
  vae_id      uuid   NOT NULL,
  process_id  uuid   NOT NULL,
  seq         bigint GENERATED ALWAYS AS IDENTITY,
  state       text   NOT NULL CHECK (state IN ('open', 'committing', 'settled', 'compensated')),
  lease_until text   COLLATE "C" NOT NULL,
  revision    bigint NOT NULL,
  record      bytea  NOT NULL,                     -- content ID of the record chunk
  PRIMARY KEY (tenant_id, vae_id, process_id));
CREATE INDEX connector_call_due ON connector_call (tenant_id, vae_id, state, lease_until);

CREATE TABLE connector_exchange (
  tenant_id  uuid   NOT NULL,
  vae_id     uuid   NOT NULL,
  seq        bigint GENERATED ALWAYS AS IDENTITY,
  record     bytea  NOT NULL,                      -- content ID of the record chunk
  PRIMARY KEY (tenant_id, vae_id, seq));

DO $$
DECLARE t text;
BEGIN
  FOREACH t IN ARRAY ARRAY['connector_call', 'connector_exchange'] LOOP
    EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', t);
    EXECUTE format('CREATE POLICY tenant_isolation ON %I USING (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid) WITH CHECK (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid)', t);
    EXECUTE format('GRANT SELECT, INSERT, UPDATE, DELETE, TRUNCATE ON %I TO ubos_app', t);
  END LOOP;
END $$;
