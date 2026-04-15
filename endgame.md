Yes. At this point the remaining medium files should be treated as a **cleanup and consolidation phase**, not as more “big-kernel” rewrites.

The overall play is:

1. **Keep** files that are real internal subsystems and make them clean Rust modules.
2. **Shrink** files that are transitional adapters.
3. **Delete or quarantine** files that only exist for C compatibility.
4. **Move ownership inward** so `malloc.rs` and most raw-pointer glue become unnecessary.

That matches the later phases of your refactor plan: after J2K/T2/TCD/T1/DWT/MCT/HT, the rest is mostly support modules, public API redesign, and in-memory stream cleanup. 

Below is the play-by-play I would give an agent.

---

# Global rule for the remaining files

Split them into four buckets:

## A. Keep and modernize

* `bio.rs`
* `cio.rs`
* `image.rs`
* `jp2.rs`
* `mct.rs`
* `sparse_array.rs`
* `stream.rs`
* `tgt.rs`

## B. Shrink into thin facades

* `encode.rs`
* `lib.rs`

## C. Replace with internal Rust-native types

* `types.rs`

## D. Quarantine or obsolete

* `malloc.rs`
* `c_api_types.rs`
* `openjpeg.rs`

That is the simplest way to think about the endgame.

---

# 1. `bio.rs`

## What it is

A tiny bitstream coder/decoder used by T2. It is currently a raw-pointer state machine with manual create/init/destroy and byte-in/byte-out helpers.

## What to do

Turn it into the canonical **RAII bit-IO layer**.

### Target

* `BioWriter<'a> { buf: &'a mut [u8], pos, bitbuf, ct }`
* `BioReader<'a> { buf: &'a [u8], pos, bitbuf, ct }`

### Refactor map

* `opj_bio_create` / `destroy` → delete internally
* `opj_bio_init_enc` → `BioWriter::new(&mut [u8])`
* `opj_bio_init_dec` → `BioReader::new(&[u8])`
* `opj_bio_putbit`, `write`, `flush` → writer methods
* `opj_bio_getbit`, `read`, `inalign` → reader methods
* `numbytes` → `bytes_written()` / `bytes_read()`

### Why

T2 already depends on BIO for packet header coding, so BIO should become a safe utility module instead of exposing raw `opj_bio_t*`.

### End-state

Keep `bio.rs`, but make it a small safe internal utility. It should survive.

---

# 2. `cio.rs`

## What it is

Low-level byte read/write helpers. It is already partly modernized: `opj_write_bytes` and `opj_read_bytes` use slices and big-endian conversion. 

## What to do

Keep it, but shrink it hard.

### Target

Turn it into a tiny `bytes.rs`-style helper module:

* `read_be_u16`
* `read_be_u32`
* `write_be_u16`
* `write_be_u32`
* maybe `read_at` helpers

### Refactor map

* kill remaining pointer/out-param style helpers
* return values directly
* use slices everywhere
* if `jp2.rs` and `j2k` marker code already use `byteorder`, consider folding `cio.rs` into a small shared buffer helper module

### End-state

Either:

* keep as a tiny helper module, or
* absorb into `j2k_convert.rs` / marker reader-writer helpers

This file should become boring.

---

# 3. `encode.rs`

## What it is

A high-level safe façade that already looks much more Rust-native than the codec-core files, with `EncodeQuality`, `EncodePreset`, and `Rgb8EncodeSettings`. 

## What to do

Keep it. This is the **good direction**.

### Target

This should become the beginning of the final public Rust API.

### Refactor map

* keep quality/preset/settings types
* move more callers away from raw `opj_cparameters_t`
* build on this instead of expanding `openjpeg.rs`
* make it call internal Rust-native encoder/session APIs, not C-style wrappers

### End-state

This file grows in importance, not shrinks. It is part of the post-C-surface future.

---

# 4. `image.rs`

## What it is

One of the most important transition files. It already stores component data in `Vec<i32>` and exposes safer helpers like `data()`, `data_mut()`, `alloc_data()`, `set_data_ptr()`, and property-copy logic. 

## What to do

This should become the **ownership center** for image/component memory.

### Target

Make `opj_image` and `opj_image_comp` fully Rust-owned internally.

### Refactor map

* finish moving callers off raw `image.comps` pointer access
* add safe `comps()` / `comps_mut()` slice APIs if not already present everywhere
* keep `Vec<i32>` as the internal backing store
* delete old “free image data ptr” assumptions from callers
* centralize any pointer adaptation here only if still needed for temporary compatibility

