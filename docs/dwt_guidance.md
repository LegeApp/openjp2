`dwt.rs` is the last big file, but it is **not** another `j2k` or `tcd` situation.

It fits into the architecture as a **kernel module**, not a state-orchestration module.

That means the right refactor strategy is different:

* `j2k`, `tcd`, `t2`, `pi` wanted **ownership and API redesign first**
* `dwt` wants **kernel isolation, data-layout cleanup, and performance-preserving safe wrappers first**

So the one-line philosophy is:

**DWT should become a small set of pure transform kernels over typed buffers, with tile-level orchestration kept thin.**

That is the right destination.

The file already shows the split trying to emerge:

* `dwt_safe` as a slice-based 5-3 inverse helper
* `dwt_local` as the legacy pointer-based local working-state
* forward 5-3 and 9-7 row/column kernels
* full-tile inverse decode
* partial-tile inverse decode via sparse arrays
* norms and stepsize helpers  

And your own refactor plan already treats `dwt.rs` as the dedicated **DWT hot path** phase, which is exactly right.

## How DWT fits into the current architecture

DWT sits in the middle of the tile pipeline, not at the top:

* **encode path**: tile samples → DWT → T1/T2 path
* **decode path**: T1/T2 reconstructed coeffs → DWT inverse → MCT / level shift / final tile data

TCD calls into DWT as a transform step in the tile pipeline, which matches your earlier TCD framing. 

That means DWT should **not** own:

* codestream/session logic
* packet logic
* tile geometry ownership
* component allocation policy

It should only own:

* wavelet lifting math
* deinterleave/interleave
* whole-tile inverse transform
* partial-tile inverse transform
* stepsize/norm utilities

So architecturally, DWT wants to become more like:

* `mct.rs`, but bigger and hotter
* less like `tcd.rs` or `j2k.rs`

## Does it need special handling?

Yes, but not because it is “scary” in the same way as HT decode.

It needs special handling because it is:

* one of the hottest files in the crate
* one of the biggest unsafe hotspots after `j2k` and `tcd`
* split between **reversible 5-3** and **irreversible 9-7**
* split between **whole-tile decode** and **partial-tile decode**
* already partly mid-transition, since there is both `dwt_safe` and `dwt_local` in the same file 

So the special handling is:

### 1. Do not try to “Rustify everything at once”

This is a kernel file. Preserve performance and behavior first.

### 2. Separate kernels from orchestration

The math should become pure-ish slice kernels.
Tile/sparse-array plumbing should become thin wrappers.

### 3. Keep 5-3 and 9-7 distinct

Do not over-unify them too early. They have different data types and different performance characteristics.

### 4. Keep whole-tile and partial-tile decode distinct

Partial decode is architecturally different because of sparse-array interaction. It should stay separate until the core kernels are clean. 

---

# The right mental model for refactoring DWT

Think of `dwt.rs` as **four submodules**, not one file:

## 1. Integer 5-3 kernels

* forward 1D
* inverse 1D
* row kernels
* column kernels

## 2. Float 9-7 kernels

* forward 1D
* inverse 1D
* row kernels
* column kernels

## 3. 2D orchestration

* full-tile encode/decode
* working-buffer allocation
* iteration over resolution levels

## 4. Partial decode / sparse-array support

* sparse-array initialization
* ROI window propagation
* partial inverse lifting

That is the right split.

---

# What to do first

## Step 1: Split the file by responsibility

I would create something like:

* `dwt/mod.rs`
* `dwt/int53.rs`
* `dwt/real97.rs`
* `dwt/tile.rs`
* `dwt/partial.rs`
* `dwt/norms.rs`

### What goes where

#### `int53.rs`

* `dwt_safe`
* `dwt_local` replacement for integer path
* `decode_1_safe`
* `decode_1`
* `decode_partial_1`
* `opj_dwt_deinterleave_h`
* `opj_dwt_interleave_h`
* `opj_dwt_interleave_v`
* 5-3 forward row/column helpers
* `opj_dwt_encode` eventually dispatches through here 

#### `real97.rs`

