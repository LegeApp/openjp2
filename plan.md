# Plan: openjp2 → 100% Idiomatic Rust (Endgame-Aligned)

## TL;DR
Transform the ~42k-line c2rust-derived OpenJPEG port into idiomatic Rust: no C surface, minimal unsafe (hot-path only), clean module boundaries. Strategy: clean slate → recover salvageable module splits from broken branch → follow the endgame's dependency-ordered 21-step checklist to transform each module bottom-up. Every commit = `cargo check` + full test suite green.

## Decisions (Locked)
- Remove ALL C-FFI surface (#[no_mangle], extern "C", callbacks)
- Remove C reference files (src/lib/openjp2/)
- Remove all stale root artifacts
- Audit and remove unused dependencies
- Recover+iterate from broken branch
- Per-module or per-concern commits
- Breaking API changes acceptable
- Pre-existing DWT edge artifact is known/accepted (not blocking)

## Current State (HEAD = 424be21 on refactor/idiomatic-hotpath)
- 38 .rs files under src/, ~42k lines
- ~300 unsafe blocks, ~1600 raw *mut pointers
- ~225 opj_malloc/free/calloc/realloc call sites
- Module splits done: tier1/ (4 files), j2k/ (1 mod.rs), t2/ (3 submodules)
- src/coders/ has bio.rs + tgt.rs but is ORPHANED (not in lib.rs)
- src/lib/openjp2/ has ~53 C reference files
- Both src/bio.rs (old) AND src/coders/bio.rs (refactored) exist
- Both src/tgt.rs (old) AND src/coders/tgt.rs (refactored) exist
- src/mqc.rs only in root (no coders/ version)
- DWT is monolithic src/dwt.rs (no dwt/ directory)
- No foundation/ or numeric/ directories yet
- Files not on endgame checklist: fprintf.rs, ht_dec.rs, main.rs, tester_main.rs, t1_luts.rs, t1_ht_luts.rs, pi.rs, tcd.rs, dwt.rs

---

## Pre-Phase: Clean Slate (1 commit)

**Goal:** Remove all artifacts that no longer belong. Reduce confusion.

1. Delete `src/lib/` entirely (all C reference files — available via git history)
2. Delete `src/CMakeLists.txt`
3. Delete root artifacts: `jp2_encoder`, `jp2_encoder.exe`, `lear-colorquant3.png`, `lear.png`, `test1.jp2`
4. Delete stale docs: `JP2_HANDOFF_2026-04-13.md`, `agent_comms.txt`, `broken-branch-changes.md`, `REFACTORING_PLAN.md`, `docs/REFACTOR_PROGRESS.md`, `docs/ALLOC_OWNERSHIP.md`
5. Wire orphaned `src/coders/` into `lib.rs` — replace `mod bio` and `mod tgt` with the coders module (or merge refactored versions into active files)
6. Audit `Cargo.toml` — remove `wide` if unused, evaluate `sprintf`/`once_cell`
7. Update `.gitignore`

**Verify:** `cargo check` + `cargo test`

---

## Phase 0: Recover Module Splits from Broken Branch (2-4 commits)

Cherry-pick pure file-move refactors from `broken/pre-dwt-refactor`. These are reorganizations that reduce monolith sizes without logic changes.

### 0.1: Foundation + Numeric modules (*parallel*)
- `src/foundation/` — move consts.rs, math.rs, profiler.rs, function_list.rs
- `src/numeric/` — move invert.rs, sparse_array.rs
- Update lib.rs module declarations

### 0.2: Coders module completion
- Move mqc.rs into src/coders/
- Wire coders module into lib.rs as the canonical location for bio, tgt, mqc

### 0.3: DWT module split
- Cherry-pick `src/dwt/` (int53, layout, norms, partial, real97, tile) from broken branch
- 3,361 lines → focused sub-modules

### 0.4: PI module split (if clean on broken branch)
- Move pi sub-modules

**Verify after each:** `cargo check` + `cargo test`

---

## Phase 1: Foundation Utilities (Steps 1-3) — 1 commit

Per endgame: these are already near-final. Minimal work.

- **Step 1: math.rs** — KEEP. ~130 lines, 0 unsafe. Already clean. Optional: add edge-case tests.
- **Step 2: function_list.rs** — KEEP. ~24 lines, 0 unsafe. Done.
- **Step 3: profiler.rs** — KEEP. ~120 lines, 0 unsafe, feature-gated. Done.

**Verify:** `cargo check` + `cargo test`

---

## Phase 2: Support Coders (Steps 4-6) — 3 commits

These must be done before T2/T1 can be cleaned. Dependency: bio before tgt, tgt before mqc.

### Step 4: bio.rs — REPLACE INTERNALS (1 commit)
- Current: src/bio.rs has ~230 lines, 10 unsafe blocks (raw pointer state machine)
- src/coders/bio.rs already has refactored safe `&mut self` methods
- Action: Activate the coders/bio.rs version, update all callers (t2, tgt) to use safe BioReader/BioWriter wrappers
- Remove old src/bio.rs
- End state: safe bit-IO layer, raw pointer surface gone internally

### Step 5: tgt.rs — REPLACE INTERNALS (*depends on step 4*)  (1 commit)
- Current: ~380 lines, 7 unsafe blocks
- src/coders/tgt.rs already exists (refactored)
- Action: Replace raw node allocation with Vec<TagTreeNode>, make encode/decode use BioReader/BioWriter, remove memset-style init
- End state: small owned internal subsystem

### Step 6: mqc.rs — MODERNIZE CAREFULLY (*depends on step 4*) (1 commit)
- Current: ~??? lines, hot-path arithmetic coder, pointer-backed byte buffer
- Action: introduce safer byte-buffer wrappers around bp/start/end, keep state tables exact, reduce unsafe scope
- DO NOT rewrite recklessly — keep algorithm faithful
- End state: unsafe reduced but not zero; MqEncoder/MqDecoder interfaces emerging

**Verify after each:** `cargo check` + `cargo test`

---

## Phase 3: Image, Stream, Container (Steps 7-11) — 5 commits

### Step 7: image.rs — STRENGTHEN (1 commit)
- Current: ~850 lines, 18 unsafe blocks
- Already has Vec<i32>-backed component storage, safe data accessors
- Action: Add/finish comps(), comps_mut(), safe component slice APIs. Move remaining raw image-comp access in OTHER modules onto these APIs.
- Add `has_data()`, `data_mut_ptr()` methods (the ones a00155f tried to call before they existed)
- End state: ownership center for image/component data

### Step 8: stream.rs — SPLIT LOGIC (1 commit)
- Current: ~650 lines, 14 unsafe blocks
- Already uses Read+Seek / Write+Seek
- Action: Split Rust-native stream path from callback compatibility path. Make Rust-native the standard internal path. Quarantine CustomStream.
- End state: Stream is Rust-first

### Step 9: cio.rs — SHRINK (1 commit)
- Current: ~120 lines, 6 unsafe blocks
- Action: Keep only tiny endian/buffer helpers. Remove out-parameter style. Maybe merge into bytes helper.
- End state: tiny utility file

### Step 10: jp2.rs — KEEP, CONTINUE CLEANUP (1 commit)
- Current: ~850+ lines, 0 unsafe (already pure Rust!)
- Action: Continue cleaning toward Result instead of OPJ_BOOL. Keep box parsing/writing separated from J2K state.
- End state: stable container layer

### Step 11: sparse_array.rs — KEEP (skip or minimal)
- Current: ~350 lines, 15 unsafe blocks for SIMD
- Action: Adjust only as needed for DWT partial path. Maybe add tests.
- End state: small utility module

**Verify after each:** `cargo check` + `cargo test`

---

## Phase 4: Kernel/Support Math (Steps 12-13) — 1-2 commits

### Step 12: invert.rs — KEEP (1 commit or skip)
- Already fairly Rusty with slices and SmallVec
- Action: Light cleanup, add tests if missing

### Step 13: mct.rs — KEEP (1 commit)
- Current: ~320 lines, 6 unsafe blocks
- Action: Move toward slice-based transform kernels, reduce raw pointer surface
- End state: clean internal math backend

**Verify:** `cargo check` + `cargo test`

---

## Phase 5: Internal Models and Codec Façade (Steps 14-16) — 3 commits

### Step 14: types.rs — REPLACE INTERNALS (*depends on phases 2-3*) (1 commit)
- Current: ~900+ lines, 1 unsafe (mem::zeroed)
- Still carries raw pointer fields: cp_comment, cp_matrice, mct_data
- Action: Replace with Rust-owned types (Option<String>, Option<Vec<i32>>, typed MCT enums). Remove mem::zeroed().
- End state: canonical internal Rust-native config/state types

### Step 15: codec.rs — PROMOTE (*depends on step 14*) (1 commit)
- Current: ~600+ lines, 1 unsafe
- Already wraps J2K/JP2 into Codec enum and owns event manager
- Action: Make this the main internal session façade. Return richer Rust results (not OPJ_BOOL). Bridge encode.rs and decode path to cleaned internals.
- End state: real internal codec/session layer

### Step 16: event.rs — KEEP (1 commit or skip)
- Current: ~150 lines, 1 unsafe
- Already mostly fine
- Action: Eventually make higher-level paths use structured errors more, event_msg! less
- End state: compatibility logging/event layer

**Verify:** `cargo check` + `cargo test`

---

## Phase 6: Public API Promotion (Steps 17-18) — 2 commits

### Step 17: encode.rs — PROMOTE (*depends on step 15*) (1 commit)
- Current: ~400+ lines, 1 unsafe
- Already has EncodeQuality, EncodePreset, Rgb8EncodeSettings
- Action: Expand as safe public encoder API. Make it call codec.rs / internal Rust-native session APIs, NOT openjpeg.rs.
- End state: main user-facing encoding module

### Step 18: lib.rs — REORGANIZE (*depends on all above*) (1 commit)
- Action: Default exports = safe Rust API (Codec, Stream, image types, encode/decode helpers). Stop publicly re-exporting c_api_types. Move FFI surface behind feature flag or `ffi` module.
- End state: Rust-first crate root

**Verify:** `cargo check` + `cargo test` + `cargo doc`

---

## Phase 7: Quarantine and Delete (Steps 19-21) — 2-3 commits

### Step 19: openjpeg.rs — QUARANTINE (1 commit)
- Current: ~700+ lines, 40+ unsafe blocks
- Action: Stop letting internal modules depend on it. Move behind feature flag or ffi/ module. Make it call into codec.rs/stream.rs/image.rs.
- End state: optional compatibility shell

### Step 20: c_api_types.rs — QUARANTINE (1 commit)
- Current: ~500+ lines, 15+ unsafe blocks (C type mirror)
- Action: Stop using as default public vocabulary. Move internal modules to native Rust primitives. Sever dependency on malloc.
- End state: compatibility-only type mirror

### Step 21: malloc.rs — DELETE (*depends on all callsites migrated*) (1 commit)
- Current: ~250 lines, 10+ unsafe blocks
- Action: All callsites already migrated by this point. Delete file. If aligned allocation still needed for one hotpath, move tiny helper near that hotpath.
- End state: deleted or reduced to tiny private helper

**Verify:** `cargo check` + `cargo test` + `grep -rn 'opj_malloc\|opj_free' src/` returns 0

---

## Cross-Cutting Concerns (woven into steps above)

### OPJ_BOOL → bool
- Convert per-module as each module is touched. By Phase 5, all internal functions use bool.

### Error handling → Result<T, E>
- Introduce `OpjError` enum during Phase 5 (types.rs/codec.rs)
- Propagate with `?` as modules are cleaned

### extern "C" removal
- Remove per-module: dwt.rs `floor()` → `f64::floor()`, memcpy → `.copy_from_slice()`, etc.
- By Phase 7, `grep -rn 'extern "C"' src/` returns 0 (except if DWT fn pointers kept for perf)

### Blanket #![allow(...)] removal
- Move to per-module allows as each module is cleaned
- Final cleanup in Phase 6 step 18

### Hot-path files (DWT, T1, TCD, PI, HT-dec)
- These are NOT in the endgame's 21-step list because they are LARGE modules being split in Phase 0
- After Phase 0 splits, address them alongside adjacent steps:
  - DWT: alongside sparse_array (step 11) and mct (step 13)
  - T1/tier1: alongside mqc (step 6)
  - TCD: alongside image (step 7) and types (step 14)
  - PI: alongside t2 (already split)
  - HT-dec: lower priority, after main path is clean
- Goal: safe-by-default with unsafe only for perf-critical inner loops

### opj_image_comp.data Vec migration (THE hard problem)
- DO NOT attempt until Phase 5 (types.rs cleanup)
- Keep #[repr(C)] during transition
- Test with OPENJP2_ROUNDTRIP_PIXEL_STRICT=1
- Was attempted on broken branch and failed; needs fresh careful approach

---

## Relevant Files (All Phases)

| File | Label | Phase | Notes |
|------|-------|-------|-------|
| `src/lib/` (dir) | DELETE | Pre | C reference files |
| `src/CMakeLists.txt` | DELETE | Pre | Stale build artifact |
| Root artifacts | DELETE | Pre | jp2_encoder, images, old docs |
| `src/math.rs` | KEEP | 1 | Already clean |
| `src/function_list.rs` | KEEP | 1 | Already clean |
| `src/profiler.rs` | KEEP | 1 | Already clean |
| `src/bio.rs` → `src/coders/bio.rs` | REPLACE INTERNALS | 2 | Refactored version exists but orphaned |
| `src/tgt.rs` → `src/coders/tgt.rs` | REPLACE INTERNALS | 2 | Same situation |
| `src/mqc.rs` | MODERNIZE CAREFULLY | 2 | Hot path, preserve algorithm |
| `src/image.rs` | STRENGTHEN | 3 | Ownership center |
| `src/stream.rs` | SPLIT LOGIC | 3 | Rust-native + callback quarantine |
| `src/cio.rs` | SHRINK | 3 | Tiny utility |
| `src/jp2.rs` | KEEP | 3 | Already 0 unsafe |
| `src/sparse_array.rs` | KEEP | 3 | SIMD utility |
| `src/invert.rs` | KEEP | 4 | Already Rusty |
| `src/mct.rs` | KEEP | 4 | Kernel module |
| `src/types.rs` | REPLACE INTERNALS | 5 | Owned config/state types |
| `src/codec.rs` | PROMOTE | 5 | Internal session façade |
| `src/event.rs` | KEEP | 5 | Logging layer |
| `src/encode.rs` | PROMOTE | 6 | Public encoder API |
| `src/lib.rs` | REORGANIZE | 6 | Rust-first exports |
| `src/openjpeg.rs` | QUARANTINE | 7 | FFI shell |
| `src/c_api_types.rs` | QUARANTINE | 7 | FFI type mirror |
| `src/malloc.rs` | DELETE | 7 | After all callsites gone |
| `src/dwt.rs` | SPLIT+SAFETY | 0+4 | Module split then safety pass |
| `src/tcd.rs` | OWNERSHIP | 0+5 | Heavy malloc user |
| `src/pi.rs` | SPLIT+OWNERSHIP | 0+5 | Module split then Vec migration |
| `src/tier1/` | SAFETY | 2+4 | Already split, reduce unsafe |
| `src/ht_dec.rs` | SAFETY | Late | Lower priority |

---

## Verification

1. **After each commit:** `cargo check` + `cargo test` (all 15+ tests pass)
2. **After Phase 2 (coders):** bio/tgt callers all use safe wrappers
3. **After Phase 3 (image):** `grep -rn 'comp\.data\b' src/` — all access through safe methods
4. **After Phase 7 (quarantine):** `grep -rn 'extern "C"\|#\[no_mangle\]' src/` returns 0 (or feature-gated only)
5. **After Phase 7 (malloc delete):** `grep -rn 'opj_malloc\|opj_free' src/` returns 0
6. **Final:** `cargo clippy --all-features -- -D warnings` clean
7. **Visual:** Roundtrip test output matches pre-refactor baseline (DWT edge bug excepted)

---

## Further Considerations
1. **Pre-existing DWT roundtrip bug:** ~5500 pixels differ in lossless roundtrip. Known since before refactoring. Fix by comparing forward DWT against C reference, but NOT blocking this plan.
2. **no_std support:** Feature-gated. Verify Vec/Box usage doesn't break it during Phase 7.
3. **Parallel/rayon:** Dead code in DWT. Defer to after DWT safety pass, then add proper parallel paths.
