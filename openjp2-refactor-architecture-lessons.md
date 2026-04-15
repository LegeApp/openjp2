# Architecture lessons from `heic-decoder-rs-new` and `zenwebp` for an `openjp2` / openjp2-rs refactor

This note compares two codecs the team treats as **reference-quality Rust** (`heic-decoder-rs-new`, `zenwebp`) with the current **`openjp2-test-rustier`** tree. The goal is to capture repeatable patterns so a JPEG 2000 refactor can be “right the first time” on API shape, layering, safety, and operability—not to nitpick either codebase.

---

## 1. Layering: container vs codestream vs bitstream

**HEIC:** `heif/` parses ISOBMFF (boxes, items, references); `hevc/` decodes the video codec. The crate root orchestrates: parse container → resolve primary item / grid / overlay → call codec with the right bytes and side metadata (`hvcC`, transforms).

**WebP:** `mux/` demuxes RIFF chunks; `decoder/` decodes VP8/VP8L; `encoder/` is separate. Extended WebP and animation flow through demux first, then the codec.

**JPEG 2000 analogy:** JP2 boxes (`jp2`) vs J2K codestream (`j2k`) vs Tier-1/Tier-2/bit readers is the same kind of split. A healthy layout keeps:

- **Box / file format** (sizes, offsets, metadata, colour, channels) in one place.
- **Codestream** (markers, SIZ, COD, QCD, progression, packets) in another.
- **Hot math** (DWT, MQ/CABAC, HT passes) behind small, testable modules.

**OpenJP2 today:** Those concerns exist as modules (`jp2`, `j2k`, `tcd`, `tier1`, `ht_dec`, …) but the **C-era glue** (`codec`, `openjpeg`, `cio`, `stream`) and very large single files (e.g. packet iteration / PI) make the boundary harder to see than in the HEIC/WebP crates.

**Lesson:** Make the **JP2 demux → codestream bytes → decode pipeline** an explicit, documented pipeline with narrow types between stages (similar to `HeifContainer` → `decode_with_config`). Avoid growing new logic in “god” modules; split when a file stops being about one responsibility.

---

## 2. Public API: config, request builders, and two-phase decode

**HEIC:**

- `DecoderConfig` is a stable handle; real work uses **`DecodeRequest`** with `with_output_layout`, `with_limits`, `with_stop`, then `decode()` or `decode_into()`.
- **`ImageInfo::from_bytes`** probes headers without full decode, with a dedicated **`ProbeError`** (`NeedMoreData`, `InvalidFormat`, `Corrupt`).

**WebP:**

- **`DecodeConfig`** (limits + decode options) + **`DecodeRequest::new(&config, data)`** for one-shot paths.
- **`WebPDecoder`** supports **two-phase** use: build/parse headers once, inspect **`info()`**, size output with **`output_buffer_size()`**, then **`read_image`**. That avoids reparsing and lets callers allocate once.

**OpenJP2 today:** A Rust-friendly surface is emerging (`encode` helpers, `detect_format`), but the **dominant interface is still C-shaped** (`opj_*`, raw pointers, boolean status codes). Callers cannot get a clean “probe then decode” or “decode into buffer” story without touching legacy types.

**Lesson:** Plan a **small idiomatic API** early:

- `DecodeConfig` / `DecodeLimits` / optional stop token.
- `DecodeRequest` or `J2kDecoder::build(&[u8])` with **`info()`** before allocation and **`decode_into`**.

Keep C bindings as a **thin adapter** over that core, not the other way around.

---

## 3. Resource limits and denial-of-service resistance

**HEIC:** `Limits` (dimensions, pixels, memory) are checked **before** large allocations where possible; `estimate_memory` documents what is counted. HEVC path rejects absurd SPS dimensions before allocating the frame.

**WebP:** `Limits` has **sensible defaults** (max dimension, total pixels, frame count, file size, memory) plus `Limits::none()` explicitly marked unsafe for untrusted input. Helpers like `check_dimensions`, `check_file_size`, `check_memory` centralize policy.

**Lesson:** For JPEG 2000, limits should cover at least:

- Canvas size, tile count, **max decomposition levels**, codestream length, per-component bit depth, and **estimated working set** (tile buffers, code-blocks, meta).

Enforce limits at **container parse**, **SIZ/read header**, and **before** allocating tile/code-block storage—not only after decode failure.

---

## 4. Errors: taxonomy, tracing, and hot-path size

