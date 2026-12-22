-- PH-2 step 7b (DEC-107): the steps of class changes (STD-CLS-050, -061; DSN-DVM-120…122).
--
-- schema_step: the step of a class from schema version `schema_version - 1` to
-- `schema_version`, written when a class change takes effect:
--   * `record` is `{classification, lens, from_fields, to_fields}`: the classification of
--     the change, the body of the lens it was made with (null for an additive change) and
--     the effective fields of both schema versions;
--   * a step keeps its lens whatever happens to the `Lens` object later, and reads of
--     versions stored in another schema version go through it (forward or backward);
--   * a step is never removed: the schema version of a class is never lowered.
CREATE TABLE schema_step (
  tenant_id      uuid    NOT NULL,
  vae_id         uuid    NOT NULL,
  class          text    COLLATE "C" NOT NULL,
  schema_version integer NOT NULL CHECK (schema_version >= 2),
  record         jsonb   NOT NULL,
  PRIMARY KEY (tenant_id, vae_id, class, schema_version));

DO $$
BEGIN
  EXECUTE 'ALTER TABLE schema_step ENABLE ROW LEVEL SECURITY';
  EXECUTE 'CREATE POLICY tenant_isolation ON schema_step USING (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid) WITH CHECK (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid)';
  EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE, TRUNCATE ON schema_step TO ubos_app';
END $$;
