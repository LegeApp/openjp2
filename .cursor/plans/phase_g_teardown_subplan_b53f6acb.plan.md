---
name: Phase G teardown subplan
overview: Reduce teardown risk by aggressively eliminating manual free loops and raw owning pointers, starting with `opj_j2k` and its owned buffers, then tightening C-API/Codec/Stream/Image interactions so repeated in-process encode/decode has deterministic, allocator-consistent drops.
todos:
  - id: inventory-owners
    content: Inventory all owning raw pointers in `opj_j2k`, encoder/decoder structs, and codestream index; decide owned Rust replacements.
    status: completed
  - id: codec-read-header-fix
    content: Make `Codec::read_header()` destroy returned image on failure to avoid leaks/ambiguous ownership.
    status: completed
  - id: decoder-buffers-owned
    content: Migrate decoder-owned buffers (`default_tcp`, `header_data`, `comps_indices_to_decode`) to `Option<Box<_>>`/`Vec<_>` and update all call sites.
    status: completed
  - id: encoder-buffers-owned
    content: Migrate encoder-owned buffers (`encoded_tile_data`, `header_tile_data`, `tlm_sot_offsets_*`) to owned `Vec<u8>` and update call sites.
    status: completed
  - id: tcp-tiledata-owned
    content: Convert `opj_tcp.m_data` to owned buffer; remove `opj_j2k_tcp_data_destroy` usage.
    status: completed
  - id: cstr-index-owned
    content: Migrate `cstr_index` ownership away from raw pointers; eliminate `j2k_destroy_cstr_index` free-walk.
    status: completed
  - id: simplify-drop
    content: Delete or neuter `opj_j2k_cp_destroy`/`opj_j2k_tcp_destroy` and shrink `Drop for opj_j2k` accordingly.
    status: completed
  - id: c-api-nullchecks
    content: Replace `|` with `||` in `src/openjpeg.rs` null checks and audit stream teardown interactions.
    status: completed
isProject: false
---

# Phase G: Teardown/Drop hardening

## Goal
Make teardown **boring and safe**: remove “owning raw pointers + `opj_free` in Drop” patterns that can cause heap corruption in long-lived processes, while keeping the current API working and keeping the existing test gates green after each step.

## Current teardown hotspots (from code)
- `opj_j2k` has a large manual `Drop` that conditionally frees many raw pointers and calls destroy helpers.

```8666:8773:src/j2k/mod.rs
impl Drop for opj_j2k {
  fn drop(&mut self) {
    unsafe {
      // decoder: default_tcp (malloc + tcp_destroy + opj_free), header_data (opj_free), comps_indices (opj_free)
      // encoder: encoded_tile_data (opj_free), tlm_sot_offsets_buffer (opj_free), header_tile_data (opj_free)
      opj_j2k_cp_destroy(&mut self.m_cp);
      self.m_cp = opj_cp::default();
      j2k_destroy_cstr_index(self.cstr_index);
      opj_image_destroy(self.m_private_image);
      opj_image_destroy(self.m_output_image);
    }
  }
}
```

- `opj_image` still owns component arrays and ICC profile via C allocations and frees them in `Drop`.

```524:676:src/image.rs
impl Drop for opj_image {
  fn drop(&mut self) {
    self.clear_comps();
    self.clear_icc_profile();
  }
}
```

- `Codec::read_header()` currently converts a returned `*mut opj_image_t` to `Box<opj_image>` **even if the underlying call reports failure**, which can leak (or at least make ownership ambiguous) on error.

```225:255:src/codec.rs
pub fn read_header(&mut self, mut p_stream: &mut Stream) -> Option<Box<opj_image>> {
  // ...
  let res = match dec { /* calls into j2k/jp2 */ };
  let image = if image.is_null() { None } else { Some(unsafe { Box::from_raw(image) }) };
  if res == 1 { image } else { None }
}
```

- C-API entrypoints frequently use `|` instead of `||` in null checks (eager evaluation). Not a teardown bug, but it’s a sharp edge in error paths.

```155:163:src/openjpeg.rs
if p_codec.is_null() | p_stream.is_null() | p_image.is_null() {
  return 0i32;
}
```

