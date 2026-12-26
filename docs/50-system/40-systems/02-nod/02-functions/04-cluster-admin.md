---
id: UBS-SYS-NOD-02-04
title: UBOS Node — Cluster Coordination and Admin Endpoint
status: draft
phase: PH-1
depends_on: [UBS-SYS-NOD-02-03]
---

# UBOS Node — Cluster Coordination and Admin Endpoint (DSN-NOD-64x)

This file continues `03-tenancy-sync-ops.md` (UBS-SYS-NOD-02-03): cache invalidation, the admin
endpoint, heartbeats, customer-operated nodes, capacity reporting and quotas (640–645). The
items were split off unchanged when that file reached the size limit of the volume (DEC-137
step 0).

## Cluster coordination and admin endpoint

### DSN-NOD-640 — Cache invalidation
- **Statement:** Node-level caches of mutable state (sessions, entitlements, registry) MUST be invalidated through pub/sub messages (CTR-008), and fully reset if a node misses messages (sequence gap).
- **Rationale:** CTR-008, AR-028.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** NOD
- **Personas:** PER-PlatformOperator
- **Acceptance:**
  1. Given a dropped invalidation message, when the gap is detected, then the node resets the affected caches.
- **Verification:** FAULT
- **Origin:** CTR-008, AR-028
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): not built in steps 0–6 and not needed by the trimmed step 7 or by the leave-request system (steps 21–23).
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): high availability, disaster recovery and rolling upgrades are not needed by the single-node production deployment.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): high availability, disaster recovery and rolling upgrades are not needed by two packages on one single-node production Server.

### DSN-NOD-641 — Admin endpoint
- **Statement:** The admin endpoint (CTR-050) MUST listen only in the management zone with mTLS for CTL's service identity, expose only operational operations (no business data) and audit every call (AR-006).
- **Rationale:** AR-006, AR-011.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** NOD
- **Personas:** PER-SecurityOfficer
- **Acceptance:**
  1. Given a review of the admin API, when inspected, then no operation returns business data.
- **Verification:** INSP, SEC
- **Origin:** AR-006, AR-011, CTR-050
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): multi-tenant Cells, the Control Plane, usage metering and history tiering are not needed by the steps of UBS-PH-4 §11.

### DSN-NOD-642 — Heartbeat and version report
- **Statement:** Nodes MUST send heartbeats with version, health summary and capacity metrics to CTL every 30 s (CTR-051).
- **Rationale:** Fleet visibility.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** NOD, CTL
- **Personas:** PER-PlatformOperator
- **Acceptance:**
  1. Given a node stopped, when 90 s pass, then CTL shows it as missing.
- **Verification:** CONF
- **Origin:** CTR-051, FR-OPS-081
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): multi-tenant Cells, the Control Plane, usage metering and history tiering are not needed by the steps of UBS-PH-4 §11.

### DSN-NOD-643 — Customer-operated nodes
- **Statement:** Customer-operated nodes MAY connect to CTL for fleet services with an outbound-only connection, or run without CTL (FR-OPS-083).
- **Rationale:** FR-OPS-083.
- **Priority:** Should · **Phase:** PH-5 · **Systems:** NOD
- **Personas:** PER-PlatformOperator
- **Acceptance:**
  1. Given a node behind a firewall allowing only outbound HTTPS, when connected, then CTL can manage it.
- **Verification:** SCN
- **Origin:** FR-OPS-083
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): multi-tenant Cells, the Control Plane, usage metering and history tiering are not needed by the steps of UBS-PH-4 §11.

### DSN-NOD-644 — Capacity reporting and tiering execution
- **Statement:** Nodes MUST report capacity per tenant (storage by category, commit rate, active sessions) (FR-OPS-071) and execute tiering policies decided by CTL (FR-OPS-072).
- **Rationale:** FR-OPS-071, FR-OPS-072.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** NOD
- **Personas:** PER-PlatformOperator
- **Acceptance:**
  1. Given a tiering policy "history older than 2 years", when executed, then the chunks move to the cold tier and remain provable.
- **Verification:** CONF
- **Origin:** FR-OPS-071, FR-OPS-072, FR-VER-092
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): multi-tenant Cells, the Control Plane, usage metering and history tiering are not needed by the steps of UBS-PH-4 §11.

### DSN-NOD-645 — Quotas
- **Statement:** The node MUST enforce per-tenant quotas (storage, objects, branches, API rate) (FR-OPS-073) with warnings at 80% and `OPS.QUOTA_EXCEEDED` at 100%.
- **Rationale:** FR-OPS-073.
- **Priority:** Must · **Phase:** PH-5 · **Systems:** NOD
- **Personas:** PER-TenantAdministrator
- **Acceptance:**
  1. Given a branch quota reached, when a branch is created, then it is refused.
- **Verification:** CONF
- **Origin:** FR-OPS-073
- **Phase note:** Moved from PH-2 to PH-3 by DEC-108 (PH-2 re-planned around the leave-request system): the HA Server, disaster recovery and tenant lifecycle (step 11 of UBS-PH-2 §11) are deferred.
- **Phase note:** Moved from PH-3 to PH-4 by DEC-116 (PH-3 re-baselined around usable small packages): tenant lifecycle and portability, overlays and the VAE hierarchy are not needed by the single-node production deployment of one organisation.
- **Phase note:** Moved from PH-4 to PH-5 by DEC-137 (PH-4 re-baselined as a small phase): tenant lifecycle and portability, overlays and the VAE hierarchy are not needed by two packages on one single-node production Server.
