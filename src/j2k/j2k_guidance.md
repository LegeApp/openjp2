Good. Splitting `j2k.rs` first was the right move.

That matters because the real problem with the old file was not just “too much code,” but that it mixed **five different kinds of work** into one place:

* codec/session lifecycle
* parameter conversion and validation
* codestream state machine
* marker I/O
* indexing / bookkeeping / tile orchestration

Your new split already reflects that separation:

* `mod.rs` as composition/re-export layer 
* `j2k_codec.rs` for codec/session entrypoints and setup
* `j2k_decode.rs` for decode pipeline/state-machine setup 
* `j2k_encode.rs` for encode-side presets and setup helpers 
* `j2k_convert.rs` for low-level conversions and byte helpers
* `markers.rs` for marker read/write logic and codestream structure work
* `index.rs` for codestream index ownership/cloning/build helpers
* `j2k_types.rs` for strong enums/state and type cleanup 
* `params.rs` for coding-style and progression helpers

That is the same kind of improvement you got in `t1`: once the shape is right, individual functions can become idiomatic instead of merely “translated.”

## The philosophical overview

For `j2k`, the correct philosophy is slightly different from `t1`.

In `t1`, the center of gravity was the **hot kernel**.
In `j2k`, the center of gravity is the **state model**.

So the main rule is:

**Do not refactor J2K as “thousands of functions.” Refactor it as a set of layers with strict responsibilities.**

Those layers should be:

1. **Public codec/session layer**
   Create encoder/decoder sessions, own images/state, expose safe operations.

2. **Typed configuration layer**
   Convert public options into internal coding parameters.

3. **Codestream control layer**
   Manage main-header / tile-part / data-phase state transitions.

4. **Marker I/O layer**
   Read/write one marker at a time with typed payloads.

5. **Tile orchestration layer**
   Hand off to TCD/T2/T1/DWT/MCT without owning their internal logic.

6. **Index/bookkeeping layer**
   Maintain codestream index as owned Rust data, not borrowed raw arrays.

That is how you prevent the file from slowly collapsing back into another monolith.

## The most important architectural principle

The big J2K mistake to avoid is letting the `opj_j2k` struct remain a semi-C blob that everything pokes at.

Right now it is already improving. `opj_j2k` has:

* `m_private_image: Option<Box<...>>`
* `m_output_image: Option<Box<...>>`
* `cstr_index: Option<Box<OwnedCodestreamIndex>>`
* owned `m_cp`
* owned `m_tcd`

That is excellent direction.

The next step is to keep pushing toward:

* `J2kCodec`
* `J2kEncoderState`
* `J2kDecoderState`
* `CodingParams`
* `TileCodingParams`
* `TileComponentCodingParams`

with the old `opj_*` naming retained only if you want minimal churn.

The real goal is:

**one owner, one responsibility, one mutation boundary.**

---

# File-by-file refactor guidance

## 1. `mod.rs`

Current role: wiring and re-exports. 

### Keep

* module declarations
* minimal `pub(crate) use` re-exports for internal ergonomics

### Refactor toward

Make `mod.rs` almost boring.

It should contain:

* module declarations
* a few canonical re-exports
* shared crate imports only if truly common
* maybe a small internal prelude

### Avoid

* logic
* helper functions
* type definitions that belong elsewhere
* giant `use super::*` dependency leakage if you can replace it gradually

### Best end-state

`mod.rs` should be a composition file, not a code file.

---

## 2. `j2k_types.rs`

This should become the **type spine** of the subsystem.

You already have nice beginnings:

* `J2KState` bitflags
* `MCTElementType`
* `ProgressionStep`
* `ProgressionOrder` 

### This file should own

* state enums
* progression order enums
* marker categories
* typed mode enums
* typed decode/encode phase enums
* typed result structs for parsed marker payloads

### Function-by-function guidance

#### `MCTElementType::{new,size,read_to_float,read_to_int32,write_from_float}`

These are already moving in the right direction. 

