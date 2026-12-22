---
id: UBS-STD-02
title: BPA Standard — Object Model (OBJ)
status: draft
phase: PH-0
depends_on: [UBS-STD-01]
---

# BPA Standard — Object Model (OBJ)

## 1. Objects and versions

### STD-OBJ-001 — Object
- **Clause:** An object is identified by its `object_id` (STD-FND-015) and belongs to exactly one tenant and one VAE. It has an unbounded sequence of immutable versions per branch. For objects of Ledger kind, "version" means "entry" (STD-KIND-020).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0300…0304
- **Satisfies:** FR-MODEL-014, FR-TEN-011
- **Notes:** An object has no mutable state. "Current state" is the version selected by a snapshot.

### STD-OBJ-002 — Object version envelope
- **Clause:** Every stored object version MUST consist of an envelope (`DAT-ObjectVersion`) and a body. The version hash MUST be computed over the canonical envelope with `body_ref` set to the body's content identifier (domain tag `ubos.version.v1`). The body's content identifier is the chunk identifier of its canonical bytes (domain tag `ubos.chunk.v1`) when the body is a single chunk (STD-OBJ-008); ledger entry bodies use the same rule (STD-KIND-020). Envelope members listed as required MUST be present.
- **Grammar / Schema:** `DAT-ObjectVersion`
- **Conformance vectors:** VER-CONF-0305…0329
- **Satisfies:** FR-VER-011, FR-PROOF-012, FR-TIME-021
- **Notes:** Transaction time is not in the envelope. It belongs to the commit, so identical content committed twice deduplicates to the same version hash.

```yaml
DAT-ObjectVersion:
  object_id: { type: text, required: true, description: "UUID of the object" }
  class: { type: text, required: true, description: "canonical URI of the class object (no selectors)" }
  class_version: { type: text, required: true, description: "content-id of the class version used" }
  schema_version: { type: integer, required: true, description: "schema version of the class at write time" }
  kind: { type: enum, required: true, description: "definition | system | raw_document (ledger entries use DAT-LedgerEntry)" }
  slug: { type: text, required: true, description: "locator slug at this version" }
  valid: { type: period, required: true, description: "valid-time period; Definition kind only, else {from: null, to: null}" }
  state: { type: text, required: false, description: "lifecycle state, when the class has a lifecycle" }
  body_ref: { type: text, required: true, description: "content-id of the body (canonical JSON of own field values)" }
  encryption: { type: map, required: false, description: "per-field encryption descriptors (STD-OBJ-010)" }
  predecessor: { type: text, required: false, description: "content-id of the previous version on the same branch line, absent for creation" }
  tombstone: { type: boolean, required: false, description: "true when this version ends the object (ended, or hidden on a child branch)" }
  provenance_ref: { type: text, required: false, description: "content-id of the derivation record for logic-produced versions (STD-TXN-030)" }
```

### STD-OBJ-003 — Version body holds own values only
- **Clause:** The body MUST contain only the values set at this object (for fields of the class and its extensions). Inherited defaults and computed fields MUST NOT be stored unless the class declares them `materialized: true`, in which case they MUST be recomputable and verified on write.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0330…0339
- **Satisfies:** FR-MODEL-025, FR-MODEL-044
- **Notes:** Computed values are derived. Materialisation is a performance option with a correctness check.

### STD-OBJ-004 — Locator and slug changes
- **Clause:** The locator of an object is `(vae, class, slug)`. A slug change MUST produce a new version with the new slug. The platform MUST keep a redirect from the old locator to the `object_id` for at least the retention period of the object's versions.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0340…0344
- **Satisfies:** FR-MODEL-014
- **Notes:** —

### STD-OBJ-005 — Ending an object
- **Clause:** Objects of Definition kind are never deleted. They are *ended* by a version with `tombstone: true` and a valid-time start. Ended objects MUST remain readable at earlier `asof` and `time` coordinates. Referential rules (`restrict`, `nullify`, `cascade_end`) MUST be applied when an object is ended.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0345…0359
- **Satisfies:** FR-MODEL-045, FR-VER-012
- **Notes:** Physical disposal is a retention function (STD-PROOF-060), not a version operation.

