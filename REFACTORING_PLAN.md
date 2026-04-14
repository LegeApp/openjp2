# openjp2 Crate — Idiomatic Rust Refactoring Plan

> **Date**: 2026-04-13  
> **Scope**: Full crate at `D:\Rust-projects\openjp2-test-rustier`  
> **Goal**: Incrementally transform the C-ported OpenJPEG code into safe, idiomatic, and efficient Rust — hot paths first — while preserving round-trip encode/decode correctness after every change.

---

## Table of Contents

1. [Crate Overview](#1-crate-overview)
2. [Current Architecture](#2-current-architecture)
3. [Cross-Cutting Technical Debt](#3-cross-cutting-technical-debt)
4. [Refactoring Strategy & Ground Rules](#4-refactoring-strategy--ground-rules)
5. [Phase 0 — Preparation & Tooling](#5-phase-0--preparation--tooling)
6. [Phase 1 — Memory Allocator Unification (malloc.rs)](#6-phase-1--memory-allocator-unification-mallocrs)
7. [Phase 2 — Image & Component Ownership (image.rs, c_api_types.rs)](#7-phase-2--image--component-ownership-imagers-c_api_typesrs)
8. [Phase 3 — Stream Abstraction (stream.rs, types.rs)](#8-phase-3--stream-abstraction-streamrs-typesrs)
9. [Phase 4 — Codec & C-API Surface (codec.rs, openjpeg.rs)](#9-phase-4--codec--c-api-surface-codecrs-openjpegrs)
10. [Phase 5 — J2K Core: Parameters & CP/TCP (j2k.rs top half, types.rs)](#10-phase-5--j2k-core-parameters--cptcp-j2krs-top-half-typesrs)
11. [Phase 6 — J2K Core: Teardown & Drop (j2k.rs Drop/destroy)](#11-phase-6--j2k-core-teardown--drop-j2krs-dropdestroy)
12. [Phase 7 — JP2 Container Layer (jp2.rs)](#12-phase-7--jp2-container-layer-jp2rs)
13. [Phase 8 — Tier 2 Packet Assembly (t2.rs, bio.rs, pi.rs)](#13-phase-8--tier-2-packet-assembly-t2rs-biors-pirs)
14. [Phase 9 — Tile Coder/Decoder (tcd.rs)](#14-phase-9--tile-coderdecoder-tcdrs)
15. [Phase 10 — Tier 1 Entropy Coding (t1.rs, mqc.rs)](#15-phase-10--tier-1-entropy-coding-t1rs-mqcrs)
16. [Phase 11 — DWT Hot Path (dwt.rs)](#16-phase-11--dwt-hot-path-dwtrs)
17. [Phase 12 — MCT Hot Path (mct.rs)](#17-phase-12--mct-hot-path-mctrs)
18. [Phase 13 — HTJ2K Decoder (ht_dec.rs)](#18-phase-13--htj2k-decoder-ht_decrs)
19. [Phase 14 — Supporting Modules](#19-phase-14--supporting-modules)
20. [Phase 15 — Threading & Parallelism](#20-phase-15--threading--parallelism)
21. [Phase 16 — In-Memory Stream Path](#21-phase-16--in-memory-stream-path)
22. [Phase 17 — Public API Redesign](#22-phase-17--public-api-redesign)
23. [Appendix A — File Inventory](#23-appendix-a--file-inventory)
24. [Appendix B — Unsafe Hotspot Map](#24-appendix-b--unsafe-hotspot-map)
25. [Appendix C — Allocator Call Map](#25-appendix-c--allocator-call-map)
26. [Appendix D — Dependency Audit](#26-appendix-d--dependency-audit)

---

## 1. Crate Overview

The `openjp2` crate is a Rust port of the C library **OpenJPEG** (v2.x). It was originally produced by `c2rust` (or a similar transpiler) and then partially hand-edited. The crate provides JPEG 2000 Part 1 and HTJ2K (Part 15) encoding and decoding.

**Key stats:**

| Metric | Value |
|--------|------:|
| Total `.rs` files under `src/` | 35 |
| Total lines of Rust (approx.) | ~42,000 |
| `unsafe` blocks | ~450 |
| `opj_malloc` / `opj_free` call sites | ~50 / ~105 |
| `opj_calloc` / `opj_realloc` call sites | ~40 / ~30 |
| Raw `*mut` type annotations | ~1,600+ |
| Largest file | `j2k.rs` (13,696 lines) |

The crate supports `no_std` with a feature gate, uses `libc` for file I/O and aligned allocation, and includes `rayon` as a dependency (though it is only used in dead code in `dwt.rs`).

---

## 2. Current Architecture

### Module Map

```
lib.rs                    Crate root, feature gates, re-exports
├── c_api_types.rs        C-compatible struct definitions (opj_cparameters_t, opj_image_comp, etc.)
├── consts.rs             Constants, enums (markers, box types, event types)
├── types.rs              Internal struct graph (opj_j2k, opj_jp2, opj_cp, opj_tcp, Stream, etc.)
├── event.rs              Event/logging system, event_msg! macro
├── fprintf.rs            sprintf!→fwrite macro (file-io only)
├── image.rs              opj_image struct, Drop, component allocation
├── openjpeg.rs           C-API bridge functions (#[no_mangle] pub unsafe fn)
├── codec.rs              Codec struct (safe(r) Rust wrapper around CodecFormat enum)
├── stream.rs             Stream inner, CustomStream, BufReader/BufWriter wrappers
├── encode.rs             High-level encode_rgb8_to_jp2_vec (tempfile-backed)
├── malloc.rs             opj_malloc/opj_free/aligned wrappers over C malloc/free
├── j2k.rs                J2K codestream: encode/decode, marker read/write, Drop (13,696 lines)
├── jp2.rs                JP2 container: box I/O, color postprocessing
├── tcd.rs                Tile coder/decoder orchestration
├── t1.rs                 Tier 1 entropy coding (MQ + bypass)
├── t2.rs                 Tier 2 packet assembly
├── dwt.rs                Discrete Wavelet Transform (5/3 and 9/7)
├── mct.rs                Multi-Component Transform (RGB↔YCbCr)
├── ht_dec.rs             HTJ2K (Part 15) decoder
├── pi.rs                 Packet iterator (progression orders)
├── bio.rs                Bit I/O primitives
├── mqc.rs                MQ arithmetic coder
├── tgt.rs                Tag tree coding
├── sparse_array.rs       Sparse tile buffer for HT decode
├── invert.rs             Matrix inversion (MCT)
├── math.rs               Integer/float math helpers
├── function_list.rs      ProcedureList<F> (function-pointer dispatch)
├── t1_luts.rs            T1 context lookup tables
├── t1_ht_luts.rs         HTJ2K lookup tables
└── profiler.rs           Optional profiling hooks
```

### Data Flow (Encoding)

```
User code
  → encode_rgb8_to_jp2_vec()  [encode.rs]
    → Codec::new_encoder()     [codec.rs → j2k.rs: opj_j2k_create_compress]
    → Codec::setup_encoder()   [codec.rs → j2k.rs: opj_j2k_setup_encoder]
    → Codec::start_compress()  [codec.rs → j2k.rs → jp2.rs]
       └─ opj_j2k_start_compress()
          ├─ Clones image header into m_private_image
          ├─ Transfers pixel data pointers (nulls originals!)
          ├─ Validation procedures
          └─ Header writing → Stream
    → Codec::encode()          [codec.rs → j2k.rs]
       └─ For each tile:
          ├─ opj_j2k_pre_write_tile()
          ├─ opj_tcd_encode_tile()      [tcd.rs]
          │   ├─ opj_mct_encode()       [mct.rs]  ← HOT
          │   ├─ opj_dwt_encode()       [dwt.rs]  ← HOT
          │   ├─ opj_t1_encode_cblks()  [t1.rs]   ← HOT
          │   └─ opj_t2_encode_packets()[t2.rs]
          └─ opj_j2k_post_write_tile() → Stream
    → Codec::end_compress()    [codec.rs → j2k.rs: EOC marker, TLM patch]
    → Drop Codec (→ Drop opj_j2k → opj_j2k_cp_destroy, image_destroy, etc.)
```

### Data Flow (Decoding)

```
User code
  → Codec::new_decoder()
    → Codec::read_header()     [j2k.rs → jp2.rs]
    → Codec::decode()
       └─ For each tile:
          ├─ opj_t2_decode_packets()    [t2.rs]
          ├─ opj_t1_decode_cblks()      [t1.rs]   ← HOT
          │   └─ opj_t1_ht_decode_cblk()[ht_dec.rs] (if HTJ2K)
          ├─ opj_dwt_decode()           [dwt.rs]  ← HOT
          └─ opj_mct_decode()           [mct.rs]  ← HOT
    → Drop
```

---

## 3. Cross-Cutting Technical Debt

These issues pervade the entire codebase and should be addressed as each module is touched, not as separate passes:

### 3.1 — Blanket `#![allow(...)]` Suppressions

```rust
#![allow(dead_code)]
#![allow(mutable_transmutes)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(non_upper_case_globals)]
#![allow(unused_assignments)]
#![allow(unused_mut)]
```

These are c2rust artifacts. As each module is refactored, remove the relevant allowances and fix the warnings. They mask real issues (especially `unused_assignments` and `mutable_transmutes`).

### 3.2 — `core::ffi::c_int` / `c_char` / `c_uint` Everywhere

Nearly every field is typed as `core::ffi::c_int` rather than Rust-native `i32`, `u32`, `bool`, etc. This is fine for `#[repr(C)]` FFI boundary types but unnecessary for internal logic. As structs are refactored, use native types internally and convert only at the C-API boundary.

### 3.3 — `*mut T` Where `Option<Box<T>>` / `Vec<T>` / `&mut [T]` Suffice

The crate has ~1,600 `*mut` annotations. The vast majority represent **owned heap allocations** or **borrowed slices**. The refactoring strategy is:
- **Owned single object** (`opj_malloc` + `opj_free`): → `Box<T>` or `Option<Box<T>>`
- **Owned array** (`opj_calloc(n, size)` + `opj_free`): → `Vec<T>`
- **Borrowed view** (pointer arithmetic + length): → `&[T]` / `&mut [T]`
- **Nullable owned**: → `Option<...>`

### 3.4 — `mem::zeroed()` / `memset` for Initialization

C-style zero-initialization is used for large structs (`opj_cp`, `opj_j2k`, etc.). Replace with explicit `Default` implementations that initialize fields with meaningful values.

### 3.5 — `OPJ_BOOL` (`i32`) Instead of `bool`

Throughout the codebase, `OPJ_BOOL` (alias for `i32`) is used for boolean logic. Internal code should use Rust `bool`; convert at the C-API boundary. This also enables `if`/`while` without `!= 0` comparisons.

### 3.6 — C-Style Error Handling (Return 0 / 1)

Functions return `OPJ_BOOL` (`0` = failure, `1` = success). Idiomatic Rust should use `Result<(), EncodeError>` internally. The C-API layer in `openjpeg.rs` converts to `OPJ_BOOL`.

### 3.7 — Excessive `mut` on Parameters

Many function parameters are `mut` when they don't need to be (c2rust artifact). Remove as each function is touched.

---

## 4. Refactoring Strategy & Ground Rules

### Incremental, Test-First

1. **Every commit must pass `cargo test -q`** (the round-trip + repeat-encode tests).
2. **One module at a time**, one concern at a time.
3. **Public API stability** is not required yet — the crate is `0.1.0`.
4. **C-API surface** (`openjpeg.rs`) remains as a thin `unsafe` wrapper; don't try to make it safe — make everything behind it safe.

### Priority Ordering

Refactor in this order (roughly):

1. **Foundation** — allocator, image, stream, codec (Phases 1–4)
2. **Teardown** — the j2k Drop/destroy complex (Phase 6) — proven source of bugs
3. **Container** — JP2 layer (Phase 7)
4. **Control plane** — t2, bio, pi, tgt (Phase 8)
5. **Data plane** — tcd, t1, mqc (Phases 9–10) — hot path, measure before changing
6. **Compute kernels** — DWT, MCT (Phases 11–12) — hottest code, SIMD opportunities
7. **HTJ2K** (Phase 13) — newer code, already somewhat cleaner
8. **Threading** (Phase 15) — parallelize after correctness is solid
9. **Public API** (Phase 17) — expose a truly ergonomic, safe Rust API

### Naming Convention During Transition

- Keep `opj_` prefixed names as `pub(crate)` aliases during transition
- Introduce new Rust-style names (`Encoder`, `TileCoder`, etc.) as the public face
- Remove aliases once all internal callers are updated

---

## 5. Phase 0 — Preparation & Tooling

### 5.1 — Remove Blanket Allows (Incrementally)

Don't remove all `#![allow(...)]` at once — that would produce thousands of warnings. Instead, add per-module `#[allow(...)]` to each `.rs` file that still needs them, then remove the crate-level blanket allows. This makes warning cleanup trackable per-module.

### 5.2 — Add `cargo clippy` to the Test Loop

Add a CI step or local alias:
```bash
cargo clippy --all-features -- -D warnings
```

Initially, `--allow` everything that produces overwhelming noise, then narrow.

### 5.3 — Benchmark Harness

Before touching hot paths (DWT, MCT, T1), establish benchmarks:
- Use `criterion` for micro-benchmarks of `opj_dwt_encode`, `opj_mct_encode`, `opj_t1_encode_cblks`.
- Use a macro-benchmark that encodes a 1024x1024 or 2048x2048 image and measures wall-clock time.
- All performance work must show benchmark deltas.

### 5.4 — Feature-Gate or Remove Dead Dependencies

| Dependency | Status | Action |
|-----------|--------|--------|
| `rayon` | Only used in dead code (`dwt.rs` parallel path) | Feature-gate under `parallel` or remove until Phase 15 |
| `wide` | Not referenced in any `src/*.rs` | Remove |
| `image` | Only used by binaries, not the library | Move to `[dev-dependencies]` or `[[bin]]` section |
| `clap` | Only used by binaries | Move to `[[bin]]` deps or keep as-is |
| `sprintf` | Used by `event_msg!` macro | Keep for now; replace with `format!` in Phase 14 |
| `once_cell` | May be unused after removing dead code | Audit |

### 5.5 — Establish a Conformance Test Suite

Beyond the current round-trip tests:
- Decode known reference JP2 files and compare output pixels against golden PNGs.
- Encode known images and verify the output can be decoded by an independent decoder (e.g., Python Pillow, ImageMagick).
- This ensures refactoring doesn't introduce subtle encoding bugs that a self-roundtrip wouldn't catch.

---

## 6. Phase 1 — Memory Allocator Unification (malloc.rs)

**File**: `src/malloc.rs` (208 lines)

### Current State

The file declares `extern "C"` bindings to `malloc`, `calloc`, `realloc`, `free`, and `memcpy`, then wraps them in `opj_malloc`, `opj_calloc`, `opj_realloc`, `opj_free`. Aligned allocation uses `libc::aligned_malloc` (Windows) or `libc::posix_memalign` (POSIX).

### Problems

1. **Dual allocator risk**: Anything allocated via `opj_malloc` (C `malloc`) must be freed via `opj_free` (C `free`). Rust's `Box::new` / `Vec` use `std::alloc::Global`. Mixing the two causes heap corruption — **exactly the bug we already fixed in `j2k.rs`**.
2. **`no_std` broken**: Aligned paths use `libc`, which is optional. With `--no-default-features` (which disables `file-io` and thus `libc`), aligned allocation won't compile.
3. **No size tracking**: The raw-pointer allocations have no way to track allocation size, which prevents safe `realloc` or `from_raw_parts` without trusting callers.

### Refactoring Steps

1. **Introduce `OwnedPtr<T>` (or `CHeapBox<T>`)**: A smart pointer that allocates via C `malloc` and frees via C `free`. Use this as an intermediate step before replacing with `Box<T>`.

2. **Introduce `CHeapVec<T>`**: A `Vec`-like wrapper over `opj_calloc` / `opj_realloc` / `opj_free` with length and capacity tracking. This is the stepping stone to real `Vec<T>`.

3. **Audit every `opj_malloc` call site** (50+ sites) and classify:
   - Can it be replaced with `Box::new(T::default())`? → Replace.
   - Is it an array allocation? → Replace with `Vec<T>`.
   - Is it passed to C code that expects `malloc`-allocated memory? → Keep `opj_malloc` but document.

4. **Replace aligned allocations** with `std::alloc::Layout` + `std::alloc::alloc` / `std::alloc::dealloc`, removing the `libc` dependency for alignment.

5. **Long-term**: Eliminate `malloc.rs` entirely. All allocations go through Rust's allocator. The only exception would be if the crate needs to link against C code that frees the memory.

### Risk

High — this touches every module. Each replacement must be paired with updating the corresponding `opj_free` call. The round-trip tests are the safety net.

---

## 7. Phase 2 — Image & Component Ownership (image.rs, c_api_types.rs)

**Files**: `src/image.rs` (816 lines), `src/c_api_types.rs` (658 lines)

### Current State

- `opj_image` holds `comps: *mut opj_image_comp_t` (array of components) and `icc_profile_buf: *mut OPJ_BYTE`.
- Each `opj_image_comp` holds `data: *mut OPJ_INT32` (pixel buffer), allocated via `opj_image_data_alloc` (aligned malloc).
- `Drop for opj_image` calls `clear_comps()` (frees each comp's `data`, then `opj_free(comps)`), then `clear_icc_profile()`.
- `opj_image_comp` is `#[derive(Copy)]` in `c_api_types.rs` — copying it copies the raw `data` pointer (shallow), creating aliasing.

### Problems

1. **`Copy` on `opj_image_comp`** is dangerous: any accidental copy creates two owners of the same pixel buffer.
2. **`comps` and pixel data** use `opj_calloc` / `opj_image_data_alloc` (C allocator), so they can't be replaced with `Vec` without updating all creation/destruction sites simultaneously.
3. **ICC profile** uses `opj_malloc` / `opj_free` — straightforward to replace with `Vec<u8>`.
4. The `start_compress` ownership transfer (nulling source component `data` pointers) is an invisible move semantic that Rust's type system could enforce.

### Refactoring Steps

1. **ICC profile → `Option<Vec<u8>>`**: Replace `icc_profile_buf: *mut OPJ_BYTE` + `icc_profile_len: u32` with `icc_profile: Option<Vec<u8>>`. The JP2 layer (`types.rs`) already uses `ICCProfile(Vec<u8>)` for JP2-level ICC; unify.

2. **Component array → `Vec<ImageComponent>`**:
   - Define `ImageComponent` (new name for the refactored `opj_image_comp`):
     ```rust
     pub struct ImageComponent {
         pub dx: u32,
         pub dy: u32,
         pub w: u32,
         pub h: u32,
         pub x0: u32,
         pub y0: u32,
         pub prec: u32,
         pub bpp: u32,
         pub sgnd: u32,
         pub resno_decoded: u32,
         pub factor: u32,
         pub data: Option<AlignedVec<i32>>, // or Vec<i32> if alignment doesn't matter
     }
     ```
   - Remove `Copy` from `opj_image_comp`. Implement `Clone` only where deep-copy is intended.

3. **`AlignedVec<T>`**: If DWT/MCT require 32-byte alignment (they use `opj_aligned_32_malloc`), implement a thin wrapper around `Vec<T>` with a custom allocator (Rust nightly) or a manual aligned buffer. If alignment doesn't affect performance measurably, just use `Vec<i32>`.

4. **`opj_image` refactored**:
   ```rust
   pub struct Image {
       pub x0: u32,
       pub y0: u32,
       pub x1: u32,
       pub y1: u32,
       pub color_space: ColorSpace,
       pub components: Vec<ImageComponent>,
       pub icc_profile: Option<Vec<u8>>,
   }
   ```

5. **Keep `opj_image` as a type alias** during transition; update internal callers incrementally.

### Risk

Medium-high — `opj_image` / `opj_image_comp` are used everywhere. The `start_compress` ownership transfer is particularly tricky; it must become a real `take()` / `mem::replace` on the `Option<Vec<i32>>`.

---

## 8. Phase 3 — Stream Abstraction (stream.rs, types.rs)

**Files**: `src/stream.rs` (591 lines), `src/types.rs` (934 lines, Stream portion)

### Current State

- `Stream` wraps `StreamInner` (enum of `BufReader`/`BufWriter` over boxed traits or `CustomStream`).
- `CustomStream` holds C-style function pointers (`opj_stream_read_fn`, etc.) and `*mut c_void` user data.
- C-bridge functions (`opj_stream_read_data`, etc.) take `*mut opj_stream_private_t`, cast to `&mut Stream`.

### Problems

1. **`CustomStream` user data lifetime** is unchecked — Rust has no way to verify the `free` callback is correct.
2. **`m_byte_offset`** is maintained separately from the inner stream's position — they can drift.
3. **`get_bytes_left()`** panics on underflow (offset > length).
4. The C-bridge functions use `unsafe { &mut *p_stream }` without any null check.

### Refactoring Steps

1. **Merge `m_byte_offset` into `StreamInner`**: Instead of maintaining a separate offset, derive it from `stream_position()` or track it inside the inner wrapper. This eliminates drift.

2. **Make `CustomStream` generic or use closures**:
   ```rust
   pub struct CustomStream<R: Read + Seek> { inner: R }
   // or
   pub struct CustomStream {
       inner: Box<dyn ReadWriteSeek>,
   }
   ```
   This removes the C function-pointer indirection for Rust callers.

3. **Keep C-callback `CustomStream`** as `LegacyCustomStream` for backward compatibility with `opj_stream_set_*_function` API.

4. **Add `Cursor<Vec<u8>>`-backed stream**: This is the in-memory stream path needed for `encode_to_vec` without tempfiles.

5. **Null-check wrapper**: All `opj_stream_*` C-bridge functions should check for null and return error, not UB.

### Risk

Low-medium. Stream is isolated; tests cover encode and decode via file streams.

---

## 9. Phase 4 — Codec & C-API Surface (codec.rs, openjpeg.rs)

**Files**: `src/codec.rs` (533 lines), `src/openjpeg.rs` (727 lines)

### Current State

- `Codec` wraps `CodecType::Encoder(CodecFormat)` / `Decoder(CodecFormat)`, where `CodecFormat` is `J2K(opj_j2k)` or `JP2(opj_jp2)`.
- `openjpeg.rs` provides `#[no_mangle] pub unsafe fn` C-API entries that cast raw pointers to `&mut Codec` / `&mut Stream`.

### Problems

1. **No `Drop` on `Codec`** — teardown is via `opj_destroy_codec` (`Box::from_raw`), which relies on `Drop for opj_j2k` / `opj_jp2`.
2. **`read_header` leaks image** if C layer returns non-null image + error code.
3. **Bitwise `|`** instead of `||` in null checks (eager evaluation, not short-circuit).
4. **`opj_create_compress` / `opj_create_decompress`** return `*mut c_void` — opaque handle pattern. This is fine for C callers but unnecessary for Rust callers.

### Refactoring Steps

1. **Ensure `Codec` drop is correct**: `Codec` owns `CodecFormat` which owns `opj_j2k` or `opj_jp2` — when `Codec` is dropped, those nested `Drop` impls run. Verify this chain. Add a test that creates and drops a Codec without encoding.

2. **Fix `read_header` leak**: On failure, if image is non-null, destroy it.

3. **Add a safe `Encoder` / `Decoder` API on top of `Codec`**:
   ```rust
   pub struct Encoder {
       codec: Codec,
   }
   impl Encoder {
       pub fn new(format: J2KFormat) -> Result<Self, Error> { ... }
       pub fn encode(&mut self, image: &Image, stream: &mut dyn Write) -> Result<(), Error> { ... }
   }
   ```
   This eliminates the need for `opj_cparameters_t` in the public API.

4. **Replace `|` with `||`** in `openjpeg.rs` null checks.

5. **Long-term**: `openjpeg.rs` becomes a `#[cfg(feature = "c-api")]` feature gate, only compiled when C ABI compatibility is needed.

### Risk

Low. These are mostly wrapper-level changes.

---

## 10. Phase 5 — J2K Core: Parameters & CP/TCP (j2k.rs top half, types.rs)

**Files**: `src/j2k.rs` (13,696 lines), `src/types.rs` (CP/TCP structs)

### Current State

The `j2k.rs` file is the largest in the crate. Its first ~9,000 lines contain:
- Marker reader/writer functions (SOC, SIZ, COD, COC, QCD, QCC, POC, TLM, PLM, PLT, CRG, COM, SOT, SOD, etc.)
- Each marker handler is a separate function (~100-500 lines each)
- The `opj_j2k_setup_encoder` function builds `opj_cp` / `opj_tcp` from `opj_cparameters_t`

Key types (in `types.rs`):
- `opj_cp` (coding parameters): `tcps: *mut opj_tcp_t`, `ppm_markers`, `ppm_buffer`, `comment: *mut c_char`, plus encoder/decoder union
- `opj_tcp` (tile coding parameters): `tccps: *mut opj_tccp_t`, `mct_*` matrices, `ppt_*` markers
- `opj_tccp` (tile-component coding parameters): quantization, code-block sizes, precinct sizes

### Problems

1. **`opj_cp.tcps` is `*mut opj_tcp_t`** — an owned array allocated with `opj_calloc`, freed tile-by-tile in `opj_j2k_cp_destroy`. Should be `Vec<opj_tcp>`.
2. **`opj_tcp.tccps` is `*mut opj_tccp_t`** — same pattern. Should be `Vec<opj_tccp>`.
3. **`opj_cp.comment` is `*mut c_char`** — owned string. Should be `Option<String>` or `Option<CString>`.
4. **PPM/PPT marker arrays** are raw pointer + count pairs. Should be `Vec<...>`.
5. **MCT matrices** (`m_mct_coding_matrix`, `m_mct_decoding_matrix`) are `*mut OPJ_FLOAT32` — should be `Option<Vec<f32>>`.
6. **The `opj_cp` encoder/decoder union** (`C2RustUnnamed_0`) should be an `enum`.
7. **The `opj_j2k` encoder/decoder union** (`C2RustUnnamed_2`) should be an `enum`.

### Refactoring Steps

1. **Start with `opj_cp.comment`** — we already fixed the allocator mismatch here. Convert to `Option<CString>` or `Option<String>`. Update `opj_j2k_cp_destroy` to just drop it (or remove the manual free since `Drop` handles it).

2. **`opj_cp.tcps` → `Vec<opj_tcp>`**: This is a large change because every access via `(*cp).tcps.offset(i)` must become `cp.tcps[i]`. There are ~100+ such sites in `j2k.rs` alone.

3. **`opj_tcp.tccps` → `Vec<opj_tccp>`**: Similar.

4. **PPM/PPT → `Vec<...>`**: Straightforward but tedious.

5. **MCT matrices → `Option<Vec<f32>>`**: Straightforward.

6. **Unions → enums**: `C2RustUnnamed_0` and `C2RustUnnamed_2` each have two variants. Replace with proper `enum` types. This is a **high-value change** because accessing the wrong union variant is instant UB, while `match` on an `enum` is safe.

7. **Split `j2k.rs`**: After the above, the file is still ~13,000 lines. Split into:
   - `j2k/mod.rs` — re-exports, `opj_j2k_exec`, setup functions
   - `j2k/markers.rs` — all marker read/write functions
   - `j2k/encoder.rs` — `start_compress`, `encode`, `end_compress`, `post_write_tile`
   - `j2k/decoder.rs` — `read_header`, `decode`, `read_tile_header`, `decode_tile`
   - `j2k/teardown.rs` — `Drop`, `cp_destroy`, `tcp_destroy`

### Risk

Very high — `j2k.rs` is the core of the crate. Every change must be tested. Consider using `sed`-like batch replacements for pointer-to-index transformations, verified by compilation + tests.

---

## 11. Phase 6 — J2K Core: Teardown & Drop (j2k.rs Drop/destroy)

**File**: `src/j2k.rs` lines ~9022–9420

### Current State

The `Drop for opj_j2k` implementation:
1. Checks decoder vs encoder, frees encoder/decoder-specific buffers
2. Calls `opj_j2k_cp_destroy(&mut self.m_cp)` — frees tiles (tcp array), PPM markers, comment, encoder matrice
3. Calls `j2k_destroy_cstr_index` — frees codestream index
4. Calls `opj_image_destroy` on `m_private_image` and `m_output_image`

### Problems

1. **Manual `opj_free` on every field** — fragile, easy to miss a field or double-free.
2. **`memset` to zero after destroy** — unnecessary if `Drop` is the only path.
3. **Image pointer aliasing**: `m_private_image` and `m_output_image` might alias (both non-null, pointing to different images, or one null). The code handles this by checking null before destroy.
4. **`opj_j2k_tcp_destroy` walks sub-allocations** (PPT markers, tccps, MCT records, MCT norms) — all of which should be owned types that drop automatically.

### Refactoring Steps

1. **This phase is unlocked by Phase 5**: Once `opj_cp.tcps` is `Vec<opj_tcp>` and each `opj_tcp` owns its sub-fields via `Vec`/`Option`, the `opj_j2k_cp_destroy` function becomes empty (just dropping the struct drops everything).

2. **Same for `opj_j2k_tcp_destroy`**: Once `opj_tcp` owns its fields, this function is deleted.

3. **Image ownership**: Replace `m_private_image: *mut opj_image_t` with `Option<Box<opj_image>>`. The `start_compress` transfer becomes `self.m_private_image = Some(image)`.

4. **Codestream index**: Replace `cstr_index: *mut opj_codestream_index_t` with `Option<Box<CodestreamIndex>>` (where `CodestreamIndex` owns its tile/marker/packet info arrays as `Vec`s).

5. **Delete `Drop for opj_j2k`**: Once all fields are owned types, the compiler-generated drop is correct.

6. **Delete `opj_j2k_cp_destroy`, `opj_j2k_tcp_destroy`, `opj_j2k_tcp_data_destroy`**: No longer needed.

### Risk

High, but this is where the biggest safety gains are. The teardown path was already the source of the heap corruption bug we fixed. Making it automatic eliminates entire classes of bugs.

---

## 12. Phase 7 — JP2 Container Layer (jp2.rs)

**File**: `src/jp2.rs` (2,203 lines)

### Current State

Relatively clean compared to `j2k.rs`. The `opj_jp2` struct (in `types.rs`) already uses `Vec<u32>` for `cl`, `Vec<opj_jp2_comps>` for `comps`, and `Option<ICCProfile>` for ICC data. It delegates all codestream work to `opj_j2k`.

### Problems

1. **`#[derive(Clone)]` on `opj_jp2`** — deep-clones the nested `opj_j2k`, which contains raw pointers. After Phase 5/6, this becomes safe.
2. **Box header parsing** uses `byteorder` — fine, but could use `u32::from_be_bytes` directly.
3. **Color postprocessing** (`opj_jp2_apply_color_postprocessing`) manipulates image components directly via unsafe pointer math.

### Refactoring Steps

1. **After Phase 5/6**, `Clone` on `opj_jp2` becomes safe — no action needed beyond verification.
2. **Replace `byteorder` reads** with `from_be_bytes` / `to_be_bytes` to remove a dependency.
3. **Color postprocessing**: Refactor to use `Image::components` (safe indexing) instead of pointer arithmetic.
4. **State machine**: The JP2 read/write procedure lists (via `ProcedureList`) could become a linear sequence of method calls — more readable, same performance.

### Risk

Low — JP2 layer is thin and well-isolated.

---

## 13. Phase 8 — Tier 2 Packet Assembly (t2.rs, bio.rs, pi.rs)

**Files**: `src/t2.rs` (1,732 lines), `src/bio.rs` (223 lines), `src/pi.rs` (2,836 lines)

### Current State

- **`t2.rs`**: Packet encode/decode, uses `opj_bio` for bit I/O and `opj_pi_iterator` for progression.
- **`bio.rs`**: Bit reader/writer with `start`/`end`/`bp` raw pointers into a byte buffer.
- **`pi.rs`**: Packet iterator state machine, heavy `opj_malloc`/`opj_free` for iterator arrays.

### Problems

1. **`opj_bio`** uses three raw pointers (`start`, `end`, `bp`) to traverse a buffer — classic C pattern. Should be a `BitReader<'a>` / `BitWriter<'a>` over `&[u8]` / `&mut [u8]`.
2. **`opj_pi_iterator`** allocates `include: *mut OPJ_INT16` and `comps: *mut opj_pi_comp` via `opj_malloc` — should be `Vec<i16>` and `Vec<PiComponent>`.
3. **`opj_t2`** holds `image: *mut opj_image_t` and `cp: *mut opj_cp_t` — borrowed references, not owned. Should be lifetimed references `&'a Image` and `&'a Cp`.

### Refactoring Steps

1. **`opj_bio` → `BitIO<'a>`**:
   ```rust
   pub struct BitWriter<'a> {
       buf: &'a mut [u8],
       pos: usize,        // byte position
       bit_buf: u32,      // accumulator
       bit_count: u32,    // bits in accumulator
   }
   ```
   This eliminates 3 raw pointers and all unsafe in `bio.rs`.

2. **`opj_pi_iterator` internals → Vec**: Replace `include` with `Vec<i16>` (or `BitVec` for memory savings), `comps` with `Vec<PiComponent>`.

3. **`opj_t2` borrows → lifetimes**: `opj_t2<'a> { image: &'a Image, cp: &'a Cp }`. This requires the T2 phase to borrow rather than own these structures.

4. **`opj_tgt` (tag tree)**: Uses `opj_calloc` for tree nodes — replace with `Vec<TagTreeNode>`.

### Risk

Medium. These modules are not performance-critical (control plane, not data plane), but they're complex.

---

## 14. Phase 9 — Tile Coder/Decoder (tcd.rs)

**File**: `src/tcd.rs` (3,098 lines)

### Current State

Orchestrates tile encoding/decoding. The `opj_tcd` struct (in `types.rs`) holds:
- `image: *mut opj_image_t` — borrowed
- `cp: *mut opj_cp_t` — borrowed
- `tcp: *mut opj_tcp_t` — borrowed
- `tcd_image: opj_tcd_image` — owned, contains tile hierarchy (components → resolutions → bands → precincts → code blocks)
- `used_component: *mut OPJ_BOOL` — owned array

The tile hierarchy is deeply nested with raw pointer walks and `offset()` arithmetic.

### Problems

1. **Borrowed pointers disguised as owned**: `image`, `cp`, `tcp` are borrowed during encode/decode but stored as `*mut`. Should be lifetimed references.
2. **Tile hierarchy uses raw pointers**: The resolution → band → precinct → code block chain is entirely `*mut` arrays allocated via `opj_calloc`.
3. **`used_component` is `*mut OPJ_BOOL`**: Should be `Vec<bool>`.
4. **Rate allocation** (`opj_tcd_makelayer`, `opj_tcd_rateallocate`) has deep nested loops that are hot on large images.

### Refactoring Steps

1. **Tile hierarchy → nested Vecs**:
   ```rust
   struct TcdImage {
       tiles: Vec<TcdTile>,
   }
   struct TcdTile {
       components: Vec<TcdTileComponent>,
       // ...
   }
   struct TcdTileComponent {
       resolutions: Vec<TcdResolution>,
       data: Vec<i32>,  // or AlignedVec<i32>
       // ...
   }
   // ... and so on for bands, precincts, code blocks
   ```

2. **Lifetime-based borrows**: `opj_tcd<'a>` with `image: &'a Image`, `cp: &'a Cp`.

3. **Rate allocation**: Profile first. If the nested loops are bottlenecked on pointer chasing, the Vec migration itself may improve cache behavior. If they're bottlenecked on computation, consider algorithmic improvements.

### Risk

High — the tile hierarchy is the deepest nested structure in the crate, and every level references the next via raw pointers. This is a large, careful migration.

---

## 15. Phase 10 — Tier 1 Entropy Coding (t1.rs, mqc.rs)

**Files**: `src/t1.rs` (2,914 lines), `src/mqc.rs` (1,254 lines)

### Current State

- **T1**: Thread-local `opj_t1` reuse, `FlagsPtr`/`DataPtr` raw-pointer wrappers with `Index`/`IndexMut`, code-block job structs allocated with `opj_calloc`.
- **MQC**: Arithmetic coder with `bp`/`start`/`end` pointers, context array of static references, encode/decode macros.
- **Threading**: `thread_local!` design prepared for thread pool, but processors are called inline (no actual parallelism).

### Problems

1. **`FlagsPtr` / `DataPtr`** are raw pointers with `isize` indexing — should be `&mut [opj_flag_t]` / `&mut [i32]` with checked or unchecked indexing.
2. **Per-code-block `opj_calloc`** for job structs is allocation churn. Use stack allocation or a small arena.
3. **MQC `bp`/`start`/`end`** are the same buffer-pointer pattern as `bio.rs`. Should be slice-based.
4. **T1 flag buffer** uses `Vec` already (`T1Flags`), but accesses it through `FlagsPtr` (raw pointer) — the safe Vec is immediately unsafed.

### Refactoring Steps

1. **Remove `FlagsPtr` / `DataPtr`**: Access `T1Flags.flags` and `T1Data.data` as `&mut [T]` slices directly. Use `get_unchecked` in hot loops if bounds checks show up in profiles (wrap in a single `unsafe` with a comment explaining the invariant).

2. **MQC → slice-based**: Similar to `BitIO` in Phase 8, but the MQ coder's state machine is more complex. Introduce `MqEncoder<'a>` / `MqDecoder<'a>` that borrow `&mut [u8]`.

3. **Job structs → stack or arena**: Replace `opj_calloc` per code-block with stack-allocated `MaybeUninit<Job>` or a bump allocator.

4. **Inline policy**: Audit `#[inline]` / `#[inline(always)]` on MQC encode/decode macros. The macros are already essentially inlined via `macro_rules!`, but the Rust compiler may not inline the containing functions.

### Performance Note

T1 is one of the hottest paths. **Benchmark before and after** every change. The current `thread_local!` + synchronous processing pattern means each code-block is processed sequentially — Phase 15 (Threading) will address parallel code-block processing.

### Risk

High for correctness (MQ coder is complex), medium for performance (careful benchmarking required).

---

## 16. Phase 11 — DWT Hot Path (dwt.rs)

**File**: `src/dwt.rs` (3,361 lines)

### Current State

The DWT module implements:
- **5/3 reversible** (integer, lossless) — `opj_dwt_encode`, `opj_dwt_decode`
- **9/7 irreversible** (float, lossy) — `opj_dwt_encode_real`, `opj_dwt_decode_real`

Key patterns:
- `opj_idwt53_v_inplace`: Column-wise inverse DWT, manually unrolled 4-wide
- `v8dwt_local` / `opj_v8_t`: 8-lane float grouping for 9/7 path
- `opj_idwt53_v_parallel_safe`: Rayon parallel path — **dead code**, never called
- Uses `opj_aligned_32_malloc` for working buffers

### Problems

1. **Dead parallel code** with live `rayon` import — compiles rayon for no benefit.
2. **Manual 4-wide unrolling** instead of SIMD intrinsics or `std::simd`.
3. **`opj_v8_t` union** for float SIMD — could use `std::arch::x86_64::__m256` or portable `std::simd::f32x8`.
4. **Working buffer allocation** uses `opj_aligned_32_malloc` per transform — could reuse across tiles.
5. **`from_raw_parts_mut` on tile data** without bounds validation.

### Refactoring Steps

1. **Remove dead parallel code** and rayon import (or feature-gate for Phase 15).

2. **Working buffer reuse**: Accept a `&mut Vec<i32>` (or `&mut Vec<f32>`) scratch buffer as a parameter, allocated once per encode/decode, reused across tiles/components.

3. **Replace `opj_v8_t` with `[f32; 8]`**: The union adds nothing since it only has one field. Direct array is simpler.

4. **SIMD for 9/7 float path** (optional, high effort):
   - Use `std::arch::x86_64::_mm256_*` intrinsics with a scalar fallback.
   - The lifting steps (`α*a + b`, `β*a + b`) are pure FMA operations — ideal for AVX/AVX2.
   - Gate behind `#[cfg(target_arch = "x86_64")]` with scalar fallback.

5. **SIMD for 5/3 integer path** (optional):
   - The 4-wide unrolled loop pattern maps to `i32x4` / `i32x8` SIMD.
   - Less impactful than 9/7 since integer lifting is cheaper.

6. **Tile data as slices**: Replace `*mut OPJ_INT32` + stride arithmetic with a 2D slice abstraction or at minimum `&mut [i32]` with explicit stride.

### Performance Target

DWT is typically 30-50% of JPEG 2000 encode/decode time on large images. A 2x speedup here via SIMD + parallelism would be significant.

### Risk

Medium-high for SIMD work (correctness of vectorized lifting steps must be verified against scalar). Low for cleanup work.

---

## 17. Phase 12 — MCT Hot Path (mct.rs)

**File**: `src/mct.rs` (343 lines)

### Current State

Small module with pure arithmetic transforms:
- **Reversible MCT** (RCT): integer RGB↔YUV, 3-pointer scan
- **Irreversible MCT** (ICT): float RGB↔YUV with FMA-like operations
- **Custom MCT**: matrix multiply via raw pointers
- Uses `while i < n` loops with raw pointer arithmetic

### Problems

1. **Three separate `*mut OPJ_INT32` pointers** for R/G/B components — should be `&mut [i32]` slices.
2. **Irreversible transform** does explicit multiply-add — FMA instruction candidate.
3. **No SIMD** despite being trivially vectorizable (independent pixel transforms).

### Refactoring Steps

1. **Slice-based API**:
   ```rust
   pub fn mct_encode(r: &mut [i32], g: &mut [i32], b: &mut [i32]) {
       for i in 0..r.len() {
           let (y, u, v) = rgb_to_yuv(r[i], g[i], b[i]);
           r[i] = y; g[i] = u; b[i] = v;
       }
   }
   ```

2. **SIMD**: Process 8 pixels at a time using `i32x8` for reversible, `f32x8` for irreversible. The MCT formulas are:
   - Reversible: `Y = (R + 2*G + B) >> 2`, `Cb = B - G`, `Cr = R - G`
   - Irreversible: `Y = 0.299*R + 0.587*G + 0.114*B`, etc.

3. **Auto-vectorization hints**: Even without explicit SIMD, ensure the loops are written so LLVM can auto-vectorize (no early breaks, contiguous memory, no aliasing).

### Performance Target

MCT is typically 5-15% of encode/decode time. SIMD can give 4-8x speedup on the transform itself.

### Risk

Low — small, self-contained module with clear semantics.

---

## 18. Phase 13 — HTJ2K Decoder (ht_dec.rs)

**File**: `src/ht_dec.rs` (2,868 lines)

### Current State

Implements the HTJ2K (High Throughput JPEG 2000) block decoder. Contains:
- `dec_mel`, `rev_struct`, `frwd_struct` — bitstream sub-readers
- `opj_t1_ht_decode_cblk` — main decode driver
- **`static mut only_cleanup_pass_is_decoded`** — global mutable state

### Problems

1. **`static mut`** is unsound under multithreading. Must be replaced with `AtomicBool`, `OnceLock`, or a function parameter.
2. **Sub-reader structs** hold raw `*const u8` data pointers — should be slice references with lifetimes.
3. **No HTJ2K encoder** in this crate (only decoder).

### Refactoring Steps

1. **Fix `static mut`**: Replace with `AtomicBool` (if it's truly global state) or a parameter on the decode function (preferred — allows different behavior per call).

2. **Sub-readers with lifetimes**:
   ```rust
   struct MelReader<'a> {
       data: &'a [u8],
       pos: usize,
       // ... bit state
   }
   ```

3. **Bounds-check bitstream reads**: The current code uses raw pointer arithmetic. Add slice bounds checks (or `get_unchecked` with documented invariants).

### Risk

Medium — HT decode is complex but self-contained. The `static mut` fix is critical for thread safety.

---

## 19. Phase 14 — Supporting Modules

### `event.rs` (156 lines) / `fprintf.rs` (18 lines)

- Replace `sprintf` crate usage with `format!()`. The `sprintf` crate exists because c2rust translated `sprintf` calls literally. Rust's `format!` is equivalent and removes a dependency.
- Replace `event_msg!` macro with a `log` crate integration (it already uses `log` as a fallback).
- Remove `fprintf.rs` entirely — it's only used for dump functions behind `file-io`.

### `consts.rs` (688 lines)

- Convert numeric constants to proper `enum` types where possible (e.g., marker values → `J2KMarker` enum, which already exists).
- Use `const` instead of `pub const` where the constant is only used internally.

### `math.rs` (127 lines)

- Already clean. Remove `opj_` prefixes. Use `i32::max()` / `u32::min()` from std where identical.

### `invert.rs` (271 lines)

- Already uses `SmallVec`. No raw pointers. Low priority.

### `function_list.rs` (26 lines)

- Tiny, already clean. Consider whether `ProcedureList` is needed or if a simple `Vec<fn(...)>` suffices.

### `sparse_array.rs` (308 lines)

- Uses `Vec<Option<Vec<i32>>>` internally — already somewhat idiomatic. The read/write functions still use raw pointers for the source/destination — convert to slices.

### `tgt.rs` (420 lines)

- Tag tree nodes allocated with `opj_calloc`. Replace with `Vec<TagTreeNode>`.

### `t1_luts.rs` (148 lines) / `t1_ht_luts.rs` (149 lines)

- Pure `const` tables. No changes needed.

---

## 20. Phase 15 — Threading & Parallelism

### Current State

- `opj_j2k_set_threads` is a **stub that returns 0** (always fails).
- The `t1.rs` module has `thread_local!` state and job struct patterns prepared for a thread pool, but jobs are dispatched **synchronously**.
- `dwt.rs` has a dead rayon-based parallel column DWT.
- `rayon = "1.11"` is a direct dependency but effectively unused.

### Plan

1. **Wire rayon into T1 code-block processing**:
   - `opj_t1_encode_cblks` / `opj_t1_decode_cblks` iterate over code-blocks sequentially.
   - Code-blocks within a single tile are independent → use `rayon::scope` or `par_iter`.
   - The `thread_local! { T1 }` pattern already enables per-thread reuse.

2. **Wire rayon into DWT column processing**:
   - The dead `opj_idwt53_v_parallel_safe` function is the prototype. Revive it or write a cleaner version.
   - Column groups are independent → `par_chunks_mut`.

3. **MCT parallelism** (optional):
   - Components are independent → process R/G/B in parallel, or chunk pixels.
   - May not be worth the overhead for small images.

4. **Implement `opj_j2k_set_threads`**: Configure rayon's thread pool size. Or just use rayon's default (num CPUs).

### Risk

Medium — parallelism introduces data races if ownership isn't clean. This is why Phases 1-12 come first.

---

## 21. Phase 16 — In-Memory Stream Path

### Current State

`encode_rgb8_to_jp2_vec` writes to a temp file, reads back, and deletes. This works but is slow (disk I/O) and fragile (disk full, permissions).

### Plan

1. **Add `Cursor<Vec<u8>>` stream variant**: After Phase 3 (Stream refactoring), add:
   ```rust
   impl Stream {
       pub fn new_vec() -> Self {
           Stream::new_writer(Box::new(Cursor::new(Vec::new())))
       }
       pub fn into_vec(self) -> Option<Vec<u8>> {
           // Extract the inner Vec from the Cursor
       }
   }
   ```

2. **Update `encode_rgb8_to_jp2_vec`** to use the in-memory stream instead of tempfile.

3. **Decode from `&[u8]`**: Similarly, add `Stream::from_bytes(data: &[u8])` for in-memory decode.

### Risk

Low after Phase 3 is complete. The main risk was in the stream's byte-offset tracking, which Phase 3 addresses.

---

## 22. Phase 17 — Public API Redesign

### Current Public API (Problematic)

```rust
// User must manage unsafe lifecycle:
let mut codec = Codec::new_encoder(...)?;
let mut params = opj_cparameters_t::default();
unsafe { opj_set_default_encoder_parameters(&mut params) };
// ... set params ...
codec.setup_encoder(&mut params, &mut image);
codec.start_compress(&mut image, &mut stream);
codec.encode(&mut stream);
codec.end_compress(&mut stream);
// Drop order matters!
```

### Target Public API

```rust
// Encoding
let bytes: Vec<u8> = openjp2::encode_jp2(
    &image,
    EncoderConfig::default()
        .lossless()
        .resolutions(5),
)?;

// Decoding
let image: Image = openjp2::decode_jp2(&bytes)?;

// Advanced: streaming
let mut encoder = openjp2::Encoder::new(EncoderConfig::default())?;
encoder.encode_to(&image, &mut writer)?;

let mut decoder = openjp2::Decoder::new(DecoderConfig::default())?;
let image = decoder.decode_from(&mut reader)?;
```

### Steps

1. Define `EncoderConfig` / `DecoderConfig` as builder-pattern structs with Rust types (no C types in the public API).
2. Define `Image` (from Phase 2) as the public image type.
3. Implement `encode_jp2()` / `decode_jp2()` as convenience functions.
4. Keep `Codec`, `Stream`, `opj_image`, `opj_cparameters_t` as `pub` but document them as "low-level / advanced" API.
5. Feature-gate the C-API (`openjpeg.rs`) under `#[cfg(feature = "c-api")]`.

---

## 23. Appendix A — File Inventory

| File | Lines | Role | Refactoring Phase |
|------|------:|------|-------------------|
| `lib.rs` | 148 | Crate root | 0 |
| `encode.rs` | 161 | High-level encode API | 16, 17 |
| `malloc.rs` | 208 | Allocator wrappers | 1 |
| `image.rs` | 816 | Image struct + Drop | 2 |
| `c_api_types.rs` | 658 | C-compatible types | 2, 5 |
| `stream.rs` | 591 | Stream I/O | 3 |
| `types.rs` | 934 | Internal type graph | 2, 3, 5, 6 |
| `codec.rs` | 533 | Codec wrapper | 4 |
| `openjpeg.rs` | 727 | C-API bridge | 4, 17 |
| `j2k.rs` | 13,696 | J2K codestream core | 5, 6 |
| `jp2.rs` | 2,203 | JP2 container | 7 |
| `t2.rs` | 1,732 | Tier 2 packets | 8 |
| `bio.rs` | 223 | Bit I/O | 8 |
| `pi.rs` | 2,836 | Packet iterator | 8 |
| `tgt.rs` | 420 | Tag tree | 8 |
| `tcd.rs` | 3,098 | Tile coder/decoder | 9 |
| `t1.rs` | 2,914 | Tier 1 entropy | 10 |
| `mqc.rs` | 1,254 | MQ arithmetic coder | 10 |
| `dwt.rs` | 3,361 | Discrete Wavelet Transform | 11 |
| `mct.rs` | 343 | Multi-Component Transform | 12 |
| `ht_dec.rs` | 2,868 | HTJ2K decoder | 13 |
| `event.rs` | 156 | Event/logging | 14 |
| `fprintf.rs` | 18 | Printf compat | 14 |
| `consts.rs` | 688 | Constants | 14 |
| `math.rs` | 127 | Math utils | 14 |
| `invert.rs` | 271 | Matrix inversion | 14 |
| `function_list.rs` | 26 | Procedure list | 14 |
| `sparse_array.rs` | 308 | Sparse tile buffer | 14 |
| `t1_luts.rs` | 148 | T1 lookup tables | — (no changes) |
| `t1_ht_luts.rs` | 149 | HT lookup tables | — (no changes) |
| `profiler.rs` | 48 | Profiling hooks | — |
| `tester_main.rs` | 396 | Binary: JP2 encoder | — |
| `main.rs` | 173 | Binary: PNG→JP2 | — |
| `bin/quality_tester.rs` | 216 | Binary: quality test | — |

---

## 24. Appendix B — Unsafe Hotspot Map

Files ranked by number of `unsafe` blocks (prime refactoring targets):

| Rank | File | `unsafe` blocks |
|-----:|------|----------------:|
| 1 | `j2k.rs` | 145 |
| 2 | `dwt.rs` | 39 |
| 3 | `tcd.rs` | 35 |
| 4 | `t1.rs` | 32 |
| 5 | `openjpeg.rs` | 28 |
| 6 | `pi.rs` | 20 |
| 7 | `ht_dec.rs` | 20 |
| 8 | `image.rs` | 17 |
| 9 | `stream.rs` | 15 |
| 10 | `sparse_array.rs` | 15 |

---

## 25. Appendix C — Allocator Call Map

Sites where C-allocator functions are called (must all be audited/replaced):

| File | `opj_malloc` | `opj_calloc` | `opj_realloc` | `opj_free` |
|------|:---:|:---:|:---:|:---:|
| `j2k.rs` | 37 | 23 | 28 | 101 |
| `tcd.rs` | 7 | 7 | — | 22 |
| `pi.rs` | 4 | 5 | — | 18 |
| `t1.rs` | 1 | 2 | — | 9 |
| `c_api_types.rs` | 2 | — | — | 4 |
| `t2.rs` | 2 | 1 | — | 4 |
| `mct.rs` | 2 | — | — | 2 |
| `image.rs` | 1 | — | — | 2 |
| `openjpeg.rs` | — | — | — | 3 |
| `bio.rs` | 1 | — | — | 1 |

**Total**: ~57 `malloc` + ~38 `calloc` + ~28 `realloc` + ~166 `free` = **~289 allocator call sites** to audit.

---

## 26. Appendix D — Dependency Audit

| Crate | Version | Used By | Action |
|-------|---------|---------|--------|
| `bitflags` | 2.9.1 | `j2k.rs` (`J2KState`) | Keep |
| `log` | 0.4 | `event.rs` | Keep |
| `libc` | 0.2 (optional) | `malloc.rs`, `fprintf.rs` | Reduce scope; replace aligned alloc with `std::alloc` |
| `sprintf` | 0.4 | `event.rs` | Replace with `format!()` (Phase 14) |
| `byteorder` | 1 | `jp2.rs` | Replace with `{u32,u16}::from_be_bytes()` |
| `smallvec` | 1 | `invert.rs` | Keep (or replace with stack array) |
| `once_cell` | 1.19 | Unused? | Audit; remove if unused |
| `wide` | 0.7 | Unused | **Remove** |
| `rayon` | 1.11 | Dead code in `dwt.rs` | Feature-gate under `parallel` until Phase 15 |
| `image` | 0.25.6 | Binaries only | Move to `[[bin]]` deps or `[dev-dependencies]` |
| `clap` | 4.4 | Binaries only | Move to `[[bin]]` deps |
| `tempfile` | 3 (dev) | Tests | Keep |

---

## Summary: Execution Priority

For maximum impact per unit of effort:

| Priority | Phase | Impact | Effort | Why |
|:--------:|:-----:|:------:|:------:|-----|
| **P0** | 0 | Foundation | Low | Tooling/benchmarks enable everything else |
| **P1** | 1 | High | Medium | Allocator is the root of memory bugs |
| **P2** | 2 | High | Medium | Image ownership prevents double-free/use-after-free |
| **P3** | 5+6 | Very High | Very High | j2k teardown was the crash bug; owned fields eliminate it |
| **P4** | 3 | Medium | Low | Stream cleanup enables in-memory path |
| **P5** | 16 | Medium | Low | In-memory encode/decode (production need) |
| **P6** | 11+12 | High | Medium | DWT+MCT are 40-60% of runtime; SIMD = big wins |
| **P7** | 10 | Medium | High | T1 is complex but parallelizable |
| **P8** | 15 | High | Medium | Threading unlocks multi-core |
| **P9** | 17 | Medium | Medium | Ergonomic public API |

---

*This document should be updated as phases are completed. After each phase, re-run the full test suite and update the appendices with new counts.*