Rewrite further as:

* `TryFrom<u32>` for parsing
* `size_bytes() -> usize`
* slice-based conversion APIs instead of raw pointers

For example, replace:

* `read_to_float(*const c_void, *mut c_void, count)`

with:

* `read_to_f32_slice(src: &[u8], dst: &mut [f32]) -> Result<()>`

This is a very high-value change because it drains unsafe out of downstream marker code.

#### `ProgressionOrder`

Very good candidate for a full Rust rewrite.

Instead of:

* `from_c_enum(...)`
* `get_order() -> &[ProgressionStep]`

prefer:

* `TryFrom<OPJ_PROG_ORDER>`
* `steps() -> [ProgressionStep; 4]`

This turns progression handling into something exhaustively matchable everywhere.

### High-level recommendation

Push as much “magic number / enum decoding” into `j2k_types.rs` as possible.
This file should become the place where unsafe C-ish constants go to die.

---

## 3. `j2k_codec.rs`

This should be the **session and entrypoint layer**.

Right now it contains:

* setup decoder
* strict mode
* thread setting stub
* create compress / decompress
* top-level decode entrypoint
* `opj_j2k::new` constructor

This is one of the most important files.

### How to refactor it philosophically

This file should not know marker byte layouts.
It should not know packet iteration details.
It should not know tile coding internals.

It should only know:

* how to construct a codec/session
* how to prepare it
* how to dispatch encode/decode phases
* how to own resources correctly

### Function-by-function guidance

#### `opj_j2k::new`

Keep as the canonical constructor, but make it the only place that decides:

* encoder vs decoder state variant
* defaults
* owned substructures
* empty buffers

This is already much healthier than before because it avoids invalid zeroed unions and gives encoder/decoder distinct owned defaults. 

Long-term, rename to something like:

* `J2kCodec::new_encoder()`
* `J2kCodec::new_decoder()`

#### `opj_j2k_create_decompress`

This should become a thin convenience constructor.

Right now it still does several decoder-specific initializations inline:

* strict mode
* default tcp
* header buffer sizing
* cstr index creation 

Refactor into:

* `DecoderState::new()`
* `CodestreamIndex::new()`
* `J2kCodec::new_decoder()`

Then this function becomes almost trivial.

#### `opj_j2k_create_compress`

Same idea. It currently seeds header buffer size and encoder state. 

Move those details into `EncoderState::new()`.

#### `opj_j2k_setup_decoder`

Current behavior is straightforward parameter copying. 

Rewrite as:

* a typed `DecoderOptions` conversion step
* no direct mutation from raw legacy parameter blob if possible

This function should become a pure-ish translation from external decoder options into internal state.

#### `opj_j2k_decoder_set_strict_mode`

Good candidate to become a simple method:

* `decoder.set_strict(bool)`

Tiny, easy cleanup.

#### `opj_j2k_set_threads`

Stub now. 

Do not grow this file around parallelism yet. Keep it as a future policy hook only after tile/codeblock ownership is cleaned up.

#### `opj_j2k_decode`

This is one of the major orchestration functions. 

Refactor it into:

* precondition normalization
* decode pipeline dispatch
* postcondition/finalization

Prefer:

* a few short helper methods
* one clear “decode this codestream into this image” flow

Do not let it accumulate marker parsing logic.

### Best end-state

`j2k_codec.rs` should read like a clean session API, not like an implementation landfill.

---

## 4. `j2k_decode.rs`

This should be the **decoder control-state machine** file.

Right now it contains:

* procedure-list setup
* validation hooks
* header reading procedure
* MCT validation
* main header scanning loop 

### Philosophical role

This file should own **decode control flow**, not marker payload semantics.

So:

* header loop stays here
* state transitions stay here
* procedural pipeline assembly stays here
* actual `read_siz`, `read_cod`, `read_qcd`, etc. stay in `markers.rs`

### Function-by-function guidance

#### `opj_j2k_setup_header_reading`

