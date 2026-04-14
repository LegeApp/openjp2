# Tactical refactor progress (openjp2-test-rustier)

Short reference: what is done vs not done relative to the tactical plan.  
(Does not replace `REFACTORING_PLAN.md` or the Cursor plan file.)

| Phase | Status | Notes |
|-------|--------|--------|
| **Repo + workflow** | Done | Git initialized in crate root; branch `refactor/idiomatic-hotpath`; `.gitignore` updated; baseline + incremental commits. |
| **A — Safety rails** | Mostly done | `repeat_encode`, `roundtrip`, `encode_to_vec` tests exist; optional meta-test helper not added. |
| **B — Allocator / ownership audit** | In progress | `docs/ALLOC_OWNERSHIP.md`; **`opj_cp.comment` → `Option<CString>`**; **`opj_cp.tcps` → `Vec<opj_tcp>`** (encoder/decoder allocate with `default()` + `collect`; `opj_j2k_cp_destroy` runs `opj_j2k_tcp_destroy` per tile then `clear()` — no `opj_free(tcps)` slab). Deeper work: nested `tccps` buffers, PPM, etc. |
| **C — Stream + in-memory encode** | Done | `Cursor<Vec<u8>>` stream variants; `encode_rgb8_to_jp2_vec` uses memory; `tests/stream_mem.rs`. |
| **D — Image buffer safety** | Not started | Remove `Copy`/`opj_image_comp` hazards; slice views at MCT/DWT boundaries. |
| **E — Split `j2k.rs`** | Done (step 1) | `src/j2k.rs` → `src/j2k/mod.rs` (same crate path `mod j2k;`). Further file splits (markers/encoder/…) not done. |
| **DWT debug overflow** | Done (hotfix) | `decode_1` / `decode_partial_1` use `wrapping_add`/`wrapping_sub` so debug builds match C-style `i32` wavelet math (fixes overflow on some decodes, e.g. `test2.jp2`). |
| **F — CP/TCP → owned containers** | In progress | **`comment` and `tcps` done** (`Vec<opj_tcp>` with explicit `&mut (&mut (*cp).tcps)[i]` indexing where raw `*mut opj_cp_t` paths require Rust 2024-safe autoref). Remaining: per-tile `tccps` and other malloc’d fields, PPM buffers, MCT matrices. |
| **G — Teardown / Drop** | Not started | `Drop` becomes trivial; fewer manual `opj_*` destroys. |
| **H — Hot paths (MCT, DWT, T1)** | Not started | After B–G; slices then SIMD/parallelism if benchmarked. |
| **I — Threading** | Not started | `rayon` / `opj_j2k_set_threads` or document unsupported. |

**Last updated:** 2026-04-13 (session).
