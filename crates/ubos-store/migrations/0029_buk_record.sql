-- PH-2 step 7c (DEC-107, DEC-108): what a VAE keeps of its Buks beside the installation
-- records (STD-PKG-002, -020, DSN-FRG-301…308).
--
-- buk_record: one record per `kind` and `key`:
--   * `trust`   - a DID document the VAE trusts. The key is `publisher:<did>` or
--                 `verifier:<did>` (STD-PKG-002, -050).
--   * `class`   - the Buk that declared a class. The key is the class name and the record
--                 the name of the Buk (STD-PKG-020, -023).
--   * `archive` - an archive (`DAT-PkgArchive`) by its root: the content the upgrade and
--                 the removal of an installed Buk compare with.
--   * `staged`  - what a change set stages: `{loader, target, todo, lock, who, kind,
--                 action, reversible, buk, done}`. The key is the change set.
-- The installation records themselves are objects of the genesis class `BukInstallation`
-- and live in the object store of their branch.
CREATE TABLE buk_record (
  tenant_id uuid  NOT NULL,
  vae_id    uuid  NOT NULL,
  kind      text  COLLATE "C" NOT NULL CHECK (kind IN ('trust', 'class', 'archive', 'staged')),
  key       text  COLLATE "C" NOT NULL,
  record    jsonb NOT NULL,
  PRIMARY KEY (tenant_id, vae_id, kind, key));

DO $$
BEGIN
  EXECUTE 'ALTER TABLE buk_record ENABLE ROW LEVEL SECURITY';
  EXECUTE 'CREATE POLICY tenant_isolation ON buk_record USING (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid) WITH CHECK (tenant_id = nullif(current_setting(''ubos.tenant'', true), '''')::uuid)';
  EXECUTE 'GRANT SELECT, INSERT, UPDATE, DELETE, TRUNCATE ON buk_record TO ubos_app';
END $$;