### Why

This is the file that makes `read_siz`-style refactors possible. It already demonstrates the desired direction better than most other files. 

### End-state

Keep it, strengthen it, and make other modules depend on it.

---

# 5. `jp2.rs`

## What it is

The JP2 container layer. It already reads like more modern Rust:

* `Jp2BoxHeader`
* `Read/Write`
* `byteorder`
* typed box parsing/writing
* Vec-backed component/color state.

## What to do

Keep it and continue the trajectory.

### Target

This should be the **container façade** over the J2K codestream engine.

### Refactor map

* keep `Jp2BoxHeader`
* split box families if needed:

  * file boxes
  * image header boxes
  * color boxes
  * codestream linkage
* replace remaining `OPJ_BOOL` returns internally with `Result`
* keep event/log conversion only at outer boundary
* make `jp2.rs` depend on cleaned `stream.rs` and `j2k` internals, not vice versa

### End-state

This is a real subsystem and should survive mostly intact, just cleaner.

---

# 6. `lib.rs`

## What it is

Crate root. Right now it still exports the C-flavored surface broadly, including `c_api_types`, `openjpeg`, and safe helpers all together. 

## What to do

This becomes the **public surface traffic cop**.

### Target

Two-tier export strategy:

* **default public API** = safe Rust API
* **compat API** = optional legacy/ffi module

### Refactor map

* stop re-exporting everything from `c_api_types` by default
* keep `Codec`, `Stream`, image types, and high-level encode/decode helpers at top level
* move C compatibility behind a feature or submodule like `ffi`
* keep format detection helpers

### End-state

`lib.rs` should clearly advertise: “this is a Rust crate first.”

---

# 7. `malloc.rs`

## What it is

A compatibility allocator layer, including aligned allocation and std/no_std branches. 

## What to do

Yes: **make it obsolete as a first-class module**.

But not by ripping it out in one shot.

### Target

Reduce it to one of these:

* a tiny internal aligned-allocation helper used only where absolutely necessary, or
* delete it entirely if all aligned scratch and image buffers move to Rust-owned vectors / boxed slices / custom workspace structs

### Refactor map

* remove ordinary `malloc/calloc/realloc/free` callsites by moving ownership into `Vec`, `Box`, `Vec<Option<_>>`, etc.
* keep only specialized aligned allocation if DWT or another hot path truly requires it
* if aligned scratch remains needed, move that helper into the specific module that needs it, rather than keeping a global “malloc.rs” abstraction
* stop importing `malloc::*` all over the codebase

### End-state

`malloc.rs` should either disappear or shrink to a tiny private `aligned.rs`.

That is exactly in line with your plan to make allocator-style C ownership go away. 

---

# 8. `mct.rs`

## What it is

A hot-path math module for multi-component transform. It includes fixed-point helpers and basis norms and is part of the “MCT hot path” phase in your plan.

## What to do

Keep it as a kernel module, just like DWT.

### Target

* safe slice-based RGB↔YUV / irreversible transform kernels
* tiny norm helpers
* no raw pointer public surface

### Refactor map

* split fixed-point helpers from transform loops if helpful
* make canonical APIs use `&mut [i32]` / `&mut [f32]`
* preserve scalar correctness first
* benchmark later for SIMD/intrinsics if needed

### End-state

Keep it, but make it look like `dwt`’s little sibling: a self-contained math backend.

---

# 9. `openjpeg.rs`

## What it is

The giant C API façade with `#[no_mangle]` exports like `opj_create_decompress`, `opj_setup_decoder`, `opj_read_header`, stream creation, codestream info destroyers, etc.

## What to do

This should be **quarantined**, not expanded.

### Target

Rename mentally to `ffi.rs` or `c_api.rs`.

### Refactor map

* stop letting internal modules depend on it
* make it a thin adapter over Rust-native session APIs
* move all `#[no_mangle]` and raw pointer conversion here
* feature-gate it if possible
* shrink it as the safe public Rust API grows

### End-state

If the goal is “100% idiomatic Rust, no C surface,” then this file is not the future.
It becomes:

* optional compatibility layer, or
* a separate crate eventually

So yes: it should survive only as a compatibility quarantine.

---

# 10. `sparse_array.rs`

## What it is

A Rust-native sparse block structure already using `Vec<Option<Vec<i32>>>`, with region/block helpers. 