**HEIC:**

- **`HeicError`** vs **`HevcError`** vs **`ProbeError`** separate container, codec, and lightweight probe failures.
- **`Result<T> = Result<T, At<HeicError>>`** via `whereat` so errors carry **source location** for production debugging.

**WebP:**

- Rich **`DecodeError`** (`thiserror`, `non_exhaustive`) for the public surface.
- **`InternalDecodeError`** (`repr(u8)`, no heap) for **hot paths**; conversion to `DecodeError` only at the API boundary—documented to keep `Result` small inside loops.

**OpenJP2 today:** Errors are split between **event callbacks**, **C-style return codes**, and ad hoc Rust patterns. That makes consistent error propagation and testing harder than in the two reference crates.

**Lesson:**

- Use **typed errors** with stable categories (format, unsupported, corrupt, limit, cancelled).
- Optionally wrap with **`whereat::At`** (or similar) for public APIs.
- Consider a **compact internal error** for Tier-1 / bitstream inner loops if profiling shows register/stack pressure.

---

## 5. Cooperative cancellation

Both **HEIC** (`enough::Stop`, `check_stop` in grid/overlay loops) and **WebP** (`DecodeError::Cancelled`, internal cancel variant) support **cooperative** cancellation.

**Lesson:** Long-running JP2 decode (large tiles, many layers) should accept an optional **stop token** checked at tile / resolution / packet boundaries, not only between images.

---

## 6. Concurrency model

**HEIC:** Independent tiles use **`rayon`** behind a **`parallel`** feature; sequential path still checks `stop`.

**Lesson:** For OpenJP2, if parallel decode is kept: **feature-gate** it, keep the **sequential pipeline correct and tested**, and only parallelize where work units are **provably independent** (similar to grid tiles in HEIC).

---

## 7. I/O abstraction: slice-first, `no_std` friendly

**WebP** uses **`SliceReader`** as a `no_std` alternative to `Cursor<&[u8]>` with explicit bounds checks.

**HEIC** is **`no_std` + `alloc`** with `#![forbid(unsafe_code)]`.

**OpenJP2** supports `no_std` in places but is **tied to stream callbacks and optional libc** for file I/O.

**Lesson:** Define a **`ReadCursor` / `ByteSource`** trait (or concrete slice reader) used by **new** decode paths; map `std::io::Read` and C `opj_stream` to that adapter. Tests and fuzzers should target the **slice** entry point.

---

## 8. SIMD and platform code organization

**Zenwebp’s `docs/ARCHITECTURE-CLEANUP.md`** is explicit that **scattering the same algorithm across many per-arch files** hurts maintenance and risks drift; the desired end state is **one module per algorithm** with dispatch / `cfg` inside.

**HEIC** keeps `transform` + `transform_simd` alongside scalar code but in a **small** crate footprint.

**Lesson:** For OpenJP2, prefer **co-locating** scalar + SIMD variants (or generated tiers) for DWT, mct, and hot Tier-1 paths. If a file set must diverge, **document why** and add **parity tests** (zenwebp’s repo is test-heavy—see below).

---

## 9. Testing, fuzzing, and diagnostics

**Zenwebp:** Large `tests/` suite (conformance, animation, parity, benchmarks), **`fuzz/`** targets, **`dev/`** tuning harnesses.

**HEIC:** Smaller surface but **compare crate** (`hevc-compare`) for validation against references.

**OpenJP2:** Has tests and benches (`ht_uvlc`, roundtrip) but the **overall coverage story** is uneven relative to zenwebp’s breadth.

**Lesson:** Early investment in **corpus tests** (JP2 and J2K), **roundtrip encode/decode**, **reference binary comparisons**, and **fuzz entry points** tied to the **slice decode API** pays off before the internal graph is huge.

---

## 10. Documentation and API contracts

**Zenwebp** and **HEIC** use **`#![warn(missing_docs)]` / `#![deny(missing_docs)]`**, detailed crate-level docs, and **`non_exhaustive`** where extension is expected.

**HEIC** documents **ICC / colour** behaviour and limits; **zenwebp** documents that ICC is **preserved but not applied**—clear contract for users.

**Lesson:** For openjp2-rs, document **colour space, bit depth, alpha, and ICC** behaviour explicitly (match libopenjpeg or document intentional differences).

---

## 11. What openjp2 already does that aligns with these lessons