* 9-7 constants: `alpha`, `beta`, `gamma`, `delta`, `K`, `invK`
* `opj_dwt_encode_step1_combined`
* `opj_dwt_encode_step2`
* `opj_dwt_encode_1_real`
* `opj_v8dwt_encode_step1`
* `opj_v8dwt_encode_step2`
* forward 9-7 row/column helpers 

#### `tile.rs`

* `opj_dwt_encode_procedure`
* `opj_dwt_encode`
* `opj_dwt_encode_real`
* `opj_dwt_decode`
* `opj_dwt_decode_tile`
* working-buffer orchestration
* resolution-loop scaffolding

#### `partial.rs`

* `opj_dwt_init_sparse_array`
* `opj_dwt_decode_partial_tile`
* partial window logic
* sparse-array reads/writes 

#### `norms.rs`

* `opj_dwt_norms`
* `opj_dwt_norms_real`
* `opj_dwt_getnorm`
* `opj_dwt_getnorm_real`
* `opj_dwt_encode_stepsize`
* maybe `opj_dwt_max_resolution`

This split is the first thing I would do.

---

## Step 2: Choose the canonical kernel API

Right now the file has both:

* pointer-based `dwt_local`
* slice-based `dwt_safe` 

That tells you the intended direction already.

The canonical API should be:

### for 5-3 inverse 1D

```rust
pub struct Dwt53 {
    pub dn: i32,
    pub sn: i32,
    pub cas: i32,
}

impl Dwt53 {
    pub fn inverse_1d(&self, data: &mut [i32]) { ... }
    pub fn inverse_1d_partial(&self, data: &mut [i32], ...) { ... }
}
```

### for 9-7 forward 1D

```rust
pub struct Dwt97 {
    pub dn: i32,
    pub sn: i32,
    pub cas: i32,
}

impl Dwt97 {
    pub fn forward_1d(&self, data: &mut [f32]) { ... }
}
```

That should become the core kernel layer.

## Step 3: Keep low-level row/column pack/unpack helpers, but make them slice-based

Functions like:

* `opj_dwt_deinterleave_h`
* `opj_dwt_interleave_h`
* `opj_dwt_interleave_v`
* `opj_dwt_fetch_cols_vertical_pass`
* `opj_dwt_deinterleave_v_cols` 

are really **buffer-layout helpers**, not codec logic.

These should become safe helpers over slices and strides.

For example:

```rust id="hfztt2"
fn deinterleave_h(src: &[i32], dst: &mut [i32], dn: usize, sn: usize, cas: usize) { ... }

fn interleave_h(src: &[i32], dst: &mut [i32], sn: usize, dn: usize, cas: usize) { ... }

fn interleave_v_col(
    src: &[i32],
    dst: &mut [i32],
    stride: usize,
    sn: usize,
    dn: usize,
    cas: usize,
) { ... }
```

That is a very good early cleanup target.

---

## Step 4: Treat whole-tile decode and partial decode as separate top-level flows

This is important.

Current `opj_dwt_decode()` already branches on `whole_tile_decoding`:

* whole tile → `opj_dwt_decode_tile`
* partial tile → `opj_dwt_decode_partial_tile` 

Keep that separation. Do **not** try to merge them.

Why:

* whole-tile decode is a straight transform pipeline
* partial decode is sparse/ROI-driven and uses `sparse_array`
* the correctness hazards are different

So your top-level DWT API should explicitly preserve both modes.

---

## Step 5: Refactor whole-tile decode before partial decode

`opj_dwt_decode_tile()` is the main transform hot path. That should become the clean reference implementation first. 

The order I would use:

1. clean 1D 5-3 inverse kernel
2. clean row/column interleave helpers
3. clean whole-tile inverse decode orchestration
4. only then partial decode

That keeps the simpler path as your correctness anchor.

---

## Step 6: Keep optimization strategy conservative at first

This file already contains:

* loop unrolling
* “inplace” variants
* parallel safe variants under feature flags
* vector-width constants like `NB_ELTS_V8` and `VREG_INT_COUNT` 

That means it is already half-optimized and half-refactored.

The wrong move would be to try to outsmart it before you stabilize the structure.

So:

### first pass

* keep scalar algorithms faithful
* keep existing unrolling where harmless
* remove pointer unsafety by introducing slices and typed workspace structs
* do not add new SIMD yet

