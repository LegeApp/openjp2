<img src="https://r2cdn.perplexity.ai/pplx-full-logo-primary-dark%402x.png" style="height:64px;margin-right:32px"/>

# Give some advice on how to refactor these files to 100% rust memory ownership rather than C style pointer alloc/malloc etc. Some of the spots are tricky. This is of course a refactor of a C2Rust Openjpeg port, factoring it further to idiomatic rust.

You should refactor this around **typed borrowed views and owned scratch buffers**, not around “safer raw pointers.” The good news is you already have the seed of that design in `dwtsafe`; the next step is to make that the primary API and push raw-pointer code to tiny boundary shims only.[^1][^2]

## Core direction

Right now the code still carries the C2Rust shape: `*mut T`, `offset()`, `memcpy()`, `extern C fn` signatures, and structs like `dwtlocal` / `v8dwtlocal` that store naked buffer pointers.  For idiomatic Rust ownership, treat these as **implementation fossils**: keep raw pointers only at FFI entry/exit or where a borrowed slice must be reconstructed once, then express the whole transform pipeline in terms of `&mut [i32]`, `&mut [f32]`, small view structs, and owned `Vec`/aligned buffers.[^3][^4][^2][^1]

A good target architecture is:

- Tile storage remains borrowed: `&mut [i32]` or `&mut [f32]`.

```
- Scratch/workspace is owned: `AlignedVec<T>` or `Vec<T>`.
```

- Wavelet state structs borrow scratch: `DwtBuf<'a, T> { buf: &'a mut [T], sn, dn, cas, ... }`.
- Partial decode helpers borrow sparse arrays and destination windows instead of receiving raw destination pointers.[^4][^2][^3]


## Best first refactors

The easiest high-value move is to replace pointer-carrying locals like `dwtlocal { mem: *mut OPJINT32, ... }` and `v8dwtlocal { wavelet: *mut opjv8t, ... }` with lifetime-bearing borrowed structs.  Those structs are the center of many tricky operations, so once they own no allocation and merely borrow a slice, a large amount of `unsafe` collapses naturally.[^2][^4][^1]

For example, instead of this shape:

```rust
pub struct dwtlocal {
    pub mem: *mut OPJINT32,
    pub dn: OPJINT32,
    pub sn: OPJINT32,
    pub cas: OPJINT32,
}
```

move toward:

```rust
pub struct DwtBuf<'a> {
    buf: &'a mut [i32],
    dn: usize,
    sn: usize,
    cas: usize,
}
```

Then convert methods like `m()`, `mmut()`, `s()`, `d()`, `smut()`, `dmut()` into indexing helpers over `self.buf[...]` rather than pointer arithmetic. That matches what `dwtsafe` is already modeling conceptually.[^1][^2]

## Replace “pointer math API” with “view API”

A lot of your complexity comes from encoding layout in arithmetic like `offset(2*i + cas)` and `offset(4 * wintry0)` rather than in types.  Rust refactors become much easier if you introduce a few tiny view types:[^3][^4][^1]

- `Interleaved1D<'a, T>` for low/high interleaved wavelet buffers.
- `StridedMut<'a, T>` for a column view into tile memory.
- `BandWindow` / `ResolutionWindow` value types for the partial-decode coordinate ranges.
- `Scratch<T>` for owned aligned temporary buffers.[^4][^2][^3]

Then functions like `opjdwtinterleaveh`, `opjdwtinterleavev`, `opjdwtdeinterleaveh`, and `opjdwtdeinterleavevcols` can become methods on those views instead of taking `*mut T` plus width/stride/cas.[^3][^4][^1]

## The trickiest spots

The tricky spots are exactly the ones where the C port assumes aliasing freedom but expresses it with overlapping raw pointers. I’d prioritize these three areas:


| Area | Why it’s tricky | Rust refactor strategy |
| :-- | :-- | :-- |
| `decode1` / `decodepartial1` family | Heavy pointer indexing into one interleaved work buffer. [^1][^2] | Make them methods on `DwtBuf<'_>` over `&mut [i32]`; split logic into index calculators plus pure update loops. [^1][^2] |
| Vertical/horizontal interleave helpers | Raw pointer + stride arithmetic across tile memory. [^1][^4] | Introduce row/column borrowed views; copy through iterators or chunked loops over slices. [^1][^4] |
| Partial decode with `SparseArray` | Writes into scratch windows at computed offsets, currently via raw destination pointers. [^3][^4] | Build typed window structs and methods like `read_low_band_into(&mut [T])` / `write_window_from(&[T])`. [^3][^4] |

That division matters because each category wants a different Rust abstraction, instead of one giant “safe replacement for pointers.”[^4][^1][^3]

## Refactor `decode1` into pure safe kernels