- **`ht_dec/`** is split into **`block`, `state`, `phases`, `uvlc`, …** with a focused `mod.rs`—closer to the maintainability goal than monolithic C ports.
- **`encode.rs`** introduces **user-facing concepts** (quality, presets) decoupled from raw OpenJPEG parameters—good direction for a native API.
- **Feature flags** (`std`, `file-io`, `parallel`, `bench`) mirror patterns used elsewhere.

---

## 12. Suggested priorities for a “greenfield” openjp2-rs core

1. **Define layers:** `jp2_box` → `codestream` → `decode_context` → `image_buffer`, with owned types and `Result` at each boundary.
2. **Ship a Rust API first:** `DecodeConfig`, limits, probe, `decode_into`, optional cancel—then wrap C ABI if needed.
3. **Unify error story:** typed errors + optional `At`; avoid boolean + side-channel logging as the only failure path.
4. **Centralize limits** and apply them before allocations.
5. **Keep hot paths lean:** small internal errors; avoid `String` in inner loops.
6. **Plan SIMD like zenwebp’s cleanup doc:** one logical home per algorithm, shared tests.
7. **Grow tests/fuzz** alongside refactors, not after.

---

## Repositories reviewed

- `/mnt/Samsung980_1TB/Rust-projects/heic-decoder-comparison/heic-decoder-rs-new`
- `/mnt/Samsung980_1TB/Rust-projects/heic-decoder-comparison/zenwebp`
- `/mnt/Samsung980_1TB/Rust-projects/openjp2-test-rustier`

---

## 13. Immediately actionable items for openjp2-test-rustier

These are concrete, low-effort changes identified from the review that can be applied incrementally during ongoing refactors (DWT split, etc.), beyond the "less C surface" work already underway.

### 13.1 Replace C math intrinsics with Rust equivalents

`dwt.rs` imports `floor()` via `extern "C"`. Rust's `f64::floor()` is a lang intrinsic — no FFI needed. Same for any `ceil`, `abs`, etc. Fix during DWT split.

### 13.2 Replace `memcpy` / `memset` with safe Rust

Scattered `extern "C" { fn memcpy(...) }` and `memset` calls in `dwt.rs`, `t2_decode.rs`, `malloc.rs`, etc. Replace with `ptr::copy_nonoverlapping`, `slice::copy_from_slice`, or `slice::fill` as appropriate. Each is a trivially replaceable C dependency.

### 13.3 `OPJ_BOOL` → `bool` in new/refactored functions

Whenever touching a function during a module split, return `bool` (or `Result`) instead of `OPJ_BOOL` (`i32`). Incremental and zero-cost. Do not mass-convert existing untouched functions.

### 13.4 Centralize allocation limits (`DecodeLimits`)

Currently `max_cs_size`, `max_comp_size`, and dimension limits are scattered across `j2k_codec.rs` and `types.rs`. A small `limits.rs` module with a `DecodeLimits` struct checked at SIZ parse and before large aligned mallocs (especially DWT scratch buffers) would match review §3. Not urgent before DWT split, but should be on the radar.

### 13.5 Co-locate scalar + future SIMD in DWT split

When splitting `dwt.rs`, organize so that when SIMD variants eventually land, they go next to the scalar version in the same file — not in separate arch-split files. This is a structural decision from review §8 that costs nothing now.

### 13.6 `#[non_exhaustive]` on public enums

`J2KFormat`, `EncodePreset`, `EncodeQuality` and other public enums should be `#[non_exhaustive]` to allow future variants without semver breakage. One-line additions per enum.

### Deferred (noted for later)

- **Unified error type** (§4) — needs crate-wide `Jp2Error` design
- **DecodeConfig / probe API** (§2) — public API redesign, after internals are clean
- **Cooperative cancellation** (§5) — needs stop token plumbing through tile/resolution loops
- **`#![deny(unsafe_code)]`** on safe submodules — after DWT and remaining C calls are replaced

---

*Generated as an architecture review for internal refactor planning (April 2026).*

---

## 14. Endgame execution plan (repo-specific, pre-optimization)

This section translates `endgame.md` into an execution order matched to the current tree state.

### 14.1 Current file-size snapshot (main remaining files)

- `jp2.rs`: 2204 lines
- `types.rs`: 1360 lines
- `image.rs`: 834 lines
- `openjpeg.rs`: 806 lines
- `c_api_types.rs`: 654 lines
- `stream.rs`: 644 lines
- `tgt.rs`: 414 lines
- `encode.rs`: 414 lines
- `malloc.rs`: 408 lines
- `mct.rs`: 335 lines
- `sparse_array.rs`: 317 lines
- `bio.rs`: 222 lines
- `cio.rs`: 168 lines
- `lib.rs`: 163 lines

