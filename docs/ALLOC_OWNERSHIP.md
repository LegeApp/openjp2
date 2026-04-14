# Allocator and ownership rules (openjp2)

These invariants prevent heap corruption and double-free bugs when mixing Rust and C-style allocation.

## Paired allocators

| Allocate with | Free with |
|---------------|-----------|
| `opj_malloc` / `opj_calloc` / `opj_realloc` | `opj_free` |
| `opj_aligned_malloc` / `opj_aligned_32_malloc` | `opj_aligned_free` |
| `Box::into_raw` | `Box::from_raw` (or let `Box` drop) |
| `CString::into_raw` | Only if consumed by Rust `CString::from_raw` — **never** pass to `opj_free` |

### In-tree migration: `opj_cp.comment`

`opj_cp.comment` is now **`Option<CString>`** (see `types.rs`). The encoder setup copies `opj_cparameters_t::cp_comment` into that `CString`; teardown clears it with `= None` (no `opj_free`). The COM marker writer uses `CString::as_ptr()` / `as_bytes().len()` (same as `strlen` + non-NUL payload bytes).

### In-tree migration: `opj_cp.tcps`

`opj_cp.tcps` is **`Vec<opj_tcp>`** (one element per tile, `tw * th`). Encoder and decoder SIZ setup fill the vector instead of `opj_calloc(n, sizeof(opj_tcp))`. `opj_j2k_cp_destroy` runs `opj_j2k_tcp_destroy` on each tile, then `tcps.clear()` (no single `opj_free` of the tile array). `opj_tcp` has **`Default`** (`zeroed`, matching prior calloc). Raw-pointer call sites use **`&mut (&mut (*cp).tcps)[i]`** where needed for Rust 2024 `dangerous_implicit_autorefs` on `*mut opj_cp_t` paths; `*const opj_cp_t` in `pi` uses a cast to `*mut` for the same pattern.

### In-tree migration: `opj_tcp.tccps`

`opj_tcp.tccps` is **`Vec<opj_tccp>`** (one element per image component). Decoder/encoder paths allocate with `opj_tccp::default()` / `collect()` instead of `opj_calloc(numcomps, sizeof(opj_tccp))`. `opj_j2k_tcp_destroy` clears the vector (`tccps.clear()`); no `opj_free(tccps)` slab. Indexing through raw `*mut opj_tcp_t` uses **`(&(*tcp).tccps)[i]`** (read) or **`(&mut (*tcp).tccps)[i]`** (mut) / **`tccps.as_mut_ptr()`** when stepping like the old pointer chain.

### In-tree migration: PPM/PPT marker tables and merged buffers

- **`opj_tcp.ppt_markers`**: now **`Vec<opj_ppx>`** (previously `*mut opj_ppx` + count). `m_data` pointers are still `opj_malloc` until merged or cleared.
- **`opj_tcp.ppt_buffer`**: now **`Vec<u8>`** (owned). `ppt_data` is a raw pointer **into** that vec when present.
- **`opj_cp.ppm_markers`**: now **`Vec<opj_ppx>`** (previously `*mut opj_ppx` + count). `m_data` pointers are still `opj_malloc` until merged or cleared.
- **`opj_cp.ppm_buffer`**: now **`Vec<u8>`** (owned). `ppm_data` is a raw pointer **into** that vec when present.

### In-tree migration: MCT matrices/records slabs

Custom MCT (when `opj_tcp.mct == 2`) used to allocate/frees several pointer-backed slabs from `opj_malloc`/`opj_realloc`. These are now owned:

- **`opj_tcp.mct_norms`**: **`Vec<f64>`** (previously `*mut OPJ_FLOAT64`)
- **`opj_tcp.m_mct_decoding_matrix`**: **`Vec<f32>`** (previously `*mut OPJ_FLOAT32`)
- **`opj_tcp.m_mct_coding_matrix`**: **`Vec<f32>`** (previously `*mut OPJ_FLOAT32`)
- **`opj_tcp.m_mct_records`**: **`Vec<opj_mct_data_t>`** (previously `*mut opj_mct_data_t`)
- **`opj_tcp.m_mcc_records`**: **`Vec<opj_simple_mcc_decorrelation_data_t>`** (previously `*mut ...`)

Important: MCC records store pointers (`m_decorrelation_array` / `m_offset_array`) that may point *into* `m_mct_records`. Any resize that relocates `m_mct_records` must update those pointers.

Important: a `Vec` **cannot** be created with `calloc` / zeroed memory. If a struct containing `Vec` is still allocated by C-style APIs (`opj_calloc`), it must be immediately repaired with `ptr::write(&mut field, Vec::new())` before any use.

## Anti-patterns

- **Rust allocator → C free**: e.g. `CString::into_raw` then `opj_free` on the pointer — **UB / heap corruption**.
- **C alloc → Rust dealloc**: e.g. `opj_malloc` then `Vec::from_raw_parts` drop — wrong unless layout matches exactly and you use a matching deallocator.
- **Shallow `Copy` of structs holding `*mut`**: duplicates ownership; use `Clone` with explicit deep-copy semantics where needed.

## When changing code

After any change to allocation or `Drop`/`destroy` paths, run the gates in `docs/TEST_GATES.md`.