Your `dwtsafe::decode1_safe()` is already the proof that the core 5-3 inverse transform does not need raw pointers.  I would invert the dependency: make the safe implementation canonical, then optionally add an unsafe micro-optimized version behind a feature flag only if profiling proves it matters.[^1]

Concretely:

1. Keep only one public semantic implementation: safe slice-based.
2. Move index math into small inline helpers returning `usize`.
3. Express each lifting pass as a separate pure function over `&mut [i32]`.
4. Test safe and legacy versions bit-for-bit until the legacy one can be deleted.[^2][^1]

This is the single biggest leverage point because once `decode1` and `decodepartial1` are safe, much of the surrounding unsafe becomes just data marshaling.[^3][^1]

## Stop storing raw pointers in state structs

This is the main “C style ownership” smell. `dwtlocal` and `v8dwtlocal` are not owners, but their fields look like owners because they store `*mut` state detached from any lifetime.  In Rust, if a struct does not own memory, it should almost always hold a borrow or an index, not a raw pointer.[^2]

For 9-7, even if `opjv8t` stays as a SIMD-ish packed representation, prefer:

```rust
pub struct V8DwtBuf<'a> {
    wavelet: &'a mut [OpjV8],
    dn: usize,
    sn: usize,
    cas: usize,
    winlx0: usize,
    winlx1: usize,
    winhx0: usize,
    winhx1: usize,
}
```

That alone forces correct lifetime flow from the owned scratch allocation in callers like `opjdwtdecodetile97()` and `opjdwtdecodepartial97()`, where you already create `AlignedVec` scratch storage.[^4]

## Make allocation ownership explicit

You are already partly there with `AlignedVec::<T>::new(...)` in multiple decode/encode paths.  Lean into that and standardize one pattern:[^5][^3][^4]

```
- Callers allocate scratch once with `AlignedVec<T>` or `Vec<T>`.
```

- Immediately turn that into a borrowed slice.
- Pass that slice down through the whole call graph.
- Never pass naked pointers to heap storage unless crossing an FFI boundary.[^5][^3][^4]

In other words, prefer:

```rust
let mut scratch = AlignedVec::<i32>::new(helems, 32).ok_or(Error::Alloc)?;
let buf = scratch.as_mut_slice();
let mut h = DwtBuf::new(buf, sn, dn, cas)?;
```

instead of allocating, extracting `as_mut_ptr()`, and then spreading that pointer through several functions.[^5][^3][^4]

## Turn `memcpy` sites into slice copies

Many `memcpy` calls are just “copy contiguous row/window data” or “copy back from scratch.”  Those should become one of:[^5][^1][^4]

- `copy_from_slice()`
- `clone_from_slice()`
- explicit loops for strided copies
- `chunks_exact_mut()` / `step_by()` for columnar copies.[^1][^4]

For example, `opjidwt53h()` and `opjidwt53hinplace()` currently interleave, decode, then copy from `dwt.mem` back into `tiledp` using `memcpy` or manual raw-pointer loops.  Once `dwt` borrows `&mut [i32]`, that becomes a straightforward `tiledp[..len].copy_from_slice(&dwt.buf[..len])` for row cases, and a strided helper for columns.[^1]

## Separate ownership from layout

A common C2Rust trap is letting one struct represent all of:

1. who owns memory,
2. how data is laid out,
3. the current algorithm parameters.[^2][^4]

Split these roles:

```
- `Scratch<T>` or `AlignedVec<T>` owns memory.
```

- `DwtBuf<'a, T>` describes interleaved wavelet layout over borrowed scratch.
- `TilePlaneMut<'a, T>` describes tile memory with width/height/stride.
- `Window` structs hold coordinate math only.[^3][^4][^2]

That decomposition makes borrow checking much easier because ownership becomes boring and local.[^2][^3]

## Use indices, not pointers, for partial decode windows

`partial.rs` and the partial 9-7 path are especially pointer-heavy because they translate between band coordinates, sparse arrays, and destination windows.  This is a great place to stop passing destination pointers plus offsets and instead pass:[^4][^3]

- the destination slice,
- the logical width/stride,
- a typed window/range object.[^3][^4]

For instance, instead of an API like:

```rust
fn opjdwtinterleavepartialh(dest: *mut i32, cas: i32, sa: SparseArray, ...)
```

move toward:

```rust
fn interleave_partial_h(
    dest: &mut [i32],
    layout: InterleaveLayout,
    sa: &SparseArray,
    line: u32,
    win: BandWindows,
)
```

That keeps all bounds reasoning in Rust slice length checks instead of in `offset()` arithmetic.[^3]

## Introduce safe strided accessors

The vertical code paths are hard because Rust slices are contiguous while your columns are strided through a 2D tile.  Don’t fight that with raw pointers everywhere; add a small abstraction:[^4][^1]

