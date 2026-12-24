-- PH-3 part 8a supplement (DEC-132 item 2): the order of deliveries after a crash
-- (DSN-NOD-201, finding 5 of the regression of part 8a).
--
-- seq: the order in which the jobs of the table were enqueued. Rows written before this
--   migration are numbered by their creation time.
-- order_key: for a delivery of an event of an object, `<subscription>:<object>`; null for
--   every other job. A delivery is claimed only when no delivery with the same key and a
--   smaller `seq` is queued or running — whoever holds its lease (`job_order` is the
--   index of that question).
CREATE SEQUENCE job_seq;
ALTER TABLE job ADD COLUMN seq bigint;
ALTER TABLE job ADD COLUMN order_key text;

UPDATE job j SET seq = o.n
  FROM (SELECT tenant_id, job_id, row_number() OVER (ORDER BY created_at, not_before, job_id) AS n FROM job) o
 WHERE o.tenant_id = j.tenant_id AND o.job_id = j.job_id;
SELECT setval('job_seq', coalesce((SELECT max(seq) FROM job), 0) + 1, false);
UPDATE job SET order_key = (payload->>'subscription') || ':' || (payload->'event'->>'object_id')
 WHERE kind = 'delivery' AND coalesce(payload->>'subscription', '') <> ''
   AND coalesce(payload->'event'->>'object_id', '') <> '';

ALTER TABLE job ALTER COLUMN seq SET DEFAULT nextval('job_seq');
ALTER TABLE job ALTER COLUMN seq SET NOT NULL;
ALTER SEQUENCE job_seq OWNED BY job.seq;
CREATE INDEX job_order ON job (tenant_id, vae_id, order_key, seq)
  WHERE order_key IS NOT NULL AND state IN ('queued', 'running');

GRANT USAGE, SELECT, UPDATE ON SEQUENCE job_seq TO ubos_app;