## What to do

Keep it. It is already the right style.

### Target

This should remain a utility used by partial DWT decode and maybe other ROI paths.

### Refactor map

* maybe split public vs private helpers
* strengthen bounds-checking and region helpers
* keep it independent of codec-global state
* remove any stray C-style remnants

### End-state

A small, well-tested utility module. No reason to delete it.

---

# 11. `stream.rs`

## What it is

A mixed file:

* safe-ish `Read + Seek` / `Write + Seek` abstractions
* `CustomStream` bridging C callbacks
* in-memory/file/custom stream plumbing. 

## What to do

Keep it, but split along “Rust-native stream” vs “legacy callback bridge”.

### Target

Two layers:

* `StreamInner`: Rust-native stream abstraction
* `CustomStream`: compatibility adapter for callback-based callers

### Refactor map

* make the Rust-native layer the default internal path
* keep custom callback stream only as compatibility adapter
* continue using `Read`, `Write`, `Seek`
* move callback-specific ugliness behind constructors
* let `jp2`/`j2k` read/write from `Stream`, not from raw callbacks

### End-state

This is a keeper. It becomes cleaner as the C surface shrinks.

---

# 12. `tgt.rs`

## What it is

The tag-tree coder used by T2 packet headers. It is currently still pointer-heavy and C-shaped, with create/reset/setvalue/decode/encode operations. 

## What to do

Keep it, but modernize it the same way as BIO.

### Target

A small owned tree type:

```rust
struct TagTree {
    numleafsh: u32,
    numleafsv: u32,
    nodes: Vec<TagTreeNode>,
}
```

### Refactor map

* `opj_tgt_create` → `TagTree::new(...) -> Result<Self, TgtError>`
* remove raw `nodes: *mut ...`
* use `Vec<TagTreeNode>`
* make encode/decode methods take `&mut BioReader` / `&mut BioWriter`
* remove manual `memset`-style initialization

### Why

T2 packet header code depends on tag trees exactly the way it depends on BIO. BIO and TGT should be cleaned together.

### End-state

Keep it as a real internal subsystem.

---

# 13. `types.rs`

## What it is

Internal Rust-side parameter types and a few bridge types like `EncoderParameters`, `DecoderParameters`, `opj_tcd_marker_info`, and `Stream`. It still mirrors C closely and still carries raw-pointer fields like `cp_comment`, `cp_matrice`, and `mct_data`.

## What to do

Keep the concept, but **replace the contents**.

### Target

This file should become the crate’s internal typed model:

* `EncoderOptions`
* `DecoderOptions`
* `PacketMarkerInfo`
* `CodestreamIndexOptions`
* `Stream` re-export only if needed

### Refactor map

* replace raw pointer fields with Rust-owned types:

  * `cp_comment: Option<String>`
  * `cp_matrice: Option<Vec<i32>>`
  * `mct_data: Option<MctSpec>`
* replace giant copied C blobs with typed enums and vectors
* make `from_c()` an adapter layer, not the canonical constructor
* move truly C-facing mirrored structs out to `c_api_types.rs` or `ffi`

### End-state

`types.rs` should survive, but as an internal Rust-native types module, not as a C mirror.

---

# 14. `c_api_types.rs`

## What it is

The giant C type mirror: aliases like `OPJ_UINT32`, enums like `COLOR_SPACE`, `CODEC_FORMAT`, and lots of public C-flavored definitions. It also currently pulls in `malloc::*`, which is another sign of legacy coupling. 

## What to do

Yes: **make it obsolete as part of the normal Rust-facing design**.

But again, not by deleting it immediately.

### Target

This should become one of:

* `ffi/types.rs`, feature-gated
* or a compatibility-only module not re-exported by default

### Refactor map

* stop making it the default “public face” of the crate
* replace internal use of `OPJ_*` aliases gradually with ordinary Rust primitives where practical
* move true compatibility structs/enums here only
* keep `from_c()` / `to_c()` conversions near the FFI boundary
* remove `malloc` dependency from it

### End-state

If the crate’s future is Rust-first, `c_api_types.rs` is not core. It becomes a compatibility appendix.

---

# Suggested execution order

If I were sequencing these files now, I would do:

1. **`bio.rs` + `tgt.rs` together**
   They are tightly coupled to T2 and both want the same treatment: small owned internal coder types.

2. **`image.rs`**
   Strengthen it further so lingering raw image access patterns die.