```rust
struct StridedMut<'a, T> {
    data: &'a mut [T],
    start: usize,
    stride: usize,
    len: usize,
}
```

Then implement `read_to_contiguous(&self, dst: &mut [T])` and `write_from_contiguous(&mut self, src: &[T])`. That lets the DWT kernels stay purely contiguous, and only the boundary adapters deal with stride math.[^1][^4]

This is especially useful for functions like `opjdwtinterleavev`, `opjidwt53v`, `opjidwt53vinplace`, and the 9-7 vertical interleave/deinterleave helpers.[^4][^1]

## Collapse duplicate safe/unsafe forms carefully

You currently have both “safe parallelizable” and “optimized raw pointer” paths in 5-3 code.  I would not keep two full algorithm copies long term. Instead:[^2][^1]

- Keep one semantic implementation.
- Add micro-optimized helpers only for localized hot loops.
- Benchmark before preserving unsafe specialization.[^1]

Often you can recover most performance with:

- `#[inline(always)]` on index helpers,
- slice indexing hoisted out of inner loops,
- chunked loops (`chunks_exact_mut`, manual unrolling),
- `get_unchecked` inside a tiny proven-hot helper, rather than raw pointers everywhere.[^1]

That yields “Rust ownership first, tiny unsafe islands second,” which is the right idiomatic balance.[^1]

## Make FFI boundaries thin

You still have many `extern C fn`-shaped helpers and `Option<unsafe extern C fn(...)>` callback types in `types.rs`.  Those are fine at the compatibility layer, but don’t let them dictate your internal API.[^2]

A good pattern is:

- Public/OpenJPEG-compatible wrapper keeps C signature.
- Wrapper reconstructs slices/views once from raw inputs.
- Internal implementation is plain Rust functions over typed borrows.
- Wrapper converts the result back to the expected FFI form.[^5][^4][^2]

That way the raw-pointer surface area becomes auditable and tiny.[^2]

## Suggested migration order

Here is the order I’d use:

1. Refactor `dwtlocal` into `DwtBuf<'a>` over `&mut [i32]`.[^2]
2. Promote `dwtsafe::decode1_safe()` ideas into the main 5-3 kernel and retire raw-pointer internals there.[^1]
3. Replace row `memcpy`/copy-back sites with slice copies.[^4][^1]
4. Add `StridedMut` and convert vertical 5-3 paths.[^1]
5. Refactor partial 5-3 helpers in `partial.rs` to window structs plus borrowed dest slices.[^3]
6. Mirror the same approach for `v8dwtlocal` / 9-7 in `real97.rs`.[^4][^2]
7. Finally shrink FFI wrappers and callback pointer types to outer boundary code only.[^2]

That order minimizes risk because the 5-3 safe model is already present and gives you a template for the harder 9-7 work.[^4][^1]

## Concrete code-shape advice

A few style rules will help keep the refactor on track:

- Prefer `usize` for lengths and indices internally; convert from `OPJINT32`/`OPJUINT32` at the boundary once.[^3][^4][^2]
- Avoid structs with nullable fields; use `Option<&mut [T]>` or separate enum states instead of `null_mut()`.[^5][^4]
- Replace `assert!(!ptr.is_null())`-style reasoning with constructor validation in `new(...) -> Result<Self, Error>`.[^5][^4]
- Replace “manual drop of buffer owner after passing out pointer” patterns with lexical ownership, so the owner simply lives for the needed scope.[^5][^3][^4]


## One important caution

Do **not** try to make everything “in place” at the type level on the first pass. Some of these transforms are much easier to express safely as “borrow tile, copy strided subset into owned scratch, transform, copy back.” Your current code already does that in many places with `AlignedVec`; the idiomatic Rust win is not eliminating scratch, but making scratch ownership explicit and safe.[^5][^3][^4]

If you want, I can next give you a **concrete refactor sketch for `dwtlocal`/`decode1`**, or a **line-by-line strategy for the nastiest file (`real97.rs`)**.
<span style="display:none">[^6][^7][^8]</span>

<div align="center">⁂</div>

[^1]: int53.rs

[^2]: types.rs

[^3]: partial.rs

[^4]: real97.rs

[^5]: tile.rs

[^6]: mod.rs

[^7]: layout.rs

[^8]: norms.rs



## One important caution

Do **not** try to make everything “in place” at the type level on the first pass. Some of these transforms are much easier to express safely as “borrow tile, copy strided subset into owned scratch, transform, copy back.” Your current code already does that in many places with `AlignedVec`; the idiomatic Rust win is not eliminating scratch, but making scratch ownership explicit and safe. 