Currently appends procedure callbacks to a list. 

This pattern is very C-ish, but it is not necessarily bad if kept internal.

Long-term, prefer:

* a typed list of phases
* or direct explicit function calls if extensibility is no longer a design goal

If you keep the procedure list, give it a stronger Rust type:

* `Vec<DecodePhaseFn>`
* maybe `enum DecodePhase`

#### `opj_j2k_setup_decoding_validation`

Same story. Fine internally, but you can make the phase pipeline more explicit and typed.

#### `opj_j2k_mct_validation`

This is a good candidate for refactoring out of raw pointer style and into typed iteration over owned tiles and component parameters. It currently walks tiles and checks MCT constraints against rsiz and qmfbid. 

Ideal rewrite:

* iterate over `cp.tcps.iter()`
* iterate over `tcp.tccps.iter()`
* return `Result<()>` or `bool` with diagnostics

This kind of validation code should become very Rusty very quickly because it is mostly logic, not hot-path byte processing.

#### `opj_j2k_decoding_validation`

Tiny and easy. It should eventually become:

* `fn validate_decoder_state(codec: &J2kCodec) -> Result<()>`

The current `l_is_valid &= ...` style is old-C carryover. 
Prefer clear early-return validation.

#### `opj_j2k_read_header_procedure`

This is the key decode control function.

Current shape:

* set state
* read SOC
* read next marker
* loop until SOT
* validate marker/state
* read marker size
* dispatch to handler 

This should stay in this file, but be rewritten into a much cleaner structure:

* `read_main_header()`

  * `expect_soc()`
  * loop:

    * `read_next_marker_id()`
    * `if marker == SOT { break }`
    * `validate_marker_position(marker, state)?`
    * `read_marker_segment(marker)?`
    * `dispatch_main_header_marker(marker, payload)?`

That is the right Rust decomposition.

### Best end-state

`j2k_decode.rs` should read like a codestream parser/state machine, not like a bucket of marker handlers.

---

## 5. `j2k_encode.rs`

This should be the **encode policy and setup** file.

Current visible content includes cinema-profile parameter adjustment and POC initialization. 

### Philosophical role

This file should decide:

* what encoding policies mean
* how presets constrain user settings
* how progression defaults are derived
* how encode setup normalizes parameters

It should not write markers directly unless the function is specifically an encode-control phase wrapper.

### Function-by-function guidance

#### `opj_j2k_initialise_4K_poc`

This is highly C-shaped now: raw pointer into `POC` array and manual indexing. 

Rewrite as:

* return a `Vec<PocEntry>` or fixed small array wrapper
* no pointer mutation
* no side effects on external param blobs

This is exactly the kind of function that becomes dramatically nicer in Rust.

#### `opj_j2k_set_cinema_parameters`

This is a policy-normalization function. It is a very good candidate for a strong rewrite.

Current behavior:

* mutates many fields in place
* emits warnings
* mixes profile policy, defaults, clamping, progression configuration, and bitrate derivation 

Split into:

* `apply_cinema_profile_constraints(...)`
* `clamp_resolution_count_for_profile(...)`
* `configure_cinema_precincts(...)`
* `configure_cinema_pocs(...)`
* `clamp_cinema_rate_limits(...)`

This should become a declarative normalization module, not one giant mutation function.

### Best end-state

`j2k_encode.rs` should mostly contain “policy shaping” code and encode-side setup scaffolding.

---

## 6. `j2k_convert.rs`

This should become the **pure conversion utility** file.

It already contains:

* local `memcpy` / `memmove`
* TLM update helper
* numeric conversion helpers from various element formats into float/int buffers 

This file is a prime candidate for strong modernization.

### Philosophical role

Everything here should become:

* pure-ish helpers
* slice-based conversion utilities
* no deep codec mutation except perhaps very small buffer bookkeeping helpers

### Function-by-function guidance

#### `memcpy` / `memmove`

These are transitional. 

Long-term goal:

