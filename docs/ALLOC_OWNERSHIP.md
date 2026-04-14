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

## Anti-patterns

- **Rust allocator → C free**: e.g. `CString::into_raw` then `opj_free` on the pointer — **UB / heap corruption**.
- **C alloc → Rust dealloc**: e.g. `opj_malloc` then `Vec::from_raw_parts` drop — wrong unless layout matches exactly and you use a matching deallocator.
- **Shallow `Copy` of structs holding `*mut`**: duplicates ownership; use `Clone` with explicit deep-copy semantics where needed.

## When changing code

After any change to allocation or `Drop`/`destroy` paths, run the gates in `docs/TEST_GATES.md`.