<img src="https://r2cdn.perplexity.ai/pplx-full-logo-primary-dark%402x.png" style="height:64px;margin-right:32px"/>

# Yes give me a line by line strategy for real97.rs

Yes — `real97.rs` wants a **structured dismantling**, not a blanket rewrite. The file naturally breaks into 6 zones: imports/FFI, scalar forward 1-D, row/column encode adapters, vectorized interleave/decode primitives, full-tile inverse decode, and partial inverse decode.[^1]

The best strategy is to refactor **top-down by responsibility, but bottom-up by safety**: first isolate raw memory access behind views, then rewrite the kernels, then simplify the tile-level drivers.[^1]

## First pass map

Here is the order I would use for `real97.rs`, because later sections depend on earlier abstractions.[^1]


| Zone | Functions | What to do first |
| :-- | :-- | :-- |
| FFI/imports | `extern "C" { floor, memcpy }` and module imports | Delete unused C dependencies where possible, replace `memcpy` with slice copy helpers. [^1] |
| Scalar forward kernel | `opj_dwt_encode_step1_combined`, `opj_dwt_encode_step2`, `opj_dwt_encode_1_real` | Rewrite fully safe first; these are the cleanest entry point. [^1] |
| Encode adapters | `opj_dwt_encode_and_deinterleave_h_one_row_real`, `opj_dwt_encode_and_deinterleave_v_real` | Replace raw source/tmp pointers with row/column borrowed views. [^1] |
| V8 helpers | `opj_v8dwt_encode_step1/2`, `opj_v8dwt_interleave_*`, `opj_v8dwt_decode_step1/2`, `opj_v8dwt_decode` | Introduce typed packed buffer wrappers before touching logic. [^1] |
| Whole-tile inverse | `opj_dwt_decode_tile_97` | Rewrite around owned scratch plus tile slice views. [^1] |
| Partial inverse | `opj_dwt_decode_partial_97` | Do last; it is the most stateful and coordinate-heavy section. [^1] |

## Imports and file header

Start by reducing the file’s unsafe surface at the top. `real97.rs` currently imports `malloc`, `partial`, `int53`, and `layout`, and declares `floor` and `memcpy` through `extern "C"`.  In the Rust-first version, `memcpy` should disappear almost entirely in favor of slice copies, and `floor` should be replaced by Rust’s intrinsic `f64::floor()` unless a precise ABI dependency forces otherwise.[^1]

Line-by-line strategy here:

- Keep `use crate::foundation::math::*;`, `openjpeg::*`, `sparse_array::*`, `super::types::*` for now.[^1]
- Delete `extern "C" memcpy` once row/column copy helpers are in place.[^1]
- Audit `floor`: if only used for quantization helpers, replace with `x.floor()`.[^1]
- If `malloc::*` is only needed for `AlignedVec`, re-export or rename that dependency more explicitly so the file stops looking C-centric.[^1]


## Replace raw kernel signatures first

The scalar forward functions are the easiest to convert because they are logically contiguous 1-D transforms over a temporary buffer. `opj_dwt_encode_step1_combined`, `opj_dwt_encode_step2`, and `opj_dwt_encode_1_real` currently operate on `*mut OPJ_FLOAT32` with arithmetic like `fw.offset(8)` and `fw.offset(-1)`.  These should become a small safe kernel module that works over `&mut [f32]` and index math.[^1]

Refactor them to signatures like:

```rust
fn encode_step1_combined(buf: &mut [f32], iters_c1: usize, iters_c2: usize, c1: f32, c2: f32)
fn encode_step2(low_base: usize, high_base: usize, buf: &mut [f32], end: usize, m: usize, c: f32)
fn encode_1_real(buf: &mut [f32], dn: usize, sn: usize, cas: usize)
```

The key is: do **not** try to pass two mutable subslices for low/high if they alias the same interleaved buffer. Keep one `&mut [f32]` plus base indices. That avoids borrow conflicts while staying safe.[^1]

## `opj_dwt_encode_step1_combined`

This function is just alternating scaling of interleaved low/high coefficients with a manual 4-iteration unroll and an alignment assert on `fw`.  In Rust ownership terms, this is not tricky at all; it is just overcomplicated by C pointer style.[^1]

Line-by-line rewrite strategy:

- Replace `fw: *mut OPJ_FLOAT32` with `buf: &mut [f32]`.[^1]
- Drop the pointer-alignment assert entirely unless you will actually use SIMD intrinsics; plain Rust slice code does not need it.[^1]
- Replace pointer increments by index stepping:
    - logical pair `i` maps to `2 * i` and `2 * i + 1`,
    - multiply even lane by `c1`, odd lane by `c2`.[^1]
- Preserve the “one side may have one extra coefficient” behavior using the existing `iters_c1`/`iters_c2` logic.[^1]

