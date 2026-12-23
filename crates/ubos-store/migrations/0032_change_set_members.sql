-- PH-3 step 6b (DEC-124; finding PK-10 of PH-2 step 7c, STD-VER-021): the record the
-- kernel keeps beside a `ChangeSet` object is stored as given. The columns `target`,
-- `merge_commit`, `opened_by` and `submitted_by` keep the members the kernel queries;
-- every other member of the record is kept in `members`, so that the PostgreSQL store
-- returns what the memory store returns. Rows written before this migration have none.
ALTER TABLE change_set ADD COLUMN members jsonb;