3. **`stream.rs`**
   Make the Rust-native stream path the canonical one.

4. **`jp2.rs`**
   Continue container cleanup once stream and J2K sides are cleaner.

5. **`mct.rs`**
   Finish hot-path kernel cleanup after DWT.

6. **`types.rs`**
   Replace internal parameter/state models with Rust-native ones.

7. **`encode.rs` + `lib.rs`**
   Promote the safe API and change exports.

8. **`openjpeg.rs` + `c_api_types.rs`**
   Quarantine them as compatibility-only.

9. **`malloc.rs`**
   Delete or reduce to a tiny aligned-allocation helper once callsites are gone.

10. **`cio.rs`**
    Either keep tiny or absorb into shared byte helpers.

11. **`sparse_array.rs`**
    Minimal work; keep as a utility.

---

# The shortest play-by-play by file

## Keep and clean

* `bio.rs`: safe `BioReader` / `BioWriter`
* `cio.rs`: tiny byte helper module
* `image.rs`: ownership center for image/component memory
* `jp2.rs`: container subsystem
* `mct.rs`: math kernel subsystem
* `sparse_array.rs`: utility, barely touched
* `stream.rs`: Rust-native stream core + callback adapter
* `tgt.rs`: safe `TagTree`

## Keep but redefine

* `types.rs`: Rust-native internal types, not C mirrors

## Promote

* `encode.rs`: one of the main public Rust APIs
* `lib.rs`: expose safe Rust surface first

## Obsolete / quarantine

* `malloc.rs`: eliminate or reduce to tiny aligned helper
* `c_api_types.rs`: compatibility-only
* `openjpeg.rs`: compatibility-only FFI façade

---

# Bottom line

At this stage the codebase should stop being organized around “what C file did this come from?” and start being organized around:

* **kernels**: `dwt`, `mct`, `t1`
* **packet/block coders**: `t2`, `bio`, `tgt`, `pi`
* **tile/codestream orchestration**: `tcd`, `j2k`
* **container/stream/image utilities**: `jp2`, `stream`, `image`, `sparse_array`
* **public Rust API**: `encode`, `lib`
* **compatibility quarantine**: `openjpeg`, `c_api_types`, maybe leftover `malloc`

That is the real endgame.

And yes: **`malloc.rs` and `c_api_types.rs` should become obsolete in normal internal design**; **`openjpeg.rs` should be treated as a quarantine layer**, not as part of the modern architecture.

Yes. Here is the **strict ordered checklist** I would hand to the agent for the remaining files, with blunt labels:

* **KEEP** = real long-term module
* **SHRINK** = keep, but reduce scope
* **REPLACE** = keep concept, replace internals
* **QUARANTINE** = compatibility layer only
* **DELETE** = remove once replacements land

I am ordering this for **dependency sanity**, not alphabetically.

---

# Phase 0 — freeze boundaries before cleanup

## 0.1 `lib.rs` — **SHRINK / REORGANIZE LAST**

Do not start here. This is the crate face and should change **after** internals settle. Right now it still exports both safe and C-flavored surfaces together. 

Action:

* leave mostly alone until Phases 1–4 are done
* later, make safe Rust API the default export
* move FFI-ish exports behind a compatibility module or feature

## 0.2 `consts.rs` — **KEEP**

This is basically a constants/enums catalog: J2K markers, JP2 box types, event types, MQC constants. 

Action:

* keep as the canonical constant source
* do not let other modules re-declare constants
* maybe split later into `consts/j2k.rs`, `consts/jp2.rs`, `consts/mqc.rs`, `consts/event.rs` only if it improves readability
* do not spend much time here now

## 0.3 Module tree — **`foundation`**, **`numeric`**, **`coders`** (not `misc`)

Small, stable groupings live under `src/` as named module directories (paths stay re-exported at the crate root where needed so `crate::consts`, `crate::math`, `crate::mqc`, etc. still work):

| Directory | Role (endgame phases) |
|-----------|------------------------|
| **`foundation/`** | Phase 1: `consts`, `math`, `function_list`, `profiler` |
| **`numeric/`** | Phases 3–4: `sparse_array`, `invert` (partial-DWT buffers + matrix/LUP helpers) |
| **`coders/`** | Phase 2: `bio`, `mqc`, `tgt` (bit I/O, MQ coder, tag trees) |

Add new “small shared” code in the closest fit; avoid a catch-all folder name.