A clean safe version is:

```rust
for i in 0..iters_common {
    buf[2 * i] *= c1;
    buf[2 * i + 1] *= c2;
}
if iters_common < iters_c1 {
    buf[2 * iters_common] *= c1;
} else if iters_common < iters_c2 {
    buf[2 * iters_common + 1] *= c2;
}
```

That is semantically the same as the current function, minus pointer noise.[^1]

## `opj_dwt_encode_step2`

This one is trickier because it updates one lane from neighboring samples in the other lane using expressions like `fw[-1] += (fl[^0] + fw[^0]) * c` and then slides the pointer.  The safe rewrite is still straightforward once you stop thinking in pointers and instead think in “interleaved pairs.”[^1]

Do this line by line:

- Interpret `fl` and `fw` not as separate arrays, but as two cursor positions into the same interleaved `buf`.[^1]
- Convert the initial edge update into one explicit boundary case.
- Convert the loop body into pair-indexed updates on the interleaved structure.
- Convert the final `m < end` tail case into another explicit boundary case.[^1]

I would write a helper comment documenting the mapping once, for example:

- `target lane starts at base_t`
- `neighbor lane starts at base_n`
- sample `i` of a lane lives at `base + 2*i`[^1]

Then the core update becomes mathematically obvious and you no longer need negative offsets.[^1]

## `opj_dwt_encode_1_real`

This function orchestrates the four lifting steps and final scaling for the scalar 9-7 forward transform. It chooses `(a,b)` from `cas`, then calls `opj_dwt_encode_step2` four times, then `step1_combined`.  This should become the canonical safe 1-D forward implementation before you touch any row/column wrappers.[^1]

Line-by-line plan:

- Change input from `*mut c_void` to `&mut [f32]`.[^1]
- Convert `dn`, `sn`, `cas` to `usize` internally after boundary checks.[^1]
- Keep the exact order of lifting constants `alpha`, `beta`, `gamma`, `delta`, then scaling.[^1]
- Replace the raw `a/b` pointer offset logic with base indices `a` and `b`.[^1]
- Add debug assertions that `buf.len() >= dn + sn`.[^1]

Once this is done, every higher-level encode wrapper can simply build a temporary contiguous buffer and call this safe function.[^1]

## `opj_dwt_encode_and_deinterleave_h_one_row_real`

This is your first adapter function: it takes a tile row pointer and temp pointer, copies row to temp, runs 1-D forward transform, then deinterleaves back into row.  This should become almost entirely safe and can serve as the pattern for all other adapters.[^1]

Line-by-line plan:

- Keep a tiny `unsafe extern "C"` wrapper if callers require that ABI.[^1]
- Inside, reconstruct:
    - `row: &mut [f32]` of length `width`
    - `tmp: &mut [f32]` of length `width`[^1]
- Replace `memcpy(tmp, row, width * size_of)` with `tmp[..width].copy_from_slice(&row[..width])`.[^1]
- Call safe `encode_1_real(&mut tmp[..width], dn, sn, cas)`.[^1]
- Replace `opj_dwt_deinterleave_h(tmp as *mut OPJ_INT32, row as *mut OPJ_INT32, ...)` with a new typed helper `deinterleave_h_f32(tmp, row, dn, sn, cas)`.[^1]

The main insight: the current cast through `*mut OPJ_INT32` is a C-legacy artifact and should be removed entirely in the Rust version.[^1]

## `opj_v8dwt_encode_step1` and `opj_v8dwt_encode_step2`

These are the packed-NBELTS_V8 versions of the scalar lifting steps. Right now they are written as float-pointer arithmetic over a conceptual 2-by-8 interleaving.  Before rewriting them, introduce a proper packed representation API so the code stops indexing with expressions like `i * 2 * NB_ELTS_V8 + c`.[^1]

I recommend adding a wrapper like:

```rust
struct PackedWaveletMut<'a> {
    buf: &'a mut [opj_v8_t],
}
```

with accessors such as:

- `lane_pair(sample_idx) -> &mut opj_v8_t`
- or flattened `as_f32_mut()` only inside very small helpers.[^1]

Then:

- `opj_v8dwt_encode_step1` becomes “scale packed samples in one band.”
- `opj_v8dwt_encode_step2` becomes “update packed target sample from previous/next packed neighbors.”[^1]

Do not rewrite these directly as giant safe index expressions without a wrapper; that would just preserve the unreadability in Rust syntax.[^1]

## `opj_dwt_encode_and_deinterleave_v_real`

This is the vertical encode adapter and one of the more subtle pieces, because it fetches up to `cols <= NB_ELTS_V8`, performs packed lifting, then deinterleaves columns back into the tile.  The safe Rust version should split this into three phases explicitly.[^1]

Line-by-line strategy:

1. Reconstruct a borrowed strided source view over the tile data.[^1]
2. Read those columns into an owned contiguous packed scratch buffer.[^1]
3. Run safe packed lifting on scratch.
4. Scatter the result back to the destination tile columns.[^1]

Introduce a column adapter:

```rust
struct ColumnBlockMut<'a> {
    tile: &'a mut [f32],
    stride: usize,
    cols: usize,
    rows: usize,
}
```

Then functions like `fetch_cols_vertical_pass` and `deinterleave_v_cols` can become methods instead of unsafe raw-pointer helpers.[^1]

## `opj_v8dwt_interleave_h`

This function is a big red flag because it mixes algorithm and layout concerns: it reads from tile memory, chooses a fast or slow code path based on alignment and `remaining_height`, and writes into packed wavelet scratch.  In Rust, split this into **one safe semantic function** and optionally a later micro-optimized specialized path if profiling justifies it.[^1]

Line-by-line refactor:

- Replace inputs `(&opj_v8dwt_t, *mut OPJ_FLOAT32, width, remaining_height)` with a borrowed DWT view plus a row-block view.[^1]
- Drop the alignment-gated fast path initially.[^1]
- Implement a single nested loop:
    - over low/high band section `k`,
    - over x range,
    - over up to `remaining_height` rows.[^1]
- Write into packed scratch by ordinary indexing.[^1]

The current fast/slow split is an optimization concern, not an ownership concern; safe refactor first, optimization second.[^1]

## `opj_v8dwt_interleave_partial_h`

This is one of the cleanest partial helpers because it conceptually just reads a sparse-array window into packed scratch.  The current trouble comes from computing the destination as raw pointer offsets into `wavelet`.[^1]

Line-by-line strategy:

- Keep `SparseArray` borrowed by reference.[^1]
- Replace destination raw offset construction with a helper on your packed wavelet view:
    - `low_band_window_mut(x0, x1, row_offset, remaining_height)`
    - `high_band_window_mut(...)`[^1]
- Then call `sparse_array_read` into those safe destinations if possible, or introduce a wrapper that returns a `&mut [i32]`/temporary row buffer and copies into place.[^1]

This is a good example of where introducing a temporary contiguous scratch row may be much cleaner than trying to expose every sparse-array write target as a direct slice.[^1]

## `opj_v8dwt_interleave_v`

This is the vertical analog and currently uses `memcpy` from tile columns into packed wavelet rows.  This should be rewritten around a `StridedBlock` or `ColumnBlock` abstraction, because the real logic is “copy `nb_elts_read` contiguous values from each column start.”[^1]

Line-by-line:

- Replace raw `a.add(i * width)` logic with `tile[col_start + row * stride]` indexing.[^1]
- Replace both `memcpy` calls with a loop or `copy_from_slice` on a temporary contiguous column slice.[^1]
- Keep low/high band handling as separate loops or a small helper called twice.[^1]

Again, make it obviously correct first. Later you can specialize small fixed-size copies for `NB_ELTS_V8 == 8`.[^1]

## `opj_v8dwt_interleave_partial_v`

Same story as partial horizontal, but now sparse-array reads are column-oriented.  The ownership refactor should not expose raw wavelet pointers at all; instead, the packed wavelet view should hand out safe writable destinations.[^1]

I would specifically factor out:

- “read LL-partial columns into packed low band”
- “read LH-partial columns into packed high band”[^1]

This reduces the ugly duplicated offset expression based on `wavelet.offset(cas).offset(2 * x0)`.[^1]

## `opj_v8dwt_decode_step1` and `opj_v8dwt_decode_step2`

These are the inverse packed lifting kernels. They are currently very pointer-heavy but algorithmically simple: scale one packed lane, then apply neighbor-based updates.  Once you have a packed-wavelet wrapper, rewrite them next because `opj_v8dwt_decode()` depends entirely on them.[^1]

Line-by-line:

- Replace `*mut opj_v8_t` parameters with `&mut [opj_v8_t]` plus start/end indices.[^1]
- Convert the flattening to f32 lanes into either:
    - methods on `opj_v8_t`,
    - or `unsafe` internal helper only inside the packed wrapper implementation.[^1]
- Preserve the current iteration windows `start..end` and tail behavior exactly.[^1]

This is a perfect place to confine any remaining unsafe to a tiny “lane access” helper if `union opj_v8_t` forces it.[^2][^1]

## `opj_v8dwt_decode`

This is the semantic inverse 1-D packed 9-7 transform, and it has one special wart: the `BUG_WEIRD_TWO_INVK` behavior using `two_invK = 1.6257324f32` instead of `invK`, with comments explaining conformance constraints.  Preserve that behavior exactly during the ownership refactor; do not “clean it up” at the same time.[^1]

