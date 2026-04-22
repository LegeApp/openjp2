# DWT Handoff — 2026-04-21

This document is the handoff for the next agent continuing the pure-Rust refactor from the current `dwt-safe-refactor-2026-04-15` branch state.

## Immediate rule

Before every commit, run the main roundtrip gate that now also writes visual artifacts:

```powershell
cargo test -q --test roundtrip encode_decode_roundtrip -- --nocapture
```

What this confirms now:

- decode/encode/decode roundtrip still works
- `roundtrip-visual/` gets a JP2 + PNG pair from `encode_decode_roundtrip`
- `docs/ROUNDTRIP_TIMING.md` updates for the current commit hash

Leave `docs/ROUNDTRIP_TIMING.md` unstaged unless the user explicitly wants it committed.

## Current DWT state

The DWT split is materially underway and is no longer in the old single-file/pointer-soup shape.

### What is already in place

- `src/dwt/int53.rs`, `src/dwt/real97.rs`, `src/dwt/layout.rs`, `src/dwt/partial.rs`, `src/dwt/tile.rs`, `src/dwt/norms.rs`, `src/dwt/types.rs`
- 9-7 whole-tile decode scratch sizing bug fixed using `V8DwtBufMut`
- 9-7 packed inverse decode now works over typed `opj_v8_t` groups instead of reconstructing oversized flat `f32` slices
- 9-7 partial decode uses borrowed decode views and borrowed partial output windows
- 9-7 partial decode now uses slice-based sparse-array helpers at the float boundary
- 5-3 partial decode now also uses slice-based sparse-array helpers for writeback/final read
- DWT encode/decode view constructors take `&mut opj_tcd_tilecomp_t` instead of raw tile pointers
- TCD DWT dispatch and MCT traversal have been converted from pointer walking to slices in the obvious orchestration loops

### Recent relevant commits

- `7a2e461` `refactor(tcd): use slices in mct component traversal`
- `9f787ac` `refactor(dwt): borrow partial decode output windows`
- `a80ce82` `refactor(dwt): drop packed scratch pointer helpers`
- `28f70e5` `refactor(dwt): decode packed wavelets via typed groups`
- `68c81f5` `test(roundtrip): write visual artifacts for main roundtrip`
- `b6654db` `refactor(dwt): use slice helpers at sparse array boundary`

## Work just completed in the current uncommitted state

If you are reading this after a context handoff but before the next commit, also expect:

- `src/numeric/sparse_array.rs`: new `sparse_array_read_i32` and `sparse_array_write_i32`
- `src/dwt/partial.rs`: partial 5-3 path switched to those slice helpers

This should be compiled and roundtrip-tested before commit.

## Remaining DWT work

DWT itself is no longer the blocker it was a few sessions ago, but it is not done. The remaining work is mostly boundary cleanup and type cleanup, not scary algorithm surgery.

### High-confidence remaining tasks inside DWT

1. Remove the remaining `from_raw_parts` / `from_raw_parts_mut` constructors from `src/dwt/types.rs`.
   Current count is concentrated there.
   The next move is to push more of that view construction behind safe accessors on `opj_tcd_tilecomp_t` and, later, move `resolutions` off raw pointers in TCD types.

2. Reduce remaining `OPJ_INT32` / C-alias usage in DWT safe paths.
   The hot kernels are mostly on `i32` / `f32` now, but the edges still mirror C typedefs more than necessary.

3. Mirror the float sparse-array cleanup in any remaining integer read paths.
   `partial.rs` is much better now, but there are still `sparse_array_read` / `write` raw-pointer APIs underneath. Long term those should become internal primitives, not the common call surface.

4. Continue shrinking `src/dwt/types.rs`.
   This file is the main DWT “surface area debt” file now, not the kernels.
   It still owns:
   - raw-resolution slice reconstruction
   - raw tile data slice reconstruction
   - decode-view assembly
   The right direction is to make TCD provide safer component/resolution access directly.

5. Revisit `src/dwt/partial.rs` for readability.
   The architecture is much improved, but the window propagation logic is still dense and C-shaped.
   This is likely a decomposition/documentation pass, not a correctness rescue.

### Estimated remaining effort for DWT itself

- Kernel-level correctness/safety cleanup remaining: about 2-4 focused sessions
- DWT API/boundary cleanup into TCD-owned safe access: about 3-5 focused sessions
- Optional polish/perf/documentation pass after that: 1-2 sessions

Practical total to call DWT “materially refactored enough to stop being top priority”:

- about 1 to 2 weeks of focused work
- or about 6 to 10 medium-sized commits if the pace stays similar

## DWT-adjacent modules: current reality

### TCD

This is the real adjacent dependency and the most important bridge between DWT and eventual J2K cleanup.