---

# Phase 1 — finish the tiny foundational utilities first

## 1.1 `math.rs` — **KEEP**

This is already close to final form: small inline helpers, saturating add/sub, ceildiv/floorlog2, clamps. 

Action:

* keep
* optionally rename some functions to cleaner Rust names internally later
* do not major-refactor unless there is duplication elsewhere
* add tests for edge cases if missing

Priority: **low effort, low risk, leave mostly alone**

## 1.2 `function_list.rs` — **KEEP**

This is just a small generic procedure list wrapper used for staged execution. 

Action:

* keep
* maybe rename `ProcedureList` to something like `WorkList` or `PhaseList` only if it improves clarity
* no architectural work needed

Priority: **done unless style cleanup desired**

## 1.3 `profiler.rs` — **KEEP**

This is already clean and feature-gated. 

Action:

* keep
* maybe add a few more sections later if helpful
* no urgent refactor

Priority: **done**

---

# Phase 2 — support coders used by T2/T1

## 2.1 `bio.rs` — **REPLACE INTERNALS, KEEP MODULE**

This should become the canonical safe bit-IO layer. Right now it is still a raw-pointer state machine. 

Action:

* replace `opj_bio_t`-style internal use with:

  * `BioReader<'a>`
  * `BioWriter<'a>`
* move raw-pointer create/init/destroy semantics out of normal internal paths
* keep exact stuffing/flush semantics
* convert T2/TGT callers to use safe wrappers
* leave temporary adapters only if needed during transition

End-state:

* module stays
* raw C-like surface disappears internally

Priority: **high**

## 2.2 `tgt.rs` — **REPLACE INTERNALS, KEEP MODULE**

TGT is the tag-tree partner to BIO. It is still pointer-heavy and C-shaped. 

Action:

* replace raw node allocation with `Vec<TagTreeNode>`
* make `TagTree::new()` return owned tree
* make encode/decode work with `BioReader` / `BioWriter`
* remove `memset`-style initialization
* no public raw tree pointers in internal code

End-state:

* small owned internal subsystem

Priority: **high**, alongside `bio.rs`

## 2.3 `mqc.rs` — **KEEP, MODERNIZE CAREFULLY**

This is still a hot-path arithmetic coder with pointer-backed byte buffer state. It is more like `t1`/`ht_dec` than like config code. 

Action:

* do **not** rewrite recklessly
* keep the state tables exactly
* introduce safer byte-buffer access wrappers around `bp/start/end`
* reduce unsafe scope
* keep scalar logic faithful
* maybe later expose:

  * `MqEncoder`
  * `MqDecoder`
* preserve `backup_extra` / `restore_extra` semantics exactly

End-state:

* module stays
* unsafe reduced but not necessarily zero immediately

Priority: **medium-high**, after `bio`/`tgt`

---

# Phase 3 — image, stream, and container substrate

## 3.1 `image.rs` — **KEEP AND STRENGTHEN**

This is already one of the best files in the crate: `Vec<i32>`-backed component storage, safe data accessors, allocation helpers. 

Action:

* make this the ownership center for image/component data
* add or finish:

  * `comps()`
  * `comps_mut()`
  * safe component slice APIs
* move remaining raw image-comp access in other modules onto these APIs
* keep pointer adaptation only at outer compatibility boundary

End-state:

* core internal image model
* other modules stop poking raw image component pointers directly

Priority: **very high**

## 3.2 `stream.rs` — **KEEP, SPLIT LOGIC**

This is the correct long-term direction because it already uses `Read + Seek` / `Write + Seek`, but it still contains C-callback bridging in `CustomStream`. 

Action:

* split mentally or physically into:

  * Rust-native stream layer
  * callback compatibility adapter
* make Rust-native stream path the standard internal path
* keep `CustomStream` only for compatibility scenarios
* remove direct dependence on callback fields from the core codec logic

End-state:

* `Stream` is Rust-first
* callback bridging is quarantined inside `stream.rs`

Priority: **high**

## 3.3 `cio.rs` — **SHRINK**

This is already partly modernized with slice-based BE reads/writes. 

Action:

* keep only tiny endian/buffer helpers
* remove out-parameter style where still present
* maybe merge into a `bytes` helper module later
* do not let it grow

End-state:

* tiny utility file

Priority: **medium**

## 3.4 `jp2.rs` — **KEEP**

