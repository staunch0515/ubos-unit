---
id: UBS-PH-5
title: PH-5 — Federation and the Open Network
status: draft
phase: PH-5
depends_on: [UBS-PH-00, UBS-PH-4]
---

# PH-5 — Federation and the Open Network

> **Not scheduled (DEC-023).** PH-5 is specified so that the design stays complete, but it is
> not planned until the owner decides after PH-3. Its content now also includes the
> capabilities that serve only contract management (Live Doc clauses, e-signatures, external
> portal, War Room, negotiation, contract migration), moved from PH-2 and PH-3 (DEC-022).

**Phase note (DEC-137, 2026-12-26):** PH-4 was re-baselined as a small phase (the erratum BPA
1.0.1, the PH-3 remainder and a second small package, the `rooms` Buk, beside `leave` on one
production Server), and PH-5 received everything PH-4 no longer builds: 347 FR (247 Must, 92
Should, 8 Could), 71 NR, 42 CR, 310 DSN, 32 scenarios and 39 verification items, each with a
phase note naming DEC-137. That is two bodies of scope. First, what PH-4 had received from
PH-3 by DEC-116: the `finance` Buk with SCN-501…512, the migration of the sample company and
the comparison with the Java system; Bridge; the HA Server and disaster recovery; the
integration and identity edge; protection (relationship authorization, masking,
crypto-shredding); notifications, files and search; the Web Workspace beyond the minimal Web
UI, Smart Grid and Studio; the Forge language server and debugger; the CPA audit drill with
anchoring, evidence packs and the open verifier; governed AI agents; L3 WASM components; the
external verification and the benchmarks at scale. Second, what PH-4 held of its own:
multi-tenant Cells and the Control Plane, the Exchange, certification, workers, SQLite, the
Box edition, desktop and mobile apps, device sync and BPA 1.1 (§12). PH-5 also receives the
exit criteria deferred by DEC-137: EXIT-4-01 … EXIT-4-10 and EXIT-4-12 … EXIT-4-15 (UBS-PH-4
§9), EXIT-3-02, -03, -04, -05, -07, -10, -11, -12, -14, -15 (UBS-PH-3 §9) and EXIT-2-05 …
EXIT-2-11 and EXIT-2-14 (UBS-PH-2 §9), with the metrics and risks marked deferred in those
plans. The generated
feature list UBS-PHF-5 now holds 389 FR, 72 NR, 50 CR and 35 scenarios. The goals G2 (finance),
G3, G4 and G5 are met in PH-5 with G6. Sections 1 to 11 below
are not rewritten: they describe PH-5 before this decision, the federation phase. PH-5 stays
unscheduled (DEC-023). It is re-baselined by a decision before it starts, with its own step
plan and exit criteria for the items received, and it is probably split into more than one phase.

## 1. Goal and business value

PH-5 connects organisations. Independently operated nodes resolve each other through the
federation registry, agree trust relationships, run VAE trees across nodes with network
fallback, and share BPUs (for example a contract or an investor register) whose Definition
changes need the parties' signatures. The browser kernel brings local-first use to the web.
It delivers business goal **G6**: two independent organisations operate a shared contract BPU
across their own nodes.

Measurable outcomes:
1. Two organisations, each on its own node, operate a shared contract BPU for ≥ 30 days with
   equal roots after every convergence (MET-BIZ-030).
2. A headquarters–subsidiary VAE tree across nodes survives a 24-hour parent outage with local
   work continuing (SCN-408, MET-OPS-050).
3. The browser kernel passes the conformance suite and meets NR-PERF-024 (MET-PERF-050).
4. Cell availability rises to 99.95% (NR-AVAIL-001 PH-5 target).

## 2. Systems and components in scope

| System | Components | Depth |
|---|---|---|
| FED | registry service, trust relationships, FED node module, shared-BPU coordination, aggregated child queries | new |
| NOD | cross-organisation sync transport, remote parent fallback, QUIC binding | extended |
| DVM | browser build (WASM, OPFS), shared-BPU structures, federation fallback | extended |
| WSP | browser-local kernel mode | extended |
| BPA | federation and shared-BPU clauses finalised; formal model STD-SYNC-012 | extended |
| EXC | federation-aware mirrors for sovereign and air-gapped deployments | extended |
| CTL | EU management region and EU Cells (if not advanced earlier by decision) | extended |
| WSP, BRG (contract-only) | Live Doc clauses and negotiation, e-signature ceremony and seals, external portal, War Room, contract migration (FR-OFFICE, FR-SIGN, FR-MIG-021…022) | new |