### 14.2 Buckets (confirmed against current code)

#### Keep and modernize

- `bio.rs`
- `cio.rs`
- `image.rs`
- `jp2.rs`
- `mct.rs`
- `sparse_array.rs`
- `stream.rs`
- `tgt.rs`

#### Shrink into facades

- `encode.rs`
- `lib.rs`

#### Replace internals with Rust-native types

- `types.rs`

#### Quarantine compatibility surface

- `openjpeg.rs`
- `c_api_types.rs`
- `malloc.rs` (eventually remove or reduce to aligned-only helper)

### 14.3 First execution slice: BIO + TGT (do these together)

This is the highest-confidence first move because callsites are concentrated and behavior is well bounded.

#### Why first

- `t2/t2_encode.rs` and `t2/t2_decode.rs` are direct users of BIO and TGT packet header coding.
- `tcd/tile_init.rs` constructs/re-inits precinct tag trees (`incltree`, `imsbtree`).
- Both modules are currently raw-pointer APIs, so moving them together avoids churn twice.

#### Implementation strategy (compatibility-preserving)

1. Keep existing exported symbol names for now (`opj_bio_*`, `opj_tgt_*`) as thin wrappers.
2. Introduce internal owned cores in-place:
	 - `BioWriter` / `BioReader` logic inside `bio.rs` (slice/offset/bit state).
	 - `TagTree` owned node storage in `tgt.rs` (`Vec<TagTreeNode>` semantics).
3. Convert internals first, then optionally migrate callsites to direct Rust methods in a follow-up.
4. Eliminate `memset` from `tgt.rs` while preserving exact reset behavior.

#### Acceptance gate for slice 1

- `cargo build` succeeds.
- full `cargo test` passes (expect current baseline: all pass, 1 ignored).
- no packet-header behavior regression in `t2` roundtrip tests.

### 14.4 Second slice: image/stream ownership and dataflow

#### `image.rs`

- Continue moving callers to component/data slice accessors.
- Minimize direct external mutation of raw component pointers.
- Keep image/component memory ownership centralized here.

#### `stream.rs`

- Split conceptual layers in-file (or modules):
	- Rust-native stream core (`Read/Write/Seek` path)
	- callback-compat adapter path
- Make Rust-native path default for internal decode/encode flows.

### 14.5 Third slice: type model and public surface

#### `types.rs`

- Start replacing mirror-pointer fields with owned forms where feasible:
	- `cp_comment`: pointer -> owned string/cstring holder
	- `cp_matrice`: pointer -> owned vector-backed representation
	- `mct_data`: pointer -> typed optional payload
- Keep `from_c()` as boundary adapter, not canonical internal constructor.

#### `lib.rs` + `encode.rs`

- Keep growing safe API surface from `encode.rs`.
- In `lib.rs`, prepare for Rust-first exports by reducing blanket C-surface re-exports in a staged way.

### 14.6 Final compatibility quarantine slice

#### `openjpeg.rs` and `c_api_types.rs`

- Treat as boundary-only modules.
- Keep `#[no_mangle]` and C ABI adaptation here; do not let internals depend on them.
- Prefer internal calls into Rust-native session/config/decode APIs.

#### `malloc.rs`

- Remove general-purpose malloc/realloc/free usage from internals.
- Keep only aligned allocation helper where demonstrably required by kernels/hot paths.

### 14.7 Low-risk sequencing for near-term work

1. `bio.rs` + `tgt.rs` internals (compat wrappers retained)
2. Minimal callsite adaptations in `t2/*` and `tcd/tile_init.rs` as needed
3. `image.rs` ownership tightening
4. `stream.rs` split of native vs callback paths
5. `types.rs` replacement of pointer-heavy parameter internals
6. `lib.rs` export shaping + `encode.rs` promotion
7. `openjpeg.rs` / `c_api_types.rs` quarantine hardening
8. `malloc.rs` reduction/removal
9. `cio.rs` shrink/absorb
10. `sparse_array.rs` polish only

### 14.8 Operational rule for these slices

- Preserve behavior first, optimize second.
- Keep each slice independently testable and revertable.
- No broad API break in one jump: use compatibility wrappers while migrating internals.