This is already a real Rust subsystem with `Jp2BoxHeader`, `Read/Write`, typed box handling, and Vec-backed JP2 component metadata. 

Action:

* keep
* continue cleaning internals toward `Result` instead of `OPJ_BOOL`
* keep box parsing/writing separated from J2K codestream state application
* maybe split by box family later if needed

End-state:

* stable container layer over cleaned J2K internals

Priority: **medium-high**

## 3.5 `sparse_array.rs` — **KEEP**

This is already Rust-native and basically fine. 

Action:

* keep
* maybe add tests
* only touch where DWT partial decode needs API adjustment

End-state:

* small utility module

Priority: **low**

---

# Phase 4 — kernel/support math modules

## 4.1 `mct.rs` — **KEEP**

This is a real kernel module, similar to a smaller DWT. It has fixed-point helpers and transform/norm logic. 

Action:

* keep integer and float paths explicit
* move toward slice-based transform kernels
* reduce raw pointer public/internal surface
* benchmark later if SIMD/intrinsics matter

End-state:

* clean internal math backend

Priority: **medium-high**, after DWT if not already cleaned

## 4.2 `invert.rs` — **KEEP**

This is matrix inversion / LUP logic and is already fairly Rusty with slices and `SmallVec`. 

Action:

* keep
* maybe rename functions more idiomatically later
* add tests if missing
* no large architectural work needed

End-state:

* small math helper subsystem

Priority: **low-medium**

---

# Phase 5 — internal typed models and codec façade

## 5.1 `types.rs` — **REPLACE INTERNALS, KEEP CONCEPT**

This should survive, but not in its current C-mirror-heavy form. Right now it still carries raw pointer fields like `cp_comment`, `cp_matrice`, `mct_data` and big copied C blobs. 

Action:

* keep the idea of an internal typed-model module
* replace fields with Rust-owned types:

  * `Option<String>`
  * `Option<Vec<i32>>`
  * typed MCT spec enums/structs
* make `from_c()` / `to_c()` adapters secondary, not primary
* move true compatibility mirrors out

End-state:

* canonical internal Rust-native config/state types

Priority: **high**

## 5.2 `codec.rs` — **KEEP, REFOCUS**

This is important. It already wraps J2K and JP2 into a `Codec` enum-style façade and owns the event manager. 

Action:

* keep
* make this the main internal session façade
* stop thinking of it as “C API object”
* let it forward to cleaned J2K/JP2 internals
* gradually return richer Rust results internally rather than just `OPJ_BOOL`
* use it as the bridge between `encode.rs` / future decode façade and core codec engines

End-state:

* real internal codec/session layer

Priority: **high**

## 5.3 `event.rs` — **KEEP**

This is already mostly fine: typed event manager, handlers, message writing macro. 

Action:

* keep
* maybe eventually make higher-level Rust paths use structured errors more and `event_msg!` less internally
* leave compatibility callback support here

End-state:

* compatibility logging/event layer

Priority: **medium**

---

# Phase 6 — public Rust API promotion

## 6.1 `encode.rs` — **KEEP AND PROMOTE**

This is already the right future direction: `EncodeQuality`, `EncodePreset`, `Rgb8EncodeSettings`, high-level encoding helpers. 

Action:

* keep
* expand as the safe public encoder API
* make it call `codec.rs` / internal Rust-native session APIs, not `openjpeg.rs`
* add decode-side equivalent later if desired

End-state:

* one of the main user-facing modules

Priority: **high**, but after core cleanup is stable

## 6.2 `lib.rs` — **SHRINK / REORGANIZE**

Only do this after the internal cleanup lands.

Action:

* default exports should be safe Rust API:

  * `Codec`
  * `Stream`
  * image types
  * safe encode/decode helpers
* stop publicly re-exporting everything from `c_api_types` by default
* move compatibility surface under `ffi` or feature-gated module

End-state:

* Rust-first crate root

Priority: **last major public-facing cleanup**

---

# Phase 7 — compatibility quarantine

## 7.1 `openjpeg.rs` — **QUARANTINE**

This is the giant `#[no_mangle]` C API façade. It should not disappear instantly, but it should stop being part of the mental model of the crate. 

Action:

* quarantine as compatibility-only
* stop letting other internal modules depend on it
* make it call into:

  * `codec.rs`
  * `stream.rs`
  * `image.rs`
  * internal Rust-native config/session types
* eventually move under feature flag or `ffi` module

End-state:

