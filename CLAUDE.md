# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

**openjp2-rs** is a pure-Rust port of OpenJPEG (JPEG 2000 codec). The C source was mechanically translated first; this repository represents an incremental refactor toward **100% pure Rust with ZERO C interop**.

**Goal:** Complete elimination of all C FFI. This is not a binding or wrapper—it's a full rewrite in idiomatic Rust. No `extern "C"`, no shims, no thin layers. Pure Rust all the way down.

**Current status:** ~35% refactored. The codec is fully functional and all tests pass. Refactoring proceeds module-by-module, systematically removing all C-isms.

## Build & Test Commands

```sh
# Standard build and test
cargo build
cargo test

# With parallel DWT (Rayon)
cargo build --features parallel

# Run single test
cargo test <test_name>

# Run the JP2 encoder binary
cargo run --bin jp2_encoder
```

## Test Fixtures & Environment

Integration tests require specific fixtures:

- **`tests/test2.jp2`**: Large real-world image for encode/decode roundtrip (committed in repo)
- **`lear.png`**: Place at crate root or set `OPENJP2_LEAR_PNG` env var to absolute path

Environment variables:
- `OPENJP2_ROUNDTRIP_PIXEL_STRICT=1`: Assert full per-sample equality in roundtrip tests
- `OPENJP2_LEAR_PNG`: Override path to lear.png fixture

Visual artifacts from roundtrip tests are written to `roundtrip-visual/` (auto-created).

## Architecture & Refactor Strategy

### Core Principle: C → Pure Idiomatic Rust

The refactor follows a consistent pattern across all modules:

```rust
// Before (mechanically translated C):
struct dwt_local {
    mem: *mut i32,
    sn: i32,
    dn: i32,
    cas: i32
}

// After (idiomatic Rust):
struct DwtBuf<'a> {
    buf: &'a mut [i32],
    sn: i32,
    dn: i32,
    cas: i32
}
```

**Target architecture (100% Rust, ZERO C interop):**
- **No `extern "C"` anywhere** — not in algorithmic code, not in FFI shims, nowhere. Delete all C interop.
- **No C API layer** — this is a pure Rust library, not a binding. The `src/ffi/` directory is legacy from mechanical translation and will be eliminated.
- **No raw-pointer fields in data structs** — types borrow (`&'a mut [T]`) or own (`Vec<T>`, `AlignedVec<T>`)
- **`unsafe` only where performance demands it** — hot-path optimizations like SIMD or critical loops. Not for FFI, not for convenience.
- **Idiomatic iteration** — `Iterator`, `chunks_exact_mut`, `copy_from_slice` replace pointer-offset loops
- **Rust stdlib and ecosystem** — use `std::io::{Read, Write, Seek}`, not C-style callbacks

### Memory Ownership

- **`AlignedVec<T>`** (in `ffi/malloc.rs`): Temporary RAII wrapper from the mechanical translation phase. Provides aligned allocations with safe slice accessors.
  - Long-term: consider replacing with standard `Vec<T>` or specialized allocators as needed
  - The `ffi/malloc.rs` module exists only to bridge legacy code; eliminate as refactor progresses
- **Scratch buffers**: owned by `AlignedVec<T>` or `Vec<T>` at call site, handed in as `&mut [T]`
- **Sequential borrows**: horizontal/vertical DWT passes share the same buffer through reborrows (no aliasing, no `unsafe`)

### Module Structure

```
src/
├── ffi/              # ⚠️ LEGACY - TO BE DELETED
│                     # Contains C interop remnants from mechanical translation
│                     # Target: eliminate this entire directory
├── dwt/              # Discrete Wavelet Transform
│   ├── int53.rs      # ✅ 5-3 integer DWT (refactored)
│   ├── real97.rs     # 🔄 9-7 float DWT (in progress)
│   └── layout.rs     # 🔄 Encode helpers (partial)
├── ht_dec/           # 🔄 High-throughput decoder (partial)
├── numeric/          # 🔄 sparse_array (partial)
├── j2k/              # ❌ JPEG 2000 codestream codec (not yet)
├── tcd/              # ❌ Tile coder/decoder (not yet)
├── tier1/            # ❌ Tier 1 entropy coding (not yet)
├── t2/               # ❌ Tier 2 packet assembly (not yet)
├── pi/               # ❌ Packet iterator (not yet)
├── jp2/              # ❌ JP2 container format (not yet)
├── mct/              # ❌ Multi-component transform (not yet)
├── image.rs          # ❌ Image structures (not yet)
└── io/stream/        # ❌ I/O streams (not yet - target: Read+Write+Seek traits)
```

Legend: ✅ Refactored | 🔄 In progress | ❌ Not yet refactored (still uses raw pointers)

## Refactor Guidelines

When working on a module refactor:

1. **Read the guidance docs first**: Check `docs/<module>_guidance.md` (e.g., `docs/dwt_guidance.md`) if it exists
2. **Review refactor progress**: See `docs/REFACTOR_PROGRESS.md` for phase status and checklist
3. **Follow the DWT pattern**: The completed 5-3 DWT refactor (`src/dwt/int53.rs`) is the reference implementation
4. **Maintain test gates**: All 29 tests must pass after each change
5. **Minimize `unsafe`**: Use only where performance is critical (hot paths, SIMD). Default to safe Rust.
6. **Eliminate C patterns**: Remove all `extern "C"`, raw pointers, manual memory management, C-style callbacks
7. **Pure Rust APIs**: Expose idiomatic Rust interfaces using standard traits (`Read`, `Write`, `Iterator`, etc.)
8. **Preserve safety**: Avoid introducing security vulnerabilities (command injection, XSS, etc.)

### Non-Negotiables

- **No new C interop code** — Do not add `extern "C"` blocks or FFI bindings
- **No unsafe shortcuts** — Use `unsafe` only for genuine performance wins in hot paths, not to work around the borrow checker
- **Delete, don't preserve** — When removing C-style code, delete it entirely. Don't leave commented-out C or compatibility shims.

### Key Refactor Zones (from docs/REFACTOR_PROGRESS.md)

The refactor follows a phased plan tracked in `docs/REFACTOR_PROGRESS.md`:

- **Phase 1 (Done)**: Memory allocator unification via `ffi/malloc.rs`
- **Phase 6 (Done)**: J2K teardown & Drop safety
- **Phase 11**: DWT hot path (5-3 done; 9-7 in progress)
- **Phases 2, 8-10, 12-17**: Awaiting refactor (image ownership, tier1/t2, MCT, HTJ2K, API redesign)

## Documentation

- **README.md**: High-level status, building, architecture intent
- **docs/**: Detailed refactor plans, module-specific guidance, progress tracking
- **tests/README.md**: Integration test fixtures and visual output details

## Critical: This Is NOT a C Binding

**This project is a complete rewrite, not a wrapper.**

- ❌ Not a C library with Rust bindings
- ❌ Not a Rust FFI layer over OpenJPEG
- ❌ Not a thin safe wrapper around unsafe C calls
- ✅ **A pure Rust implementation** of the JPEG 2000 codec

When refactoring:
- Delete C code, don't wrap it
- Replace C patterns with Rust idioms, don't preserve them
- The mechanical translation was just a starting point to ensure correctness; now we rewrite for safety and performance

## Code Style Notes

- The codebase allows non-snake-case and other legacy C naming via `#![allow(...)]` in lib.rs
- This is intentional for the mechanical translation phase
- As modules are refactored, they gradually adopt Rust naming conventions
- Do not create new raw-pointer patterns in refactored modules