## 3. Feature list

The generated list is UBS-PHF-5: 42 FR, 1 NR, 8 CR and 3 scenarios (SCN-408, SCN-409,
SCN-411). The deferred scenario families SCN-101…110 and SCN-201…208 are not counted until a
decision schedules their packages (DEC-022).
Design coverage: all DSN items with **Phase** PH-5, including the whole FED chapter.

## 4. Dependencies

| Dependency | Kind | Needed by |
|---|---|---|
| EXIT-4-01…15 | prior exit | start |
| legal review of the E-SIGN/UETA ceremony design (CR-ESIGN-001…004) | external | month 3 |
| two pilot organisations for the shared-BPU pilot (for example a fund administrator and an asset manager) with legal agreements for data sharing | external | month 1 |
| browser support for OPFS and WASM performance (ASM-011) | external | month 2 |
| registry operators (UBOS plus at least one independent operator) | external | month 4 |

## 5. Out of scope for this phase

The long-term narratives excluded by the charter (UBS-META-00 §3.2) remain excluded:
organisational-governance protocols, intent economy, compute currencies and tokens are not
part of this phase or of any phase. Public blockchains are used only as optional timestamp
evidence (NTY), never as a system of record.

## 6. Deliverables

| Deliverable | Form |
|---|---|
| Federation registry service and FED node module | releases and operator guide |
| BPA 1.2 with federation and shared-BPU clauses | signed release |
| Browser kernel package | npm package with WASM kernel and OPFS adapter |
| Shared-BPU pilot report | signed by both organisations |
| Contract-only capabilities | Workspace release with clauses, e-signatures, portal and War Room; legal memo |

## 7. Verification plan

### 7.1 Methods used and why

| Method | Why in PH-5 |
|---|---|
| FORM | multi-party protocols need proofs (STD-SYNC-012) |
| SIM | partitions and concurrency across organisations |
| SEC | trust enforcement across organisational boundaries |
| CONF | browser kernel conformance; federation vectors |
| PILOT | G6 is defined by two real organisations |
| BENCH | browser local reads; cross-node fallback latency |

### 7.2 Suites and verification ranges

| Scope | Suite | VER range |
|---|---|---|
| shared-BPU protocol with 2–5 parties | SUITE-FED-SHARED | VER-SIM-8500…8599, VER-FORM-8500…8549 |
| trust enforcement and DID-bound mTLS | SUITE-FED-TRUST | VER-SEC-8500…8599 |
| remote parent outages | SUITE-FED-FALLBACK | VER-SIM-8600…8649 |
| shared-BPU pilot | SUITE-FED-PILOT | VER-PILOT-5000…5049 |
| browser kernel conformance and performance | SUITE-DVM-CONF, SUITE-DVM-BENCH | VER-CONF-0001…6299 (claimed profiles), VER-BENCH-0400…0449 |
| federation scenarios | SUITE-PH5-FED | VER-SCN-5000…5099 |
| contract-only capabilities and the E-SIGN/UETA review | SUITE-WSP-E2E | VER-SCN-5100…5149 |

VER numbering follows the allocation of the verification volume (UBS-VER-00 §3).

### 7.3 Environments and datasets

| Use | Environment |
|---|---|
| two organisations on separate nodes over the internet | two ENV-REF-SERVER instances connected by ENV-REF-WAN |
| browser kernel | ENV-REF-BROWSER |

Datasets: a shared contract with obligations and payment schedules; an investor register
shared between administrator and manager; synthetic partition schedules for simulation.

### 7.4 Pass thresholds

| Check | Threshold |
|---|---|
| shared-BPU formal model | 0 violations with 3 parties and crash injection |
| simulation | 0 divergence after convergence in 1,000,000 seeds |
| trust | 0 interactions outside a trust relationship accepted |
| pilot | 30 days of operation, equal roots after every convergence, both organisations sign acceptance |
| browser | 100% of claimed-profile vectors pass; NR-PERF-024 met |
| availability | NR-AVAIL-001 99.95% over 60 days |

### 7.5 Acceptance

The Phase Acceptance Board accepts PH-5 on the signed pilot report of both organisations, the
formal-model and simulation reports, the security report and the browser conformance report.

### 7.6 Regression policy

All earlier suites re-run; federation suites join the nightly runs.

## 8. Metrics