### second pass

* measure
* decide whether the “safe” version is enough
* then add explicit SIMD or portable-simd if needed

Given your performance goals, DWT **is** the file where SIMD may eventually matter more than in `ht_dec`. Your plan’s performance expectations reflect that. 

But not before the structure is clean.

---

# Does DWT need special performance handling?

Yes, but the kind of special handling is:

## 1. Preserve cache-friendly row/column working buffers

`opj_dwt_encode_procedure` allocates a temporary aligned buffer and processes rows/columns in chunks. That is not accidental. 

So when refactoring:

* do not replace all temporary buffers with fancy abstractions that obscure contiguity
* preserve explicit workspaces
* make them owned Rust buffers, but still contiguous and reusable

Example target:

```rust id="1mpzep"
struct DwtWorkspaceI32 {
    scratch: Vec<i32>,
}

struct DwtWorkspaceF32 {
    scratch: Vec<f32>,
}
```

These should be passed down explicitly.

## 2. Keep integer and float paths separate

5-3 and 9-7 are not just variants of the same thing. Their numerical behavior and optimization opportunities differ. Keep separate modules and separate workspaces.

## 3. Keep partial decode logic isolated

Sparse-array / ROI decode is special-case plumbing, not a generic DWT concern. Isolate it.

---

# What not to do

Do **not**:

* try to force a single generic “DWT<T>” over `i32` and `f32`
* try to unify 5-3 and 9-7 too early
* try to fully eliminate all low-level loop structure before benchmarking
* mix partial sparse-array logic into the main kernel layer
* preserve both `dwt_safe` and `dwt_local` forever

The file is already telling you that `dwt_safe` is the direction and `dwt_local` is the legacy scaffold. 

---

# The concrete refactor map I would give an agent

## Phase A: split and classify

1. Split `dwt.rs` into `int53`, `real97`, `tile`, `partial`, `norms`.
2. Move norms/stepsize helpers first.
3. Move `opj_dwt_max_resolution` into `tile` or `norms`.

## Phase B: establish canonical kernel APIs

4. Make `Dwt53` and `Dwt97` typed structs.
5. Make slice-based 1D kernels the canonical implementation.
6. Convert interleave/deinterleave helpers to safe slice/stride functions.

## Phase C: clean full-tile orchestration

7. Refactor `opj_dwt_decode_tile()` around:

   * workspace allocation
   * resolution loop
   * horizontal pass
   * vertical pass
8. Refactor `opj_dwt_encode_procedure()` the same way.

## Phase D: then partial decode

9. Keep sparse-array setup in `partial.rs`.
10. Refactor `opj_dwt_decode_partial_tile()` separately from the whole-tile path.
11. Share only the pure 1D kernels and low-level interleave helpers.

## Phase E: performance pass

12. Benchmark safe scalar kernels.
13. Compare with legacy pointer kernels.
14. Only then decide on:

* keeping loop unrolling
* using rayon
* adding SIMD
* adding architecture-specific fast paths

---

# The specific architectural fit

Relative to the current repo architecture:

* **J2K** decides codestream structure
* **TCD** orchestrates tile pipeline
* **T2/T1** handle packet/block entropy paths
* **DWT** should be a pure transform engine that TCD calls
* **MCT** should remain adjacent but separate

So DWT should end up looking more like a self-contained math backend than like another stateful codec subsystem.

That is why it is the right “last big file.” Once the state-heavy modules are cleaned up, DWT can be turned into a compact, explicit transform layer.

---

# My bottom line

`dwt.rs` does need special handling, but the special handling is not “be extra afraid.”

It is:

* treat it as a **kernel module**
* split **5-3**, **9-7**, **whole-tile**, and **partial-tile**
* make slice-based kernels canonical
* keep workspaces explicit and contiguous
* refactor structure first, then tune for performance

If I had to summarize it in one sentence:

**DWT should become a clean transform backend with explicit workspaces and slice-based kernels, not another pointer-heavy orchestrator.**

I can turn this into the same kind of **function-by-function rewrite map** for `dwt.rs` next.

--

Yes — here is the `dwt.rs` version of the `t1`-style refactor map.

The big idea is:

**Do not refactor DWT as one file. Refactor it as kernels + layout helpers + tile orchestration + partial/sparse decode.**

That matches what the file already wants to be:

* small math helpers
* 1D 5-3 kernels
* 1D 9-7 kernels
* row/column interleave/deinterleave helpers
* 2D whole-tile encode/decode
* 2D partial sparse-array decode
* norms/stepsize utilities

---

# 1. The target structure

I would split `dwt.rs` into:

* `dwt/mod.rs`
* `dwt/int53.rs`
* `dwt/real97.rs`
* `dwt/layout.rs`
* `dwt/tile.rs`
* `dwt/partial.rs`
* `dwt/norms.rs`

## What each file should own

### `int53.rs`

Everything for reversible integer 5-3:

* `dwt_safe`
* replacement for `dwt_local`
* `decode_1_safe`
* `decode_1`
* `decode_partial_1`
* `decode_partial_1_parallel`
* `opj_idwt53_h`
* `opj_idwt53_h_inplace`
* `opj_idwt53_v`
* `opj_idwt53_v_inplace`
* `opj_dwt_encode_and_deinterleave_h_one_row`
* `opj_dwt_encode_and_deinterleave_v`

### `real97.rs`

Everything for irreversible float 9-7:

* `opj_v8_t` replacement
* `v8dwt_local`
* constants `alpha/beta/gamma/delta/K/invK`
* `opj_dwt_encode_step1_combined`
* `opj_dwt_encode_step2`
* `opj_dwt_encode_1_real`
* `opj_v8dwt_encode_step1`
* `opj_v8dwt_encode_step2`
* `opj_v8dwt_decode`
* `opj_dwt_encode_and_deinterleave_h_one_row_real`
* `opj_dwt_encode_and_deinterleave_v_real`

### `layout.rs`

Pure buffer shuffling:

* `opj_dwt_deinterleave_h`
* `opj_dwt_interleave_h`
* `opj_dwt_interleave_v`
* `opj_dwt_fetch_cols_vertical_pass`
* `opj_dwt_deinterleave_v_cols`

### `tile.rs`

Whole-tile orchestration:

* `opj_dwt_encode_procedure`
* `opj_dwt_encode`
* `opj_dwt_encode_real`
* `opj_dwt_decode`
* `opj_dwt_decode_tile`
* `opj_dwt_decode_real` if present

### `partial.rs`

Sparse-array / ROI path:

* `opj_dwt_init_sparse_array`
* `opj_dwt_decode_partial_tile`

### `norms.rs`

Low-risk helpers:

* `opj_dwt_getnorm`
* `opj_dwt_getnorm_real`
* `opj_dwt_encode_stepsize`
* `opj_dwt_max_resolution`

That is the cleanest split. `opj_dwt_decode()` already shows the whole-vs-partial branch clearly, so keep that architecture explicit.

---

# 2. The canonical internal API

The file currently has both:

* `dwt_safe` using slices
* `dwt_local` using raw pointers 

That already tells you the intended destination.

## For 5-3, make this the canonical type

```rust
pub struct Dwt53 {
    pub dn: i32,
    pub sn: i32,
    pub cas: i32,
}
```

And methods:

```rust
impl Dwt53 {
    pub fn inverse_1d(&self, data: &mut [i32]) { ... }
    pub fn inverse_1d_partial(
        &self,
        data: &mut [i32],
        win_l_x0: i32,
        win_l_x1: i32,
        win_h_x0: i32,
        win_h_x1: i32,
    ) { ... }
}
```

That should replace `dwt_local::decode_1` and `decode_partial_1` over time.

## For 9-7, make this the canonical type

```rust
pub struct Dwt97 {
    pub dn: i32,
    pub sn: i32,
    pub cas: i32,
}
```

And methods like:

```rust
impl Dwt97 {
    pub fn forward_1d(&self, data: &mut [f32]) { ... }
    pub fn inverse_1d(&self, data: &mut [f32], windows: Option<...>) { ... }
}
```

Do not force generic `T`. Keep integer and float separate.

---

# 3. What to refactor first

## First wave: easy and safe

Start with the helpers that are not performance-sensitive and not tightly coupled to tile memory.

### Rewrite first