## Approach (aggressive but staged)
We’ll eliminate manual frees by converting each “owning raw pointer field” to an owned Rust type (`Option<Box<T>>`, `Vec<u8>`, `Option<Vec<T>>`, etc.), *then* simplifying `Drop` and finally deleting the destroy helpers that are no longer needed.

### Stage 0: Inventory + invariants (no code changes yet)
- Enumerate all fields inside:
  - `opj_j2k` (`src/types.rs`): `m_private_image`, `m_output_image`, `cstr_index`, decoder/encoder-specific buffers.
  - `opj_j2k_dec_t` and `opj_j2k_enc_t` (`src/types.rs`): which fields are true owners vs borrowed.
  - `opj_cp`/`opj_tcp`: confirm remaining `*mut` fields that represent ownership (e.g. `opj_tcp.m_data`, `cp.m_specific_param.m_enc.m_matrice`).
- Decide replacement ownership types per field, preferring:
  - raw byte buffers: `Vec<u8>`
  - nullable owned objects: `Option<Box<T>>`
  - arrays: `Vec<T>`

### Stage 1: Make `Codec::read_header()` error-safe
- Ensure failure paths don’t leak or leave partially-owned images.
- If `res != 1` and an image pointer is returned, destroy it before returning `None`.

### Stage 2: Convert decoder-owned buffers to owned Rust fields
Targets (decoder side):
- `m_default_tcp: *mut opj_tcp_t` → `Option<Box<opj_tcp>>`
- `m_header_data: *mut OPJ_BYTE` + `m_header_data_size` → `Vec<u8>`
- `m_comps_indices_to_decode: *mut OPJ_UINT32` + `m_numcomps_to_decode` → `Vec<u32>`

Update call sites in `src/j2k/mod.rs` that currently allocate/free these buffers to use owned containers.

### Stage 3: Convert encoder-owned buffers to owned Rust fields
Targets (encoder side):
- `m_encoded_tile_data: *mut OPJ_BYTE` + `m_encoded_tile_size` → `Vec<u8>`
- `m_header_tile_data: *mut OPJ_BYTE` + `m_header_tile_data_size` → `Vec<u8>`
- `m_tlm_sot_offsets_buffer/current: *mut OPJ_BYTE` → represent as `(Vec<u8>, usize_cursor)` or rebuild cursor pointers from vec each time.

### Stage 4: Convert `opj_tcp.m_data` to owned bytes
- `opj_tcp.m_data: *mut OPJ_BYTE` + `m_data_size` → `Vec<u8>`
- Update `opj_j2k_tcp_data_destroy()` and any callers to become unnecessary.

### Stage 5: Convert `cstr_index` to owned (or boxed) structures
- `cstr_index: *mut opj_codestream_index_t` and the `j2k_destroy_cstr_index()` free-walk are classic teardown risk.
- Convert to `Option<Box<opj_codestream_index_t>>` first (still with internal raw pointers), then progressively migrate the inner arrays (`marker`, `tile_index`, and each tile’s `packet_index`/`tp_index`/`marker`) to `Vec`.
- After inner migration, delete `j2k_destroy_cstr_index()`.

### Stage 6: Simplify / remove destroy helpers
As ownership migrates:
- Make `opj_j2k_cp_destroy()` and `opj_j2k_tcp_destroy()` either no-ops or delete them entirely.
- Reduce `Drop for opj_j2k` to compiler drop (or a minimal drop that only handles true FFI-owned leftovers).

### Stage 7: Stream + C-API hardening relevant to teardown
- Audit `Stream` callbacks and any Drop/free-user-data interactions to ensure no double-free with embedded usage.
- Replace eager-eval `|` null checks with `||` in `src/openjpeg.rs` and other C-API entrypoints (safer error paths).

## Test plan (run after each stage)
Use the gates in `docs/TEST_GATES.md`:
- `cargo test -q`
- `cargo test -q --test repeat_encode`
- `cargo test -q --test roundtrip`

## Files likely to change
- `src/types.rs` (field type migrations)
- `src/j2k/mod.rs` (alloc/realloc logic updated to Vec/Box)
- `src/codec.rs` (fix `read_header()` failure cleanup)
- `src/openjpeg.rs` (null-check `||` fixes)
- Potentially `src/image.rs` and `src/stream.rs` if teardown ordering reveals issues
