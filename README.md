# openjp2-rs

A pure-Rust port of [OpenJPEG](https://github.com/uclouvain/openjpeg) — a JPEG 2000 codec.

**Goal:** 100% idiomatic Rust — no `extern "C"` business logic, no raw-pointer data structures, minimal `unsafe` confined to thin FFI shims and provably-safe boundary crossings. The C source was mechanically translated first; this repository is the incremental refactor toward that goal.

---

## Status

**~35% of the way to fully idiomatic Rust.**

The codec is fully functional and all tests pass. The refactor is proceeding module-by-module, replacing raw-pointer structs with owned/borrowed Rust types and eliminating `unsafe` blocks from algorithmic code. Progress by area:

| Module | Status | Notes |
|---|---|---|
| `ffi/malloc.rs` | ✅ Safe API | `AlignedVec<T>` RAII wrapper replaces manual `opj_malloc`; slice accessors exposed |
| `dwt` (5-3 integer) | ✅ Refactored | `DwtBuf<'a>` replaces `dwt_local`; `dwt_local`/`dwt_safe` deleted; all decode paths (whole-tile + partial-window) use `&mut [i32]`, no pointer fields |
| `dwt` (9-7 float) | 🔄 In progress | `real97.rs` retains `v8dwt_local` with raw `*mut opj_v8_t`; zone-by-zone strategy planned |
| `dwt` (encode) | 🔄 Partial | `layout.rs` encode helpers still use `unsafe extern "C" fn` function-pointer dispatch |
| `ht_dec` | 🔄 Partial | High-throughput decoder partially idiomatic; reversible readers use safe slice views |
| `numeric/sparse_array` | 🔄 Partial | Internal logic mostly safe; FFI boundary uses `.as_mut_ptr()` for read/write |
| `j2k`, `tier1`, `tcd`, `t2`, `pi` | ❌ Not yet | Directly translated C; still uses raw pointers throughout |
| `io/stream` | ❌ Not yet | C-style callback streams; target is `Read + Write + Seek` traits |
| `jp2`, `mct`, `image` | ❌ Not yet | Struct-of-pointers patterns; target is owned structs with lifetime bounds |

---

## Building

```sh
cargo build
cargo test
```

Optional parallel DWT (Rayon):

```sh
cargo build --features parallel
```

---

## Architecture intent

The long-term target architecture:

- **No `extern "C"` blocks in algorithmic code.** All C declarations are restricted to `src/ffi/` shim files.
- **No raw-pointer fields in data structs.** Types borrow (`&'a mut [T]`) or own (`Vec<T>`, `AlignedVec<T>`) their memory. Lifetimes prove aliasing and release at the type level.
- **`unsafe` only at provable boundaries:** slice construction from FFI-allocated tile data, union field access in SIMD structures, and thin C-interop shims. No `unsafe` inside transform kernels or codec logic.
- **Idiomatic iteration:** `Iterator`, `chunks_exact_mut`, `copy_from_slice` replace pointer-offset loops.

### DWT refactor pattern (completed for 5-3)

```rust
// Before: raw pointer struct
struct dwt_local { mem: *mut i32, sn: i32, dn: i32, cas: i32 }

// After: borrowed slice
struct DwtBuf<'a> { buf: &'a mut [i32], sn: i32, dn: i32, cas: i32 }
```

Scratch memory is owned by `AlignedVec<i32>` at the call site and handed in as `&mut [i32]`. The horizontal and vertical pass share the same buffer through sequential reborrows — no aliasing unsafe needed.

---

## Tests

29 tests (15 unit + 14 integration). Run with:

```sh
cargo test
```

The integration suite includes encode/decode roundtrips and pixel-exact visual regression against known-good JPEG 2000 files.

---

## Lineage

This is a fork/port of [uclouvain/openjpeg](https://github.com/uclouvain/openjpeg) (BSD-2-Clause). The original C codebase was translated to Rust and is being progressively refactored. Original copyright notices are preserved in `LICENSE`.