| Metric | Name | Target |
|---|---|---|
| MET-BIZ-030 | days of shared-BPU operation with equal roots after convergence | ≥ 30 |
| MET-OPS-050 | subsidiary local work during a 24-hour parent outage | 100% of local processes succeed |
| MET-OPS-051 | Cell availability over 60 days | ≥ 99.95% |
| MET-PERF-050 | browser point read p95 with 200,000 objects (NR-PERF-024) | ≤ 10 ms |

## 9. Exit criteria

| Exit | Criterion | Evidence |
|---|---|---|
| EXIT-5-01 | Shared-BPU formal model (STD-SYNC-012) checked with 0 violations | model report |
| EXIT-5-02 | SUITE-FED-SHARED, SUITE-FED-TRUST and SUITE-FED-FALLBACK pass | suite reports |
| EXIT-5-03 | Two organisations sign the shared-BPU pilot report (MET-BIZ-030) | signed pilot report |
| EXIT-5-04 | SCN-408 passes with a 24-hour parent outage (MET-OPS-050) | scenario report |
| EXIT-5-05 | Browser kernel passes the claimed-profile vectors and NR-PERF-024 (SCN-411) | conformance and benchmark reports |
| EXIT-5-06 | BPA 1.2 released with federation and shared-BPU vectors | release manifest |
| EXIT-5-07 | Registry replicated by at least one independent operator with signature-verified records | operator report |
| EXIT-5-08 | Traceability shows every PH-5 Must requirement covered; all earlier suites pass | traceability and regression reports |
| EXIT-5-09 | Contract-only capabilities (clauses, e-signature ceremony with independent seal verification, portal, War Room) pass their scenarios, and legal counsel approves the E-SIGN/UETA ceremony design (moved from EXIT-2-12, DEC-022) | scenario report, legal memo |

## 10. Risks and mitigations

| Risk | Description | L | I | Mitigation | Early warning | Owner |
|---|---|---|---|---|---|---|
| RSK-050 | Legal and data-sharing agreements between organisations take longer than the engineering | H | M | start legal work at phase start; template agreements | unsigned agreement at month 3 | product owner |
| RSK-051 | Shared-BPU protocol defects under partitions | M | H | formal model first; simulation with million-seed runs | any divergence | kernel lead |
| RSK-052 | Browser storage eviction and quotas limit usefulness (ASM-011) | M | M | eviction handling and re-sync (FR-SYNC-083); scope limits | eviction rate in beta | client lead |
| RSK-053 | Registry becomes a single point of failure or control | L | M | multiple operators, DNS fallback, cached resolution | registry outage alerts | platform lead |
| RSK-054 | E-SIGN ceremony not accepted by counsel (moved from RSK-025) | L | H | early legal review at design time; standard patterns | review comments requiring redesign | legal lead |

## 11. Reference duration and team assumption

Non-normative. 9–12 months. Team of 18–20, with 3 engineers dedicated to federation and
shared-BPU protocols and 2 to the browser kernel.

## 12. Scope received from PH-4 by DEC-137

**Informative until PH-5 is re-baselined.** The subsections below are the plan of PH-4 as it
stood before DEC-137, taken over unchanged except for their numbers: the goal of the platform
phase, its systems, dependencies, deliverables and verification plan. They describe the scope
PH-4 held of its own (Cells, the Control Plane, the Exchange, certification, workers, SQLite,
Box, desktop and mobile apps, sync, BPA 1.1). The scope PH-4 had received from PH-3 by DEC-116
is described by the phase note of DEC-116 that UBS-PH-4 carried, repeated in the phase note at
the head of this document, and by the phase notes of the items. The metrics MET-BIZ-020 …
MET-QUAL-040, the exit criteria EXIT-4-01 … EXIT-4-15 (except EXIT-4-11) and the risks
RSK-040 … RSK-047 stay defined in UBS-PH-4 §8 … §10, marked deferred to PH-5. Where the text
says PH-4, read PH-5; "EXIT-3-01…15" in the dependencies reads as the exit criteria of the
phases before.

### 12.1 Goal and business value (was UBS-PH-4 §1)

The platform phase turns the product into a platform. Multi-tenant Cells operated through the Control
Plane serve many small and mid-sized customers; the public Buk Exchange lets third parties
publish, license and get paid; the certification programme lets third parties implement or
embed the BPA; enterprise worker pools run batch work inside customers' networks. It
delivers business goal **G5**: at least 3 third-party Buks are published, and at least 1
third-party BPA implementation or embedding passes conformance. Devices arrive: the SQLite
adapter, the Box edition, desktop and mobile apps with offline work and sync, and BPA 1.1 with
the Sync profile.