### STD-OBJ-013 — Creating an object again after a revert
- **Clause:** An object whose timeline on a branch is empty — every period of it was ended from the start by the revert of the commit that created it (STD-VER-070, STD-VER-071) — MAY be created again on that branch under the same object identifier. A `create` change that names such an object MUST be accepted when it names the class the object has, and MUST be refused with `TXN.ALREADY_EXISTS` when it names another class. A `create` over an object that has a timeline, ended or not, is refused with `TXN.ALREADY_EXISTS` as before; an ended object is made valid again by an `update` (STD-OBJ-005).

  The new timeline starts at the valid-time start of the new `create` and holds nothing of the earlier one. The first version of the new timeline names the head the revert left (the tombstone) as its `predecessor`, so the chain of versions of the identifier is unbroken, and its version hash differs from the version the reverted commit wrote even when slug, body and valid time are equal. The slug MAY differ from the earlier one; the rules of STD-OBJ-004 apply to it as to a new object. The earlier history stays readable: a read with a `time`, `commit` or `tag` coordinate before the revert returns the object as it then was, and the commits, the revert and the journal are unchanged. Every other rule of a `create` applies (defaults, validations, the lifecycle start state, policies).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0410…0424
- **Satisfies:** FR-VER-071, FR-VER-073, FR-PKG-044
- **Notes:** Since 1.0-rc12 (DEC-117 item 3, finding CL-1 of PH-2 step 23). Until 1.0-rc11 a `create` over any existing identifier was refused and an `update` of an empty timeline answered `QRY.NOT_FOUND_AT_TIME`: an identifier whose creation was reverted could never be used again, so a reverted Buk installation or upgrade could not be staged again when the later archive shipped an object the reverted one had created (FR-PKG-044). The installation of a Buk (STD-PKG-020) writes an item whose timeline is empty as a `create`; a version staged again after a revert names another loader branch with `loader` when the earlier loader branch still exists. An object is never created again while it has a timeline, so two timelines of one identifier never overlap in valid time on a branch. Ledger entries are not objects with a timeline; an entry identifier is never used again.

## 2. Bodies, chunks and blobs

### STD-OBJ-008 — Chunking
- **Clause:** Bodies and blobs larger than 64 KiB MUST be split into content-defined chunks with a target size of 64 KiB (minimum 16 KiB, maximum 256 KiB), using the chunking function specified in `DAT-ChunkingParams`. The body or blob is then represented by a manifest of chunk IDs. Smaller content is a single chunk.
- **Grammar / Schema:** `DAT-ChunkingParams`
- **Conformance vectors:** VER-CONF-0360…0374
- **Satisfies:** FR-PROOF-013, NR-COST-001
- **Notes:** A standardised chunking function makes deduplication and sync interoperable between implementations.

```yaml
DAT-ChunkingParams:
  algorithm: { type: enum, required: true, description: "fastcdc-v2020" }
  min_size: { type: integer, required: true, description: "16384" }
  avg_size: { type: integer, required: true, description: "65536" }
  max_size: { type: integer, required: true, description: "262144" }
  manifest: { type: composite, required: true, description: "{chunks: [content-id], total_size: integer, media_type: text}" }
```

### STD-OBJ-009 — Size limits
- **Clause:** Implementations MUST support bodies up to 16 MiB and blobs up to 5 GiB. They MAY support more. A body larger than the configured limit MUST be rejected with `MODEL.OBJECT_TOO_LARGE`. The size of a body is the length in bytes of its canonical JSON (STD-FND-001) after validation, measured on the complete body that a create or an update produces.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0375…0379
- **Satisfies:** FR-FILE-012
- **Notes:** —

## 3. Field encryption

### STD-OBJ-010 — Encrypted fields and field commitments
- **Clause:** A field whose effective classification is `personal` or `sensitive_personal` MUST be stored encrypted with AEAD (AES-256-GCM or XChaCha20-Poly1305) under the subject key named by the class's `subject_key` declaration. The body MUST hold, in place of the plaintext:
  - the ciphertext;
  - a key reference `(subject_id, key_version)`;
  - a field commitment `H(ubos.field-commit.v1 || salt || canonical(plaintext))` with a random 16-byte salt stored inside the ciphertext.

  Hashes and trees cover this stored form only (AR-020).
