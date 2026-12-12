-- PH-2 step 3e (DEC-098): declared balance projections (DSN-DVM-420, -421, -423;
-- FR-LEDG-031). Derived, rebuildable rows (category E): a flush writes the delta rows of
-- its ledger entries in the transaction of the commit; a rebuild replaces the rows of a
-- projection on a branch in one transaction.
--
-- balance_delta: one row per (projection, group key, field, unit, valid time) of a
-- commit. `group_key` is the canonical JSON list of the group values; `field` an amount
-- field or '#' (the number of entries); `unit` a currency code or '' for a plain decimal.
-- `valid_at` is the valid time as the entries carry it (a date or an instant, per the
-- granularity of the ledger class), compared bytewise like the ledger read of
-- STD-TIME-020. `amount` is an exact numeric that keeps the fraction digits of the
-- entries. The commit ordinal follows the group key in the key, so that a read after a
-- checkpoint is a range of the commits after it.
--
-- balance_checkpoint: the sums of every (field, unit) of a group key over the delta rows
-- of the commits up to `cseq`; `valid_at` is the latest valid time among them. A read at
-- a later commit and a valid time of at least `valid_at` starts from the checkpoint.
-- Checkpoints are never updated (DSN-DVM-421).
CREATE TABLE balance_delta (
  tenant_id   uuid    NOT NULL,
  vae_id      uuid    NOT NULL,
  branch_id   bigint  NOT NULL,
  projection  text    COLLATE "C" NOT NULL,
  group_key   text    COLLATE "C" NOT NULL,
  cseq        bigint  NOT NULL,
  field       text    COLLATE "C" NOT NULL,
  unit        text    COLLATE "C" NOT NULL,
  valid_at    text    COLLATE "C" NOT NULL,
  amount      numeric NOT NULL,
  PRIMARY KEY (tenant_id, vae_id, branch_id, projection, group_key, cseq, field, unit, valid_at));

CREATE TABLE balance_checkpoint (
  tenant_id   uuid    NOT NULL,
  vae_id      uuid    NOT NULL,
  branch_id   bigint  NOT NULL,
  projection  text    COLLATE "C" NOT NULL,
  group_key   text    COLLATE "C" NOT NULL,
  cseq        bigint  NOT NULL,
  field       text    COLLATE "C" NOT NULL,
  unit        text    COLLATE "C" NOT NULL,
  valid_at    text    COLLATE "C" NOT NULL,
  balance     numeric NOT NULL,
  delta_count bigint  NOT NULL,
  PRIMARY KEY (tenant_id, vae_id, branch_id, projection, group_key, cseq, field, unit));

DO $$
DECLARE t text;
BEGIN
  FOREACH t IN ARRAY ARRAY['balance_delta', 'balance_checkpoint'] LOOP
    EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', t);
    EXECUTE format('CREATE POLICY tenant_isolation ON %I USING (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid) WITH CHECK (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid)', t);
    EXECUTE format('GRANT SELECT, INSERT, UPDATE, DELETE, TRUNCATE ON %I TO ubos_app', t);
  END LOOP;
END $$;
