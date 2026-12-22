-- PH-3 step 2b (DEC-118; BPA 1.0-rc12, STD-PKG-003; finding FG-4): a Buk ships custom
-- value types as content items.
--
-- buk_record gains the kind `value_type`: the Buk that declared a custom value type. The
-- key is the name of the type and the record the name of the Buk, as for `class`. A value
-- type is declared once for the VAE; another Buk that ships a type of the name is refused
-- (PKG.NAMESPACE_VIOLATION).
ALTER TABLE buk_record DROP CONSTRAINT buk_record_kind_check;
ALTER TABLE buk_record ADD CONSTRAINT buk_record_kind_check
  CHECK (kind IN ('trust', 'class', 'archive', 'staged', 'value_type'));
