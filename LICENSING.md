# Licensing

Licences per folder follow DEC-019 and DEC-028. Each folder carries its own licence file.
The source code is not public (DEC-145). The repository is public only for the time being;
the owner will make it private. The licences in the table below are under revision: they
are settled by the legal review (DEC-019) before any release.

| Folder | Component | Licence | File |
|---|---|---|---|
| `standard/` | `bpa-standard` | text of the standard: CC BY 4.0; schemas, conformance vectors and the build tools and reference oracle in `standard/tools/`: Apache-2.0 | `standard/LICENSE`, `standard/LICENSE-APACHE` |
| `verify/` | `ubos-verify` | Apache-2.0 | `verify/LICENSE` |
| `crates/ubos-sdk/` | `ubos-sdk` (the Rust SDK, DEC-078) | Apache-2.0 | `crates/ubos-sdk/LICENSE` |
| `crates/` | `ubos` (kernel, node, Forge) | AGPL-3.0-only as the open edition; a commercial licence is available for embedding and hosted use without AGPL obligations | `crates/LICENSE` |
| `packages/sdk-ts/` | `@ubos/sdk` (the TypeScript SDK, DEC-078) | Apache-2.0 | `packages/sdk-ts/LICENSE` |
| `packages/eng-ui/` | `@ubos/eng-ui` (the engineering UI prototype, DEC-078) | AGPL-3.0-only | `packages/eng-ui/LICENSE` |
| `packages/` | `ubos` (other clients) | per DEC-019 | — |
| `buks/` | `ubos-buks` (first content: the leave sample organisation `buks/leave/sample/`, DEC-110) | commercial (source available to customers) | — |
| `docs/` | specification, finance requirements, tools, reports | internal | — |

A crate outside the kernel, node and Forge (for example an SDK crate) states its own licence
in its `Cargo.toml` and overrides the workspace default.