Current rough pointer/legacy hotspots from a simple search:

- `src/tcd/rate_alloc.rs`: ~80 raw-pointer/C-shape hits
- `src/tcd/tcd_decode.rs`: ~78
- `src/tcd/tile_init.rs`: ~44
- `src/tcd/tcd_encode.rs`: ~40
- `src/tcd/cblk.rs`: ~31

Interpretation:

- The obvious traversal loops are getting better
- The deeper allocation, setup, decode windowing, and rate allocation surfaces are still heavily C-shaped
- TCD remains the main dependency wall between cleaned DWT kernels and meaningful J2K refactor progress

### MCT

There is no standalone `src/mct/` directory in this layout right now; MCT logic is not yet a clean isolated Rust subsystem.
The important part for DWT-adjacent work is that the obvious TCD-side MCT component traversal has already been made slice-based.
Deeper MCT cleanup is still future work but is not the immediate blocker.

### PI / T2 / Tier1

Raw-hit counts from the current codebase:

- `src/pi/opj_pi.rs`: ~276
- `src/tier1/mod.rs`: ~222
- `src/t2/t2_decode.rs`: ~141
- `src/t2/t2_encode.rs`: ~75
- `src/coders/bio.rs` and `src/coders/mqc.rs`: not counted above, but both remain low-level legacy modules

Interpretation:

- These are still much farther from “safe Rust core” than DWT is
- They are upstream/downstream packet/block machinery, not good next targets if the immediate goal is to finish the transform/tile boundary first

### J2K

Current rough hotspot counts:

- `src/j2k/markers.rs`: ~159
- `src/j2k/j2k_codec.rs`: ~87
- `src/j2k/j2k_encode.rs`: ~74
- `src/j2k/index.rs`: ~59
- `src/j2k/j2k_decode.rs`: ~37

Interpretation:

- The teardown/ownership work already done in J2K was valuable
- But the remaining J2K work is still orchestration-heavy and pointer-heavy
- It is not the right immediate next refactor target if the tile pipeline under it is still unstable or still C-shaped

## How far away is J2K as a serious target?

Short answer: still not next.

The fastest path to a meaningful J2K refactor is not “jump into J2K now.” It is:

1. finish DWT boundary cleanup
2. clean the TCD tile-component / resolution / window / allocation interfaces
3. only then take J2K orchestration passes that can rely on safer TCD/DWT surfaces

If you jump into J2K too early, you mostly end up wrapping raw TCD/PI/T2 state instead of actually simplifying it.

## Recommended route to J2K

### Stage 1: finish DWT/TCD transform boundary

Goal:

- DWT entry points take clean Rust views
- TCD no longer walks raw tile-component arrays in the main transform/MCT/DC-level-shift paths
- partial decode windows/data buffers have safer ownership

Expected effort:

- about 1-2 weeks

### Stage 2: finish TCD setup/teardown/windowing surfaces

Goal:

- safer access to tile comps/resolutions/data/data_win
- fewer raw-pointer fields used directly in encode/decode setup
- rate allocation and tile init moved toward slice/Vec access

Expected effort:

- about 2-4 weeks

This is likely the real prerequisite for serious J2K work.

### Stage 3: only then attack J2K orchestration

Goal:

- simplify marker/state-machine/orchestration code without dragging raw tile memory concerns through every change
- continue converting CP/TCP-owned and packet/marker-owned data to Rust containers

Expected effort:

- about 3-6 weeks for a meaningful Phase-5/6/7 quality jump
- longer if done in parallel with PI/T2/Tier1 cleanup

## Recommended priority order from here

1. Finish DWT boundary cleanup.
2. Push safe accessors/ownership into TCD tile component and resolution handling.
3. Clean TCD setup/decode windowing/rate allocation.
4. Reassess whether PI/T2 or J2K gives the better next leverage point.

If the goal is “get to J2K in a way that sticks,” TCD is the bridge, not an optional detour.

## Concrete next tasks for the next agent

### Best next code task

Refactor `src/dwt/types.rs` and the relevant `opj_tcd_tilecomp_t` access patterns so DWT view construction stops calling `from_raw_parts(_mut)` directly.

Why this is next:

- it is now the biggest remaining DWT-local C-shaped seam
- it unlocks cleaner TCD work rather than just polishing already-clean kernels

### Good follow-up after that

Convert the obvious TCD decode/setup loops that still use raw tile component pointers:

- `src/tcd/tcd_decode.rs`
- `src/tcd/tile_init.rs`
- `src/tcd/rate_alloc.rs`

### Do not do next unless explicitly redirected

- full J2K refactor
- PI refactor
- T2 refactor
- Tier1 refactor

Those are still heavier and lower leverage than the DWT/TCD boundary work.
