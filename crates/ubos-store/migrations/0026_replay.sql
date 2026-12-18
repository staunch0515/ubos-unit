-- PH-2 step 6e (DEC-105): replay of events to a subscription (FR-EVT-071).
--
-- The released effects of a range of commits of a branch are read in release order
-- (`outbox_between`), and those of one commit by the event subscriptions of UBTP
-- (`outbox_released`): both select on the branch and the commit ordinal.
CREATE INDEX outbox_commit ON outbox (tenant_id, vae_id, branch_id, cseq, id);
