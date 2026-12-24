# BPA standard (`bpa-standard`)

The public standard of the UBOS Business Processing Architecture (DEC-028: component
`bpa-standard`, folder `standard/`). The normative source text is drafted in
`docs/50-system/30-standard/` and is released from here (DSN-BPA-001).

| Folder | Content (UBS-SYS-BPA-04) |
|---|---|
| `spec/` | clauses, JSON Schemas, ABNF grammars; from 1.0-rc12 `spec/parts/` holds the clauses and schemas of the optional parts, which are not part of BPA 1.0 (STD-CONF-006, DEC-117) |
| `vectors/<profile>/` | conformance vectors `VER-CONF-nnnn.json` |
| `proposals/` | change proposals `NNNN-title.md` with status |
| `errata/` | errata |
| `registry/` | extension and algorithm registries |

Releases are tagged `bpa-vX.Y.Z`, signed by the owner, and published with a manifest of file
hashes (DSN-BPA-001, DEC-030). BPA 0.1 is PH-0 step 3 (EXIT-0-01) and is frozen as tagged
(`bpa-v0.1.0`). BPA 1.0-rc1 (PH-1 step 1, EXIT-1-01, DEC-039) is released as `bpa-v1.0.0-rc1`
(DEC-045) and frozen as tagged. BPA 1.0-rc2 (PH-1 step 10, EXIT-1-14, DEC-064) adds the
Governance and Protocol profiles and is released as `bpa-v1.0.0-rc2` (DEC-069) and frozen as
tagged. BPA 1.0-rc3 (PH-1 step 12, DEC-071) adds the lifecycle declaration and `read.actions`
and is released as `bpa-v1.0.0-rc3` (DEC-072) and frozen as tagged. BPA 1.0-rc4 (PH-1 step 18,
DEC-079) adds the versioning messages and introspection queries of UBTP (STD-PROTO-014, -015)
and is released as `bpa-v1.0.0-rc4` and frozen as tagged. BPA 1.0-rc5 (PH-1 step 18d, DEC-082)
names the process of a failed `mutate` (STD-PROTO-010) and adds the replay vector of STD-CTX-012;
it is released as `bpa-v1.0.0-rc5` and frozen as tagged. BPA 1.0-rc6 (PH-1 step 18d-3a,
DEC-083) adds the resolutions of a revert (STD-VER-070, -071, STD-PROTO-014) and the effects
released without a commit to events subscriptions (STD-PROTO-012, STD-TIME-050); it is
released as `bpa-v1.0.0-rc6` and frozen as tagged. BPA 1.0-rc7 (PH-1 step 18d-3b, DEC-084)
runs the sheet checks on the sheets a merge brings in (STD-LGS-022) and lists the sheets in the
rule binding (STD-TIME-040); it is released as `bpa-v1.0.0-rc7`, and `spec/` and `vectors/`
hold it until a decision opens the next release. Its scope follows a rule stated in its `scope.json`: the scope of 1.0-rc1 plus the clauses of its six profiles that serve PH-1
gate 1b; the builder rejects a scope that differs from the rule. Vectors are only added; the
released vectors keep their identifiers and content, and a released vector that asserts a limit
the next release lifts is superseded (`vectors/superseded.txt`, STD-CONF-030).

The candidates 1.0-rc8 … 1.0-rc13 (PH-2 and PH-3) are described by their release notes
(`release/<version>/notes.md`). **BPA 1.0** (PH-3 step 7, DEC-126, DEC-129) is 1.0-rc13
released — the same clauses, schemas and vectors, file by file — with the version `1.0.0` and
the tag `bpa-v1.0.0`; `spec/` and `vectors/` hold it, and `release/1.0/` has its scope, notes,
coverage report and manifest. A final release states `final: {candidate, tag}` in its
`scope.json`, and the builder checks that it is its candidate (DSN-BPA-001).

| Release | Folder | Tag |
|---|---|---|
| BPA 0.1 | `release/0.1/` | `bpa-v0.1.0` |
| BPA 1.0-rc1 … 1.0-rc13 | `release/1.0-rc1/` … `release/1.0-rc13/` | `bpa-v1.0.0-rc1` … `bpa-v1.0.0-rc13` |
| **BPA 1.0** | `release/1.0/` | `bpa-v1.0.0` |

## Building a release (DEC-032)

The normative text lives in `docs/50-system/30-standard/`; everything under `spec/`, `vectors/`
and `release/<version>/` except `scope.json` is generated — never edit it by hand.

```sh
python3 standard/tools/genvectors.py      # vectors from the cases, expected results from the oracle
python3 standard/tools/build_release.py   # the current release (1.0): clauses, schemas, checks, coverage, manifest
```

Both run from `bash docs/tools/regen_all.sh`. Python 3.9 or later, standard library only.

| Path | Content |
|---|---|
| `release/<version>/scope.json` | clauses and profiles of the release (edited by hand; since 1.0-rc1 with its scope rule) |
| `release/<version>/notes.md` | release notes: content, changes, known limits (edited by hand, listed in the manifest) |
| `release/<version>/coverage.md` | MUST-clause coverage by vectors (MET-QUAL-003) |
| `release/<version>/manifest.json` | SHA-256 of every released file and the manifest content identifier |
| `tools/bpa/` | reference oracle: canonical JSON, values, classes, store, tree, adapter operations (STD-CONF-005) |
| `tools/cases/` | vector cases per area |
| `tools/genvectors.py`, `tools/build_release.py` | generator and release builder |

An adapter runs a vector by executing `setup` and `steps` in order and comparing each result
with `expect` (STD-CONF-001, STD-CONF-005). Vectors tagged `prototype` are required of the
PH-0 prototype (EXIT-0-03).

Nothing here depends on the implementation (DEC-028). Licences: text CC BY 4.0
(`LICENSE`); schemas and vectors Apache-2.0 (`LICENSE-APACHE`).