Line-by-line plan:

- Keep all comments about the conformance hack.[^1]
- Convert `&opj_v8dwt_t` into `&mut V8DwtBuf<'_>` or equivalent borrowed state object.[^1]
- Replace field access through `(*dwt)` with ordinary struct fields.[^1]
- Leave the transform order identical:

1. scale low band by `K`,
2. scale high band by `two_invK`,
3. delta,
4. gamma,
5. beta,
6. alpha.[^1]

This function becomes much smaller automatically once the kernels are safe and the state type is borrowed instead of pointer-based.[^1]

## `opj_dwt_decode_tile_97`

This is the first big driver and should be tackled only after the packed kernels and interleave helpers are in place. Right now it:

- allocates aligned scratch,
- stores raw pointer into both `h.wavelet` and `v.wavelet`,
- walks resolution levels,
- does horizontal packed inverse over row groups,
- writes back to tile,
- then vertical packed inverse over column groups,
- writes back again.[^1]

Line-by-line rewrite plan:

1. Replace raw `tilec: *mut opj_tcd_tilecomp_t` with a thin unsafe wrapper plus an internal safe function that takes a typed tile-comp borrow.[^1]
2. Replace `h` and `v` raw structs with borrowed `V8DwtBufMut` values pointing into one owned scratch buffer.[^1]
3. Reconstruct tile data as `&mut [f32]` once.[^1]
4. Replace manual row writeback loops over `(*h.wavelet.offset(k)).f[n]` with helper `scatter_rows_from_packed(...)`.[^1]
5. Replace vertical `memcpy` writeback with helper `scatter_cols_from_packed(...)`.[^1]

The core idea is that this driver should read like orchestration, not memory arithmetic. Right now it is doing too much low-level work inline.[^1]

## Horizontal phase inside `opj_dwt_decode_tile_97`

This deserves its own subsection because it is one of the nastier loops. The current code processes `NB_ELTS_V8` rows at a time, interleaves them into packed scratch, decodes, then writes back 8 floats per packed element via manual assignments to `f[^0]..f[^7]`.[^1]

Rewrite strategy:

- Introduce `scatter_row_block_from_packed(dst_tile, dst_row0, width, packed, row_count)`.[^1]
- That helper performs the current `f[^0]..f[^7]` extraction centrally.[^1]
- In `opj_dwt_decode_tile_97`, the loop becomes:
    - gather block,
    - decode block,
    - scatter block.[^1]

This single extraction helper removes a lot of inline union-field noise from the driver.[^1]

## Vertical phase inside `opj_dwt_decode_tile_97`

The vertical phase currently processes column groups, interleaves columns into packed scratch, decodes, and copies packed rows back using `memcpy`.  Give it the same treatment:[^1]

- helper `gather_col_block_into_packed`
- helper `scatter_col_block_from_packed`[^1]

These helpers should accept:

- tile slice,
- tile stride,
- start column,
- number of cols,
- height,
- packed buffer.[^1]

That lets the main driver show algorithm structure rather than pointer plumbing.[^1]

## `opj_dwt_decode_partial_97`

This is the hardest function in the file and should be done last because it combines:

- sparse-array ownership,
- area-of-interest windows,
- band-coordinate transforms,
- packed horizontal decode,
- packed vertical decode,
- sparse-array writeback,
- final extraction to `tilec.data_win`.[^1]

Do **not** attempt a monolithic rewrite. Instead refactor it into named stages.[^1]

Suggested stage functions:

- `compute_partial_windows(...) -> PartialWindows`
- `decode_horizontal_partial_band(...)`
- `decode_vertical_partial_band(...)`
- `read_final_window_from_sparse_array(...)`[^1]

That decomposition matches the existing logic but turns hundreds of lines of local temporaries into structured data flow.[^1]

## Window-computation block in `opj_dwt_decode_partial_97`

The section computing `win_ll_x0`, `win_hl_x0`, `win_tr_x0`, `tr_ll_x0`, and similar variables is not really a memory-ownership problem; it is a missing type problem.  Turn those locals into structs like:[^1]

```rust
struct BandWindow1D { low0: u32, low1: u32, high0: u32, high1: u32 }
struct PartialWindows {
    x: BandWindow1D,
    y: BandWindow1D,
    tr_x0: u32, tr_x1: u32,
    tr_y0: u32, tr_y1: u32,
}
```

Then the dense block of coordinate math becomes a pure function returning a `PartialWindows`.  That makes the later sparse-array read/write calls much safer because they stop taking a dozen loose integers.[^1]

## Sparse-array reads and writes

Both whole and partial 9-7 paths rely heavily on `sparse_array_read` and `sparse_array_write`, especially the partial decode path.  The current code frequently passes destinations computed via raw wavelet offsets cast to `*mut OPJ_INT32`.  That is the most dangerous ownership boundary in this file.[^1]