* `opj_dwt_getnorm`
* `opj_dwt_getnorm_real`
* `opj_dwt_encode_stepsize`
* `opj_dwt_max_resolution`

These become almost trivial Rust helpers.

Example direction:

```rust
pub fn dwt53_norm(mut level: u32, orient: u32) -> f64 { ... }
pub fn dwt97_norm(mut level: u32, orient: u32) -> f64 { ... }

pub fn encode_stepsize(stepsize: i32, numbps: i32) -> opj_stepsize_t { ... }

pub fn max_resolution_span(resolutions: &[opj_tcd_resolution_t]) -> u32 { ... }
```

This gives the agent quick wins and reduces clutter.

---

## Second wave: buffer-layout helpers

Then rewrite the pure interleave/deinterleave helpers.

### Rewrite next

* `opj_dwt_deinterleave_h`
* `opj_dwt_interleave_h`
* `opj_dwt_interleave_v`
* `opj_dwt_fetch_cols_vertical_pass`
* `opj_dwt_deinterleave_v_cols` 

These should become safe slice/stride helpers.

Example target:

```rust
fn deinterleave_h_i32(src: &[i32], dst: &mut [i32], dn: usize, sn: usize, cas: usize) { ... }

fn interleave_h_i32(src: &[i32], dst: &mut [i32], sn: usize, dn: usize, cas: usize) { ... }

fn fetch_vertical_cols_i32(
    src: &[i32],
    dst: &mut [i32],
    height: usize,
    stride: usize,
    cols: usize,
) { ... }
```

These functions are the best place to kill a lot of pointer math early.

---

# 4. Function-by-function map: 5-3 integer side

## `dwt_safe`

Keep the spirit, but rename it to the real kernel type.

### Replace

* `dwt_safe` → `Dwt53`

### Keep and port

* `sn_idx`
* `dn_idx`
* `s_idx`
* `d_idx`
* `s__idx`
* `d__idx`
* `ss__idx`
* `dd__idx`
* `decode_1_safe`

These are already nearly the right shape. 

## `dwt_local`

This is transitional. Do not keep it as the long-term API.

### Rewrite plan

* first, keep it internally if needed for parity
* then replace call sites with `Dwt53` + slices
* finally delete `dwt_local`

Its methods are mostly just raw-pointer variants of the safe indexing API:

* `m`
* `m_mut`
* `s`
* `d`
* `s_mut`
* `d_mut`
* `decode_1`
* `decode_partial_1`
* `decode_partial_1_parallel` 

### Agent instruction

Do not spend time beautifying `dwt_local`. It is scaffolding to be deleted.

## `opj_idwt53_h`

This should become a thin wrapper around:

* interleave
* `Dwt53::inverse_1d`
* copy-back if still necessary

Eventually:

```rust
fn idwt53_h_row(dwt: &Dwt53, row: &mut [i32], scratch: &mut [i32]) { ... }
```

## `opj_idwt53_h_inplace`

This is likely the more realistic final variant for the whole-tile path.

Target:

```rust
fn idwt53_h_row_inplace(dwt: &Dwt53, row: &mut [i32], scratch: &mut [i32]) { ... }
```

Use slices, not raw pointers.

## `opj_idwt53_v`

Same pattern:

* column extraction/interleave
* `inverse_1d`
* write back to strided destination

Target:

```rust
fn idwt53_v_cols(
    dwt: &Dwt53,
    data: &mut [i32],
    stride: usize,
    cols: usize,
    scratch: &mut [i32],
) { ... }
```

## `opj_idwt53_v_inplace`

Likely keep as the main optimized version, but rewrite around slices and workspace buffers.

## `opj_idwt53_v_parallel_safe`

This is currently dead-ish experimental parallel code under feature gating. Your plan already flags rayon in DWT as dead/optional.

### Advice

Do not refactor this early.

* feature-gate it hard
* maybe remove temporarily
* revive only after scalar path is clean and benchmarked

---

# 5. Function-by-function map: 9-7 float side

## `opj_v8_t`

This union appears to add almost nothing since it just wraps `[f32; 8]`. Your plan already notes that. 

### Replace with

```rust
type V8 = [f32; 8];
```

or a small wrapper struct if needed.