* optional compatibility shell

Priority: **late**

## 7.2 `c_api_types.rs` — **QUARANTINE, THEN OBSOLETE INTERNALLY**

This is the giant C type mirror and alias catalog. 

Action:

* stop using it as the default public vocabulary
* keep it only for compatibility layer and FFI translation
* move internal modules to ordinary Rust primitives and internal enums where practical
* sever its dependency on `malloc`

End-state:

* compatibility-only type mirror

Priority: **late**

## 7.3 `malloc.rs` — **DELETE OR REDUCE TO TINY PRIVATE HELPER**

Yes, this should become obsolete for normal internal design. 

Action:

* remove generic malloc/calloc/realloc/free callsites by moving ownership into:

  * `Vec`
  * `Box`
  * `Box<[T]>`
  * `Option<Vec<_>>`
* if aligned allocation is still truly needed for a hotpath, move a tiny helper near that hotpath instead of keeping a general `malloc.rs`
* stop importing it broadly

End-state:

* either deleted
* or replaced by tiny private aligned-scratch helper only

Priority: **very late**, after callsites are gone

---

# Strict ordered execution list

Here is the exact order I would use:

## Step 1

`math.rs` — keep, minimal cleanup only. 

## Step 2

`function_list.rs` — keep, no major work. 

## Step 3

`profiler.rs` — keep, done unless tiny additions needed. 

## Step 4

`bio.rs` — replace internals with safe reader/writer wrappers. 

## Step 5

`tgt.rs` — replace internals with owned `Vec`-backed tag tree using new BIO wrappers. 

## Step 6

`mqc.rs` — modernize carefully, reduce unsafe scope, keep algorithm/state tables exact. 

## Step 7

`image.rs` — strengthen component/image ownership APIs and remove remaining raw component access in callers. 

## Step 8

`stream.rs` — split Rust-native stream path from callback compatibility path; standardize internals on the Rust-native path. 

## Step 9

`cio.rs` — shrink to tiny byte helpers only. 

## Step 10

`jp2.rs` — keep and continue cleanup toward typed `Result`-based container logic. 

## Step 11

`sparse_array.rs` — keep; adjust only as needed for DWT partial path. 

## Step 12

`invert.rs` — keep; light cleanup/tests only. 

## Step 13

`mct.rs` — keep as a kernel module; continue slice-based cleanup. 

## Step 14

`types.rs` — replace internals with Rust-native owned config/state models. 

## Step 15

`codec.rs` — promote as the canonical internal session façade. 

## Step 16

`event.rs` — keep; minimal cleanup, continue using as compatibility logging shell. 

## Step 17

`encode.rs` — promote as safe public encoder façade over cleaned internals. 

## Step 18

`lib.rs` — reorganize exports so safe Rust API is first-class. 

## Step 19

`openjpeg.rs` — quarantine as compatibility-only FFI shell. 

## Step 20

`c_api_types.rs` — quarantine as compatibility-only type mirror. 

## Step 21

`malloc.rs` — delete or reduce to tiny private aligned helper after callsites are gone. 

---

# Final labels, one line each

* `bio.rs` — **KEEP, REPLACE INTERNALS**
* `c_api_types.rs` — **QUARANTINE**
* `cio.rs` — **SHRINK**
* `codec.rs` — **KEEP, PROMOTE**
* `consts.rs` — **KEEP**
* `encode.rs` — **KEEP, PROMOTE**
* `event.rs` — **KEEP**
* `function_list.rs` — **KEEP**
* `image.rs` — **KEEP, STRENGTHEN**
* `invert.rs` — **KEEP**
* `jp2.rs` — **KEEP**
* `lib.rs` — **SHRINK / REORGANIZE**
* `malloc.rs` — **DELETE OR REDUCE**
* `mct.rs` — **KEEP**
* `mqc.rs` — **KEEP, MODERNIZE CAREFULLY**
* `openjpeg.rs` — **QUARANTINE**
* `profiler.rs` — **KEEP**
* `sparse_array.rs` — **KEEP**
* `stream.rs` — **KEEP, SPLIT LOGIC**
* `tgt.rs` — **KEEP, REPLACE INTERNALS**
* `types.rs` — **REPLACE INTERNALS, KEEP CONCEPT**
* `math.rs` — **KEEP**

The core pattern is:

**keep real subsystems, promote Rust-first facades, and quarantine everything that only exists to imitate the old C API.**