Measurable outcomes:
1. A Cell serves ≥ 1,000 tenants (WL-TENANTS-1K) with NR-PERF targets met for all tenants
   (NR-SCAL-002, MET-PERF-040).
2. An online tenant migration between Cells completes with a write pause ≤ 30 s
   (NR-AVAIL-004).
3. ≥ 3 third-party Buks listed, licensed, invoiced and paid out (MET-BIZ-020).
4. ≥ 1 third-party implementation or embedding certified (MET-BIZ-021).
5. SOC 2 Type II audit period started for the Cell service with a clean readiness assessment
   (CR-SOC2-001, MET-SEC-040).
6. A field worker completes five offline days and syncs without data loss (SCN-401), and the
   SQLite adapter passes the storage suite and all BPA vectors (MET-QUAL-040).

### 12.2 Systems and components in scope (was UBS-PH-4 §2)

| System | Components | Depth |
|---|---|---|
| CTL | registry, placement, lifecycle, migration, upgrade waves, config rollout, usage, plans, entitlements, budgets, capacity, tiering policy, operator console, tenant portal | new |
| EXC | public Exchange: publishers, verification service, listings, licences, invoicing, payouts, advisories | new |
| NOD | Cell profile, per-tenant fairness at scale, worker role, usage metering, history tiering, admin endpoint, customer-operated node connectivity | extended |
| DVM | tiering reads, Cell-scale performance, embedding API for third parties | hardened |
| BPA | certification programme, certificate registry, extension registry for third parties, reference licensing | extended |
| FRG | publish to EXC; reproducible verification service | extended |
| WSP | Executable Books reader; languages ES, FR, DE, JA, ZH (NR-LOC-001) | extended |
| BRG | external e-signature providers; ERP and CRM adapters | extended |
| AGT | CTL budgets integration; self-hosted inference route for Cells | extended |
| DVM (devices) | SQLite adapter, sync structures, Box embedding | extended |
| NOD (devices) | Box desktop and mobile hosts, device sync, Box headless | extended |
| WSP (devices) | desktop and mobile apps, offline experience | extended |
| BPA (sync) | 1.1 Sync profile vectors; sync formal model | extended |

### 12.3 Dependencies (was UBS-PH-4 §4)

| Dependency | Kind | Needed by |
|---|---|---|
| EXIT-3-01…15 (except withdrawn exits) | prior exit | start |
| Tauri 2 mobile maturity verified (ASM-009) | external | month 2 |
| app store developer accounts and code-signing certificates | external | month 4 |
| cloud accounts in the US region for Cells; HSM for CTL CA and EXC keys | external | month 1 |
| SOC 2 auditor engaged; policies and controls in place (CR-SOC2-001…010) | external | month 1 |
| payment processor (PCI DSS Level 1) and tax service contracts | external | month 3 |
| at least three third-party publishers recruited; at least one implementer or embedder recruited (ASM-010) | external | month 2 |
| translation vendor | external | month 3 |

### 12.4 Deliverables (was UBS-PH-4 §6)

| Deliverable | Form |
|---|---|
| UBOS Cloud (Cells) general availability in the US region | service with status page and SLA 99.9% (NR-AVAIL-001) |
| Control Plane with operator console and tenant portal | service |
| Buk Exchange | public service and publisher documentation |
| Certification programme | procedure, certification environment, public certificate registry |
| Worker role | signed images and deployment guide |
| SOC 2 readiness report and audit period start | auditor letter |
| Box desktop (Windows, macOS, Linux) and mobile (iOS, Android) apps | signed installers and store listings |
| BPA 1.1 (Sync profile) | signed release |

### 12.5 Verification plan (was UBS-PH-4 §7)

#### 12.5.1 Methods used and why

| Method | Why in PH-4 |
|---|---|
| BENCH | multi-tenant scale, fairness, tiering, cost per tenant |
| FAULT, SIM | orchestration (migration, waves) under crashes; Cell failure isolation; offline sync convergence and rejections |
| FORM | sync formal model |
| SEC | CTL blindness, Exchange supply chain, residency, SOC 2 controls |
| CONF | certification reproduction; licence validation; usage chains |
| SCN | platform scenarios SCN-403, SCN-404, SCN-407, SCN-410 |
| INSP | SOC 2 control evidence; CTL architecture review |
| PILOT | third-party publishers and implementer as ecosystem pilots |