* delete almost all callsites
* replace with `copy_from_slice`, `ptr::copy_nonoverlapping`, or `Vec::extend_from_slice`
* retain only tiny unsafe helpers where raw buffer interfaces are still unavoidable

#### `opj_j2k_update_tlm`

Reasonable helper, but it should eventually operate on a typed encoder header buffer writer rather than pointer arithmetic into mutable vec storage. 

Ideal shape:

* `fn push_tlm_entry(&mut self, tile_no: u32, tile_part_size: u32)`

#### `opj_j2k_read_int16_to_float`, `...int32...`, `...float32...`

These are exactly the kind of helpers that should move from raw `*const c_void`/`*mut c_void` to:

* `src: &[u8]`
* `dst: &mut [f32]`

Then make `MCTElementType` call those safe versions.

### Best end-state

This file should become almost entirely safe Rust.

---

## 7. `markers.rs`

This is the most sensitive file. It is where people often accidentally recreate the monolith.

Current responsibilities include:

* marker read/write functions
* progression checks
* tile part counts
* SOC/SIZ writer/reader
* TLM/PLT/PPT/PPM related functions
* SPCod/SPCoc compare/size/write helpers

### Philosophical role

This file should not be “everything marker-related in one bucket.”
It should become a collection of **typed marker codecs**.

The right mental model is:

* each marker = payload struct + read/write logic + validation
* orchestration stays in `j2k_decode.rs` / `j2k_codec.rs`
* low-level byte conversions stay in `j2k_convert.rs`

### How to split it conceptually

Even if you keep one file for now, organize it like submodules mentally:

* structural markers: `SOC`, `SOT`, `SOD`, `EOC`
* image/tile geometry markers: `SIZ`, `COD`, `COC`
* quantization markers: `QCD`, `QCC`
* progression/order markers: `POC`, `TLM`, `PLM`, `PLT`, `PPM`, `PPT`
* misc markers: `COM`, `CRG`

### Function-by-function guidance

#### `opj_j2k_check_poc_val`

This is a great early rewrite candidate. Current code is pointer-ish and allocates a packet bitmap manually. 

Rewrite as:

* a safe validation function over slices/owned poc entries
* explicit `Vec<u32>` or `Vec<bool>`
* helper functions for indexing

This is pure logic. It should become very idiomatic.

#### `opj_j2k_get_num_tp`

Also a good candidate. It already conceptually walks a progression order and multiplies dimensions. 

Rewrite using:

* `ProgressionOrder::steps()`
* typed `TileProgressionBounds`
* no raw pointer `cp: *mut opj_cp_t`

#### `opj_j2k_calculate_tp`

Same. Very suitable for a typed pass over tiles and pocs. 

#### `opj_j2k_write_soc` / `opj_j2k_read_soc`

These are small and should be among the first marker functions fully rewritten into typed reader/writer style. 

A nice pattern is:

* `fn write_soc(writer: &mut MarkerWriter) -> Result<()>`
* `fn read_soc(reader: &mut MarkerReader, state: &mut DecoderState, ...) -> Result<()>`

#### `opj_j2k_write_siz` / `opj_j2k_read_siz`

These are big but extremely important. 

I would rewrite them around a typed payload struct:

* `SizMarker`

with:

* `fn encode(&self, out: &mut Vec<u8>)`
* `fn decode(bytes: &[u8]) -> Result<SizMarker>`

Then separately:

* `apply_siz_to_codec(codec, siz)`
* `build_siz_from_codec(codec)`

This separation is crucial. It keeps byte parsing apart from session mutation.

#### `opj_j2k_merge_ppt`

This is already halfway improved because it uses owned `Vec<u8>` buffers.

This should be simplified further:

* sum sizes using iterators
* allocate once
* `extend_from_slice` marker data chunks
* clear source vectors

This is a very nice “easy win” cleanup.

#### `opj_j2k_write_tlm`

Another good candidate for typed writer abstraction. It currently manually sizes the buffer and writes fields.

Refactor into:

* build TLM payload entries first
* then serialize
* separate size computation from writing

#### `opj_j2k_write_plt_in_memory`

Same idea: typed packet-length payload builder, then serializer. 

#### `opj_j2k_get_SPCod_SPCoc_size`, `compare`, `write`

These belong together and should become methods or helpers around a typed `CodingStyleComponentParams` or `SpCodPayload`.

### Best end-state

`markers.rs` should be the home of typed marker payload codecs, not a grab-bag of everything left over.

---

## 8. `index.rs`

This file is already on a promising path because it has owned codestream index structures.

### Philosophical role

This file should own **index lifetime and cloning**, and nothing else.

It should not also become a random helper bucket.

### Function-by-function guidance

#### `opj_j2k_build_decoder` / `opj_j2k_build_encoder`

These are stubs right now. 

Honestly, these may not belong in `index.rs` conceptually. They sound more like codec/tcd build helpers. If they stay, rename or relocate them.

#### `opj_j2k_copy_default_tcp_and_create_tcd`

This is important but currently still heavily pointer-shaped. It copies default tcp into each tile tcp, clones MCT/MCC, then initializes TCD.

This should be one of your major refactor targets.

Ideal approach:

* factor out `clone_default_tcp_for_all_tiles(cp, image)`
* factor out `init_tcd_from_cp(codec)`
* remove pointer offset arithmetic
* use ordinary iteration over `tcps.iter_mut()`

This is the sort of function where Rust ownership actually helps a lot.

#### `j2k_get_cstr_index`

Current implementation clones internal owned index into a caller-owned raw-compatible structure. 

If you are dropping the C layer long-term, this function becomes unnecessary or becomes a simple deep clone:

* `fn codestream_index(&self) -> CodestreamIndex`

This is one of the biggest simplifications unlocked by dropping ABI compatibility.

#### `j2k_destroy_cstr_index`

Likewise, if the public Rust API returns an owned Rust index, this dies completely. 

### Best end-state

`index.rs` should end up very small, because most of its current complexity is legacy raw-pointer export/import scaffolding.

---

## 9. `params.rs`

This should be a **pure parameter helper** file.

Current visible functions:

* `opj_j2k_get_SPCod_SPCoc_size`
* `opj_j2k_compare_SPCod_SPCoc`
* `opj_j2k_write_SPCod_SPCoc`

### Philosophical role

This file should be about comparing/serializing coding parameter objects, not session state.

### Refactor guidance

Move toward:

* typed parameter structs
* equality/comparison implemented as ordinary Rust `PartialEq` where possible
* serializers returning byte counts and writing into slices/vecs safely

### Best end-state

A small utility file with little or no unsafe.

---

# Function categories and how to rewrite them

Now the important part: how to refactor functions consistently.

## Category A: tiny mutating state helpers

Examples:

* strict mode setter
* simple state transitions
* small size/count helpers

### Rewrite style

Turn into:

* methods on strongly typed structs
* early-return validation
* no raw pointer arguments
* no `mut` everywhere

These are easy wins.

---

## Category B: marker payload readers/writers

Examples:

* SOC/SIZ/TLM/PLT/PPT/SPCod logic

### Rewrite style

Always split into three pieces:

1. **payload struct**
2. **parse/serialize**
3. **apply/extract from codec/session**

This prevents the old C pattern where parsing bytes and mutating global codec state happen in one giant function.

---

## Category C: parameter normalization / presets

Examples:

* setup encoder
* cinema profile shaping
* progression setup

### Rewrite style

Turn big in-place mutation functions into:

* normalization pipeline
* typed warnings/errors
* smaller helper functions

This is especially important for `opj_j2k_setup_encoder`, which is currently still a large C-style validator/initializer. 

That function should eventually become one of the cleanest files in the subsystem, because it is conceptually just “turn user options into valid coding parameters.”

---

## Category D: orchestration/state-machine functions

Examples:

* read header procedure
* decode entrypoint
* create per-tile/default tcp state
* calculate tile parts

