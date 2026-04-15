# Refactor Homes And T2 Plan (2026-04-15)

This note captures where current root files should live structurally, and a small-step plan for hardening/alignment of the already-split `t2` module using `openjp2-test-rustier-broken-pre-dwt` as reference.

## Recommended Homes

- `src/codec.rs`
  - Home: keep at crate root for now (`codec` is still top-level orchestrator).
  - Refactor focus: narrow C-style bool/raw-pointer surfaces behind internal helpers; keep public `Codec` facade stable.

- `src/encode.rs`
  - Home: keep at crate root as user-facing safe API.
  - Refactor focus: continue routing through cleaned internals (`codec`/`stream`) and avoid direct legacy glue expansion.

- `src/event.rs`
  - Home: keep at crate root macro boundary; treat as compatibility/logging layer.
  - Refactor focus: gradually shift callers toward typed errors while preserving event callback behavior.

- `src/fprintf.rs`
  - Home: move under `src/ffi/` when convenient (`file-io` compatibility shim).
  - Refactor focus: keep isolated; avoid growth.

- `src/image.rs`
  - Home: keep at crate root (core model).
  - Refactor focus: continue making this the ownership center for component data and safe accessors.

- `src/jp2.rs`
  - Home: keep at crate root (container subsystem).
  - Refactor focus: split only if needed by concern (box parsing/writing), not by arbitrary size.

- `src/t1_ht_luts.rs`
  - Home: under `src/tier1/` eventually (lookup-table support for tier1/ht decoder).
  - Refactor focus: low-risk relocation and namespacing.

- `src/t1_luts.rs`
  - Home: under `src/tier1/` eventually.
  - Refactor focus: low-risk relocation and namespacing.

- `src/types.rs`
  - Home: keep centralized for now; long-term split by domain after active algorithmic migrations settle.
  - Refactor focus: avoid broad churn while T2/TCD/J2K structural work is in flight.

## T2 Priority

T2 is a high-value next hardening target because it is already split here and can now be aligned/validated systematically, similar to the successful TCD recovery.

Current structure:
- `src/t2/mod.rs`
- `src/t2/t2_types.rs`
- `src/t2/packet_len.rs`
- `src/t2/t2_decode.rs`
- `src/t2/t2_encode.rs`

Donor structure:
- `src/t2/mod.rs`
- `src/t2/t2_types.rs`
- `src/t2/packet_len.rs`
- `src/t2/t2_decode.rs`
- `src/t2/t2_encode.rs`

## Small-Step Hardening Checklist (safe order)

1. Snapshot commit before T2 hardening edits.
2. Diff local `src/t2/*` vs donor `src/t2/*` to identify intended structural deltas.
3. Align imports in split files to current module layout:
   - `foundation::consts`, `foundation::math`, `coders::*`, `pi::*`, etc.
4. Ensure `src/t2/mod.rs` re-exports exactly what current callers need.
5. Build (`cargo check`) and fix unresolved symbols/visibility only.
6. Run focused tests first (`repeat_encode`, `encode_to_vec`, then `roundtrip`).
7. If stable, run full `cargo test` and commit.

## Initial Risk Hotspots For T2 Split

- Segment/chunk ownership paths touching `opj_realloc` / `opj_free`.
- Packet length/marker interactions used by J2K marker writer/reader.
- Any implicit reliance on root-module glob imports (`use super::*`).

## Definition Of Done For T2 Split

- `cargo check` passes.
- `cargo test` passes.
- Visual roundtrip output remains acceptable.
- Split `src/t2/*` remains source-of-truth with no regressions in roundtrip behavior.
