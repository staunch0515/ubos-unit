-- PH-2 step 6f (DEC-105), BPA 1.0-rc10 (STD-VER-021): the principals that opened and that
-- last submitted a change set. They are makers of the change set — with the authors of
-- the commits it brings — and are not members of its body until the makers are fixed for
-- a preview, so the kernel keeps them with the row. Rows written before this migration
-- have neither.
ALTER TABLE change_set ADD COLUMN opened_by text;
ALTER TABLE change_set ADD COLUMN submitted_by text;