## `v8dwt_local`

This should become the 9-7 kernel state struct, but with safe storage.

### Target

```rust
pub struct Dwt97Window<'a> {
    pub wavelet: &'a mut [f32], // or &mut [V8]
    pub dn: i32,
    pub sn: i32,
    pub cas: i32,
    pub win_l_x0: u32,
    pub win_l_x1: u32,
    pub win_h_x0: u32,
    pub win_h_x1: u32,
}
```

## Constants

Keep:

* `opj_dwt_alpha`
* `opj_dwt_beta`
* `opj_dwt_gamma`
* `opj_dwt_delta`
* `opj_K`
* `opj_invK` 

Just rename to Rust style if desired:

* `DWT_ALPHA`
* etc.

## `opj_dwt_encode_step1_combined`

Good candidate for a direct safe port over `&mut [f32]`.

## `opj_dwt_encode_step2`

Also a good direct safe port.

These two are the core 9-7 lifting helpers.

## `opj_dwt_encode_1_real`

This should become the canonical 9-7 1D forward kernel.

Target:

```rust
fn dwt97_forward_1d(data: &mut [f32], dn: i32, sn: i32, cas: i32) { ... }
```

## `opj_v8dwt_encode_step1`

## `opj_v8dwt_encode_step2`

Keep close to original at first. They are performance-sensitive vector-lane style helpers.

## `opj_v8dwt_decode`

This is the main 9-7 inverse 1D path and deserves careful treatment. It includes the historical `two_invK` quirk. 

### Advice

Do not “clean up” that quirk away. Preserve it exactly until you have conformance proof.

---

# 6. Whole-tile orchestration map

## `opj_dwt_encode_procedure`

This is the biggest orchestration function on the encode side.

It currently does:

* walk resolutions high → low
* allocate aligned scratch
* vertical pass in chunks
* horizontal pass row-by-row
* call chosen row/column kernels through function pointers

### Rewrite strategy

Split it into:

* `alloc_encode_workspace(...)`
* `encode_resolution_vertical_pass(...)`
* `encode_resolution_horizontal_pass(...)`
* `encode_levels(...)`

Target shape:

```rust
fn dwt_encode_2d_i32(tilec: &mut TileCompViewI32, ws: &mut DwtWorkspaceI32) -> Result<(), DwtError> { ... }

fn dwt_encode_2d_f32(tilec: &mut TileCompViewF32, ws: &mut DwtWorkspaceF32) -> Result<(), DwtError> { ... }
```

### Important

Drop the function-pointer style eventually.
Use explicit dispatch:

* 5-3 path calls int kernels
* 9-7 path calls float kernels

The function-pointer API is a C holdover.

## `opj_dwt_encode`

Thin wrapper around integer 2D encode.

## `opj_dwt_encode_real`

Thin wrapper around float 2D encode. 

Both should become tiny.

## `opj_dwt_decode`

Keep as the branch:

* whole tile
* partial tile 

This is already the right top-level shape.

## `opj_dwt_decode_tile`

This is the most important whole-tile refactor target. 

It should become:

* compute max workspace span
* allocate/reuse row/column workspace
* loop over resolutions
* run horizontal inverse
* run vertical inverse

Target shape:

```rust
fn dwt53_decode_tile(tilec: &mut TileCompViewI32, numres: u32, ws: &mut DwtWorkspaceI32) -> Result<(), DwtError> { ... }
```

Do this before touching partial decode deeply.

---

# 7. Partial decode map

## `opj_dwt_init_sparse_array`

This is the setup bridge from TCD tile/resolution/band data into sparse-array-backed transform input. 

### Advice

Keep it isolated in `partial.rs`.
Do not let sparse-array concerns leak into `int53.rs`.

Target:

```rust
fn init_sparse_array(tilec: &opj_tcd_tilecomp_t, numres: u32) -> Result<SparseArray, DwtError> { ... }
```

## `opj_dwt_decode_partial_tile`

This is the special-case partial inverse pipeline. 

It should be refactored only after:

* `Dwt53::inverse_1d`
* `Dwt53::inverse_1d_partial`
* safe interleave helpers
* whole-tile decode

Target phases inside it:

* build sparse array
* intersect tile window
* if `numres == 1`, direct sparse read
* else per-resolution window propagation + partial inverse lifting
* sparse read/write bridge

This file should stay separate because it is a different kind of orchestration than whole-tile decode.

---

# 8. Suggested rewrite order

Here is the exact order I would give an agent.

## Wave 1: low-risk helpers

1. `opj_dwt_getnorm`
2. `opj_dwt_getnorm_real`
3. `opj_dwt_encode_stepsize`
4. `opj_dwt_max_resolution`

## Wave 2: safe layout helpers

5. `opj_dwt_deinterleave_h`
6. `opj_dwt_interleave_h`
7. `opj_dwt_interleave_v`
8. `opj_dwt_fetch_cols_vertical_pass`
9. `opj_dwt_deinterleave_v_cols`

## Wave 3: canonical 5-3 kernels

10. turn `dwt_safe` into `Dwt53`
11. `decode_1_safe` → `Dwt53::inverse_1d`
12. `decode_partial_1` → `Dwt53::inverse_1d_partial`
13. keep `dwt_local::decode_1` only as temporary fallback until callers move

## Wave 4: 5-3 whole-tile orchestration

14. `opj_idwt53_h`
15. `opj_idwt53_h_inplace`
16. `opj_idwt53_v`
17. `opj_idwt53_v_inplace`
18. `opj_dwt_decode_tile`

## Wave 5: 9-7 forward/inverse core

19. `opj_dwt_encode_step1_combined`
20. `opj_dwt_encode_step2`
21. `opj_dwt_encode_1_real`
22. `opj_v8dwt_encode_step1`
23. `opj_v8dwt_encode_step2`
24. `opj_v8dwt_decode`

## Wave 6: 2D encode orchestration

25. `opj_dwt_encode_procedure`
26. `opj_dwt_encode`
27. `opj_dwt_encode_real`

## Wave 7: sparse-array / partial decode

28. `opj_dwt_init_sparse_array`
29. `opj_dwt_decode_partial_tile`

## Wave 8: optional performance pass

30. remove dead rayon path or gate it harder
31. benchmark scalar safe kernels
32. decide on SIMD / arch-specific tuning for 9-7
33. then maybe revisit integer 5-3 vectorization

That is the order with the least pain.

---

# 9. Special warnings for the agent

## Warning 1: do not generic-abstract too early

Avoid `fn dwt<T>(...)` over both `i32` and `f32`.
The kernels are different enough that this will make the code worse.

## Warning 2: preserve 9-7 numerical quirks

The `two_invK` compensation in inverse 9-7 is historically fragile. Keep it as-is until conformance says otherwise. 

## Warning 3: keep scratch buffers explicit

`opj_dwt_encode_procedure` allocates aligned scratch for a reason. Preserve workspace thinking, just make it Rust-owned.

## Warning 4: whole-tile decode is the reference path

Get `opj_dwt_decode_tile()` clean first, then partial.

---

# 10. The final shape I would want

At the end, I would want DWT to look roughly like:

* `int53.rs`: pure-ish safe integer kernels
* `real97.rs`: pure-ish safe float kernels
* `layout.rs`: interleave/deinterleave helpers
* `tile.rs`: tiny 2D orchestration wrappers
* `partial.rs`: sparse-array partial transform pipeline
* `norms.rs`: tiny math metadata helpers

And the public-ish entrypoints should be small:

```rust
pub(crate) fn opj_dwt_encode(tilec: &mut opj_tcd_tilecomp_t) -> OPJ_BOOL { ... }
pub(crate) fn opj_dwt_encode_real(tilec: &mut opj_tcd_tilecomp_t) -> OPJ_BOOL { ... }
pub(crate) fn opj_dwt_decode(p_tcd: &opj_tcd, tilec: &mut opj_tcd_tilecomp_t, numres: u32) -> OPJ_BOOL { ... }
```

with almost all real work delegated below.

---

# The shortest version

If I had to hand the agent a single sentence:

**Refactor DWT by making slice-based 1D kernels canonical, isolating layout helpers, keeping 5-3/9-7 separate, and treating whole-tile and partial decode as two different orchestration layers.**

That is the right rewrite map for `dwt.rs`.

