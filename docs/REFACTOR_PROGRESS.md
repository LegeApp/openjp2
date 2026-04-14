# Refactor progress checklist (tracks `REFACTORING_PLAN.md`)

This file is **not a plan**. It is a **checklist of what has been done** relative to `REFACTORING_PLAN.md`,
kept in the same phase order (0–17) so we can see what is complete, what is partial, and what is next.

Notes:
- The tactical Phase G teardown subplan under `.cursor/plans/` was used to break Phase 6 into safe steps,
  but **Phase numbers here always refer to `REFACTORING_PLAN.md`.**
- “Done” means **materially complete** and backed by the test gates in `docs/TEST_GATES.md`.

## Summary (by original phases)

| Plan phase | Status | High-signal notes |
|---|---|---|
| **Phase 0 — Preparation & Tooling** | **Partial** | Test gates exist; no clippy/bench harness yet. |
| **Phase 1 — Memory Allocator Unification (`malloc.rs`)** | **Done** | `opj_malloc/opj_calloc/opj_realloc/opj_free` now use Rust global allocator (no mixed allocators). |
| **Phase 2 — Image & Component Ownership (`image.rs`, `c_api_types.rs`)** | **Not started** | `opj_image_comp` hazards not addressed yet. |
| **Phase 3 — Stream Abstraction (`stream.rs`)** | **Done** | In-memory stream path + tests. |
| **Phase 4 — Codec & C-API Surface (`codec.rs`, `openjpeg.rs`)** | **Partial** | `read_header` failure cleanup done; null checks `|→||` done; larger API work deferred. |
| **Phase 5 — J2K Parameters & CP/TCP (`types.rs`, `j2k`)** | **Partial** | Significant ownership migration in CP/TCP; some remaining C-owned fields. |
| **Phase 6 — J2K Teardown & Drop (`j2k` destroy/Drop)** | **Done** | Teardown hardening + ownership conversions; drop no longer panic-prone; tests green. |
| **Phase 7 — JP2 Container Layer (`jp2.rs`)** | **Partial** | A few safety fixes; no full JP2 cleanup pass yet. |
| **Phase 8 — Tier 2 Packet Assembly (`t2.rs`, `bio.rs`, `pi.rs`)** | **Not started** |  |
| **Phase 9 — Tile Coder/Decoder (`tcd.rs`)** | **Not started** |  |
| **Phase 10 — Tier 1 Entropy Coding (`t1.rs`, `mqc.rs`)** | **Not started** |  |
| **Phase 11 — DWT Hot Path (`dwt.rs`)** | **Not started** (except a correctness hotfix) | Debug overflow hotfix landed; no perf refactor. |
| **Phase 12 — MCT Hot Path (`mct.rs`)** | **Not started** |  |
| **Phase 13 — HTJ2K Decoder (`ht_dec.rs`)** | **Not started** |  |
| **Phase 14 — Supporting Modules** | **Not started** |  |
| **Phase 15 — Threading & Parallelism** | **Not started** |  |
| **Phase 16 — In-Memory Stream Path** | **Done** | Covered as part of Phase 3 work. |
| **Phase 17 — Public API Redesign** | **Not started** |  |

## Phase-by-phase checklist

### Phase 0 — Preparation & Tooling
- [x] **Test gates exist** (`docs/TEST_GATES.md`) and are used in refactors.
- [x] **Safety rails tests exist**: `tests/repeat_encode.rs`, `tests/roundtrip.rs`, `tests/encode_to_vec.rs`, `tests/stream_mem.rs`.
- [ ] **Clippy gate** (documented and/or CI): `cargo clippy --all-features -- -D warnings`.
- [ ] **Benchmark harness** (criterion or equivalent) before hot-path work.
- [ ] **Dependency audit actions** (e.g. `rayon` feature-gating/removal if dead).
- [ ] **Conformance suite** beyond self-roundtrip (golden decode/encode interop).

### Phase 1 — Memory Allocator Unification (`malloc.rs`)
- [x] Unify allocation strategy (avoid “C malloc vs Rust Vec/Box” mixing across the crate).
  - `opj_malloc/opj_calloc/opj_realloc/opj_free` route through Rust global allocator on `std`.
  - Aligned allocation variants also route through Rust allocator on `std`.
- [ ] Optional cleanup: consider removing `malloc.rs` long-term once internal callers are fully Rust-owned (keep for C-API boundary).

### Phase 2 — Image & Component Ownership (`image.rs`, `c_api_types.rs`)
- [ ] Remove `Copy` hazards and move component/pixel buffers to Rust-owned containers.
- [ ] Make ownership transfer in encode paths explicit (`take()`-style).

### Phase 3 — Stream Abstraction (`stream.rs`, `types.rs`)
- [x] In-memory stream variants + coverage (`tests/stream_mem.rs`). (Commit: `f7e98ef`)

### Phase 4 — Codec & C-API Surface (`codec.rs`, `openjpeg.rs`)
- [x] `Codec::read_header()` failure path destroys image to avoid leaks/ambiguous ownership.
- [x] C-API null checks use short-circuit `||` (no eager eval `|`).
- [ ] Optional: add `Codec` drop-order regression tests (beyond existing teardown stress).

### Phase 5 — J2K Parameters & CP/TCP ownership (`types.rs`, `j2k`)
- [x] `opj_cp.comment` as owned `Option<CString>` (Commit: `9378572`)
- [x] `opj_cp.tcps` as `Vec<opj_tcp>` (Commit: `d7f6ee9`)
- [x] `opj_tcp.tccps` as `Vec<opj_tccp>` (Commit: `fb12c0c`)
- [x] PPM/PPT marker tables + merged buffers owned (Commit: `86379bf`)
- [x] MCT slabs owned (Commit: `2e240a6`)
- [x] `opj_tcp.m_data` migrated to Rust-owned bytes (Phase G work)
- [ ] Remaining CP/TCP pointer fields (e.g. encoder matrix / other C-allocated fields) to migrate.

### Phase 6 — J2K Teardown & Drop (`j2k`)
- [x] Fix teardown correctness issues (panic/UB in encoder/decoder specific params).
- [x] Drop no longer relies on a diverge-prone `m_is_decoder` flag; uses the enum discriminant.
- [x] `cstr_index` internal ownership migrated to Rust-owned storage (markers, tiles, per-tile markers/tp arrays).
- [x] Internal vs external (`opj_destroy_cstr_index`) destruction split to avoid leaks.
- [x] Teardown loops simplified where `Vec` already owns payloads.

### Phase 7 — JP2 Container Layer (`jp2.rs`)
- [x] Small safety fix: avoid blindly assuming decoder param in color postprocessing.
- [ ] Full JP2 cleanup pass per plan (byteorder dep evaluation, pointer math cleanup, etc.).

### Phases 8–17
- [ ] Not started (tracked in `REFACTORING_PLAN.md`).

## Next up (strict plan order)
1. **Finish Phase 0** (skip clippy/bench per current decision; do remaining dependency/conformance actions as desired).
2. Start **Phase 2** (image/component ownership).

## Phase 0 note (dependency audit progress)
- [x] `rayon` is now feature-gated behind `parallel` (no longer pulled into default builds).