### Rewrite style

These should:

* call helpers
* maintain phase/state transitions
* avoid inline byte parsing
* avoid inline deep pointer walks

This is where the high-level Rust clarity really matters.

---

## Category E: legacy raw-export helpers

Examples:

* clone raw codestream index
* destroy raw cloned index

### Rewrite style

If you truly no longer need the C layer, delete them as soon as you can.
These helpers consume a lot of complexity budget for very little architectural value.

---

# The order I would refactor J2K from here

1. **Finish the owned type migration first**

   * `opj_cp.tcps` as `Vec`
   * `opj_tcp.tccps` as `Vec`
   * MCT/MCC/PPT/PPM/comment/image/index all fully owned
   * kill remaining fake-owned raw pointers
     This is the prerequisite for most idiomatic cleanup.

2. **Strengthen `j2k_types.rs`**

   * progression/state/type enums
   * typed payload structs
   * conversion APIs from raw bytes to typed values

3. **Refactor `j2k_codec.rs` into a real session API**

   * constructor cleanup
   * setup cleanup
   * decode/encode entrypoint cleanup

4. **Refactor `j2k_decode.rs` into a clear parser/state machine**

   * especially `read_header_procedure`

5. **Refactor `j2k_encode.rs` policy/preset code**

   * cinema, progression, preset shaping

6. **Refactor `markers.rs` marker by marker**

   * start with SOC, SIZ, POC/TP helpers, PPT merge, TLM, PLT
   * then bigger marker families

7. **Shrink `index.rs`**

   * remove raw-export scaffolding as soon as possible

8. **Then revisit cross-file ergonomics**

   * names
   * method placement
   * module boundaries
   * error types

---

# What to do function by function in practice

A practical rewrite loop for each function:

1. Ask: **what category is this function?**

   * state helper
   * marker codec
   * parameter normalization
   * orchestration
   * legacy export

2. Ask: **should this function even exist in the final design?**

   * many raw clone/destroy helpers will disappear

3. Ask: **what is its real input/output?**

   * not `*mut opj_j2k`, but maybe `&mut DecoderState`
   * not `*mut OPJ_BYTE + size`, but maybe `&[u8]`
   * not “returns bool,” but maybe `Result<T, J2kError>`

4. Rewrite around:

   * typed inputs
   * typed outputs
   * explicit ownership
   * narrow responsibility

5. Only then optimize.

That is the same winning pattern you just used in `t1`.

---

# The biggest anti-patterns to avoid

Do not let the new split keep these old habits:

* `use super::*` everywhere forever
* `unsafe` blocks that cover whole functions
* functions that both parse bytes and mutate codec state
* giant boolean accumulator validation
* raw pointer parameters used when slices or references are possible
* keeping raw-compatible clone/export helpers in the core design after deciding you want Rust-only

---

# My strongest file-specific recommendations

The three highest-value next targets are:

**1. `opj_j2k_setup_encoder`** in `j2k_codec.rs`
Because it is the heart of encode-side configuration and still very C-shaped. 

**2. `opj_j2k_read_header_procedure`** in `j2k_decode.rs`
Because it is the heart of decode-side codestream control flow. 

**3. `opj_j2k_copy_default_tcp_and_create_tcd`** in `index.rs`
Because it bridges owned codec state into tile machinery and is still pointer-heavy.

Those three functions are the “spine” of the subsystem. Once they become idiomatic, the rest of the module split will stop feeling like a deconstructed monolith and start feeling like real Rust architecture.

And the easiest early wins are:

* `opj_j2k_check_poc_val` 
* `opj_j2k_merge_ppt`
* `opj_j2k_write_soc` / `read_soc` 
* the conversion helpers in `j2k_convert.rs`

These are good morale boosters because they clean up fast and reinforce the architecture.

If you want, I’ll turn this into a **concrete per-file checklist** with “rewrite these exact functions first, then these, and here is the target signature for each one.”