Refactor strategy:

- Wrap sparse-array operations in typed adapters that accept:
    - source/destination windows,
    - explicit stride,
    - safe mutable slices or temporary buffers.[^1]
- If direct safe slices are awkward because of packed layout, read into a contiguous temporary and then copy into packed scratch.[^1]

This is one of the places where an extra copy is worth it during refactor. It buys clarity and safety.[^1]

## The `opj_v8dwt_t` state object

A major reason `real97.rs` feels C-like is that `opj_v8dwt_t` stores a raw `wavelet` pointer plus dimensions and windows, then many functions poke through it.  In Rust, replace it with a borrowed state object, roughly:[^2][^1]

```rust
struct V8DwtBufMut<'a> {
    wavelet: &'a mut [opj_v8_t],
    dn: usize,
    sn: usize,
    cas: usize,
    win_l_x0: usize,
    win_l_x1: usize,
    win_h_x0: usize,
    win_h_x1: usize,
}
```

This single change is the backbone of the whole file rewrite, because it removes `null_mut`, lifetime ambiguity, and detached scratch ownership.[^2][^1]

## Unsafe containment plan

You probably will still need a little `unsafe` in `real97.rs`, but it should end up in only three kinds of places:

- outer FFI wrappers reconstructing slices from raw inputs,[^1]
- access to `union opj_v8_t` lanes if Rust layout requires it,[^2][^1]
- perhaps a tiny optimized packed-copy helper if you want exact low-level behavior.[^1]

Everything else — all transform orchestration, window math, sparse-array coordination, row/column gather/scatter — should become ordinary safe Rust.[^1]

## Concrete rewrite order

If you want the least painful path, do the file in this exact order:

1. Create safe scalar helpers for `encode_step1_combined`, `encode_step2`, `encode_1_real`.[^1]
2. Rewrite `opj_dwt_encode_and_deinterleave_h_one_row_real` to use slices and safe deinterleave helper.[^1]
3. Introduce `V8DwtBufMut<'a>` and replace raw `opj_v8dwt_t` usage in helper signatures.[^2][^1]
4. Rewrite packed decode kernels `opj_v8dwt_decode_step1/2` and `opj_v8dwt_decode`.[^1]
5. Rewrite packed gather/scatter helpers: `interleave_h`, `interleave_v`, `interleave_partial_h`, `interleave_partial_v`.[^1]
6. Rewrite `opj_dwt_decode_tile_97` around owned scratch + tile slice.[^1]
7. Only then decompose and rewrite `opj_dwt_decode_partial_97`.[^1]

That sequence minimizes the number of moving parts you change at once.[^1]

## Practical coding pattern

For the actual migration, use a “shadow safe function” approach:

- Keep the old exported function name for compatibility.[^1]
- Add a new internal safe implementation next to it.[^1]
- Have the old function do only reconstruction and delegation.[^1]
- Once tests pass, inline the safe version and delete the legacy body.[^1]

Example shape:

```rust
pub(super) unsafe extern "C" fn opj_dwt_encode_and_deinterleave_h_one_row_real(...) {
    let row = std::slice::from_raw_parts_mut(row as *mut f32, width as usize);
    let tmp = std::slice::from_raw_parts_mut(tmp as *mut f32, width as usize);
    encode_and_deinterleave_h_one_row_real_safe(row, tmp, even != 0);
}
```

That pattern works extremely well for this file because most functions are “unsafe by signature, safe by semantics.”[^1]

## Where I would not over-optimize yet

I would intentionally postpone three things until after safety is done:

- alignment-specific fast paths in `opj_v8dwt_interleave_h`,[^1]
- manual loop unrolling in scalar and packed lifting steps,[^1]
- using `memcpy` for tiny hot-path copies.[^1]

Those are performance concerns, not ownership concerns, and preserving them early will make the Rust rewrite much harder to reason about.[^1]

## Strong suggestion

The single best next concrete move is to rewrite **just these four pieces first**:

- `opj_dwt_encode_step1_combined`,[^1]
- `opj_dwt_encode_step2`,[^1]
- `opj_dwt_encode_1_real`,[^1]
- `opj_dwt_encode_and_deinterleave_h_one_row_real`.[^1]

Once those are safe and readable, you’ll have the exact pattern you need for the rest of `real97.rs`.[^1]

If you want, I can next do one of two things:

1. write the **actual safe Rust replacement** for the scalar forward section of `real97.rs`, or
2. sketch the **new `V8DwtBufMut<'a>` + gather/scatter API** for the packed inverse side.

<div align="center">⁂</div>

[^1]: real97.rs

[^2]: types.rs