#### 12.5.2 Suites and verification ranges

| Scope | Suite | VER range |
|---|---|---|
| CTL blindness, orchestration, usage, scale | SUITE-CTL-BLIND, SUITE-CTL-ORCH, SUITE-CTL-USAGE, SUITE-CTL-SCALE | VER-SEC-7500…7549, VER-FAULT-7500…7599, VER-CONF-8700…8749, VER-BENCH-7500…7549 |
| Exchange publishing, verification, licences, money | SUITE-EXC-PUB, SUITE-EXC-VERIFY, SUITE-EXC-LIC, SUITE-EXC-MONEY | VER-CONF-7900…8099 |
| certification dry runs | SUITE-BPA-CERT | VER-CONF-8300…8399 |
| Cell-scale kernel and edge benchmarks | SUITE-DVM-BENCH, SUITE-NOD-BENCH | VER-BENCH-0300…0399, VER-BENCH-2200…2299 |
| cross-implementation equivalence | SUITE-DVM-XIMPL | VER-CONF-8600…8649 |
| worker result verification | SUITE-NOD-JOBS | VER-SEC-2400…2449 |
| platform scenarios | SUITE-PH4-PLATFORM | VER-SCN-4000…4099 |
| device sync, sync model, Sync profile vectors (items keep their PH-3 numbers, DEC-024) | SUITE-NOD-SYNC, SUITE-DVM-FORM, SUITE-DVM-CONF | VER-SIM-2200…2399, VER-FORM-0200, VER-CONF-5700…5899 |
| desktop and mobile apps (item keeps its PH-3 number) | SUITE-WSP-E2E | VER-SCN-3200…3399 |
| SQLite adapter | SUITE-DVM-STORE, SUITE-DVM-CONF | VER-CONF-8400…8403 (re-run on SQLite) |

VER numbering follows the allocation of the verification volume (UBS-VER-00 §3).

#### 12.5.3 Environments and datasets

| Use | Environment |
|---|---|
| multi-tenant scale and fairness | ENV-REF-CELL with WL-TENANTS-1K |
| migration between Cells | two ENV-REF-CELL instances |
| worker pools | customer-like network with egress restrictions |
| device tests | ENV-REF-BOX, ENV-REF-MOBILE |
| sync over poor networks | ENV-REF-WAN |

#### 12.5.4 Pass thresholds

| Check | Threshold |
|---|---|
| scale | NR-SCAL-002, NR-SCAL-007, NR-SCAL-009 and NR-SCAL-001 (PH-4 target) met |
| fairness | NR-PERF-022 met |
| tiering | NR-PERF-021 met; tiered versions remain provable |
| cost | NR-COST-003 and NR-COST-004 met |
| availability | NR-AVAIL-001 99.9% over the last 60 days before exit |
| migration | NR-AVAIL-004 met in 10 consecutive migrations of test tenants and 1 real tenant |
| CTL | 0 business-data paths found; orchestration exactly-once under crash injection |
| Exchange | reproducible verification 100%; licences validated offline; money ledger balanced |
| certification | reference DVM certified; ≥ 1 third party certified |
| residency | NR-PRIV-004: 0 out-of-region storage, processing or model calls |
| security | NR-SEC-006 and NR-SEC-007 (SLSA L3) met; 0 open critical or high findings |
| sync | NR-PERF-018 met; 0 data loss across 10,000 simulated offline/online cycles |
| devices | NR-PERF-023 and NR-SCAL-008 met; NR-PORT-001 platforms pass the device suite; NR-ACC-003 mobile targets met |
| SQLite | 100% of BPA vectors and the storage suite pass on SQLite (NR-PORT-003, NR-DET-002) |

#### 12.5.5 Acceptance

The Phase Acceptance Board accepts PH-4 with: the SOC 2 readiness report; signed statements
from three publishers that their Buks are listed and paid; the certificate of the third-party
implementation; and the scale and availability reports.

#### 12.5.6 Regression policy

All earlier suites re-run; Exchange Buks' scenarios run on every kernel minor
(NR-COMPAT-004); certified implementations are re-tested against every BPA patch release.

### 12.6 Reference duration and team assumption (was UBS-PH-4 §11)

Non-normative. 9 months. Team of 18–20 plus operations (SRE on-call rotation of at least 5),
an ecosystem and developer-relations function, and compliance support.