- **Grammar / Schema:** `DAT-EncryptedField`
- **Conformance vectors:** VER-CONF-0380…0399
- **Satisfies:** FR-PROOF-071, FR-PROOF-072, FR-PROOF-053
- **Part:** `Erasure` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** The commitment lets evidence packs prove a disclosed value without revealing undisclosed ones. Destroying the key leaves every hash valid.

  Since 1.0-rc8 (DEC-093):
  - **Subject.** `subject_key` is `self` (the object is the subject) or the name of an unprotected text or reference field: the subject ID is the text, or the object ID the reference names. A class without `subject_key` stores its fields as they are. An object whose subject key field has no value cannot store a protected value (`MODEL.CONSTRAINT_VIOLATED`).
  - **Stored form.** The version hash and the trees cover the stored form, and archives carry it. Reads, merges, rules and logic see the plaintext. The commitment member is named `commitment`.
  - **Keys.** Subject keys live in the key service, outside business data and archives. The adapter operation `subject_key {subject_id, rotate}` creates or rotates a key; later writes use the new key version, and earlier versions stay readable.
  - **Disclosure.** `disclose {branch, object_id, field}` returns `{value, salt, commitment}`, and the pure operation `verify_disclosure {commitment, salt, value}` checks it. `stored_form` returns the body as stored.
  - **Conformance.** `nonce`, `ct`, `salt` and `commitment` are random per implementation and are implementation-dependent members (STD-CONF-005, rule 6).

```yaml
DAT-EncryptedField:
  enc: { type: enum, required: true, description: "aes-256-gcm | xchacha20-poly1305" }
  key: { type: composite, required: true, description: "{subject_id: text, key_version: integer}" }
  nonce: { type: text, required: true, description: "base64url nonce" }
  ct: { type: text, required: true, description: "base64url ciphertext of canonical({salt, value})" }
  commitment: { type: text, required: true, description: "content-id of the field commitment (named commit before 1.0-rc8)" }
```

### STD-OBJ-011 — Reading erased fields
- **Clause:** When the key of an encrypted field has been destroyed, reads MUST return the marker `{"erased": true, "commitment": <commitment>}` for that field. Operations that require the value MUST fail with `PROOF.VALUE_ERASED`.
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0400…0404
- **Satisfies:** FR-PROOF-073, SCN-016
- **Part:** `Erasure` — optional part, not part of BPA 1.0 (STD-CONF-006, DEC-117)
- **Notes:** Since 1.0-rc8 (DEC-093):
  - **Erasure.** The adapter operation `erase_subject {subject_id, reason}` destroys a subject key. The fields of every version encrypted under it read as markers, and hashes and proofs stay valid.
  - **Value required.** A disclosure and a new protected value for the subject fail with `PROOF.VALUE_ERASED`. An update of other fields keeps the erased fields as stored.
  - **Unavailable keys.** A key the key service cannot provide for now makes reads fail with `IAM.KEY_UNAVAILABLE` (DSN-DVM-834), distinct from erasure; `key_availability` simulates it.
  - **Naming.** The marker member is named `commitment` (`commit` before 1.0-rc8).

### STD-OBJ-012 — Equality lookups on encrypted fields
- **Clause:** A field declared `lookup: equality` MAY additionally store a keyed blind index `HMAC(tenant_lookup_key, normalised value)` for uniqueness and equality queries. Blind indexes MUST use a per-tenant key and MUST be destroyed together with the subject key when the field is erased. The index MUST be `hmac-sha256:` followed by the lowercase hexadecimal HMAC-SHA-256, keyed with the 32-byte tenant lookup key, over the UTF-8 canonical JSON (STD-FND-001) of the value after validation and normalisation (STD-FND-020…027).
- **Grammar / Schema:** —
- **Conformance vectors:** VER-CONF-0405…0409
- **Satisfies:** AR-021, FR-MODEL-013
- **Notes:** This replaces deterministic encryption for most lookups.
