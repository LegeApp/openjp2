# Broken Branch Recovery: `broken/pre-dwt-refactor`

Reverted to `282a6b7` on 2026-04-16. The broken work is preserved on branch
`broken/pre-dwt-refactor` (HEAD at `93f530a`) for cherry-picking individual files.

## What Actually Happened

Commit `a00155f` ("j2k: remove 6 dead extern C declarations") **also rewrote j2k
data-transfer code** to call methods that didn't exist yet:

- `has_data()`, `data_mut_ptr()`, `take_data()`, `set_data_vec()`

These methods were never defined in `image.rs`. The commit was made with `--no-verify`,
skipping the build check. **Every commit after `a00155f` was uncompilable.**

33 commits over ~30 hours were made on top of broken code. No agent ever ran
`cargo check` or `cargo test`. The roundtrip test couldn't even compile, so the
"visual regression" we spent hours debugging was never a regression — the Vec
migration methods were written from scratch at `56483c6` to match calls that had
been dead code for 20+ commits.

### Timeline

| Commit | Status | Description |
|--------|--------|-------------|
| `282a6b7` | ✅ LAST GOOD | refactor(tier1): introduce Tier1Coder module layout and drop TLS |
| `a00155f` | ❌ BREAKS BUILD | j2k: remove 6 dead extern "C" declarations — **also rewrites data transfer to use nonexistent methods** |
| `a00155f`→`626b9ee` | ❌ 33 UNCOMPILABLE | j2k extraction, ht_dec phases, safe reader batches, tcd/tier1 splits |
| `56483c6` | ❌ COMPILES, BAD OUTPUT | Pre-DWT checkpoint — finally defines the missing methods (with Vec), but encoded output is wrong |
| `93f530a` | ❌ COMPILES, BAD OUTPUT | BIO migration + DWT/foundation/coders modularization |

### Root Cause of Undetected Breakage

1. Agents committed with `--no-verify` (skipping pre-commit build check)
2. No agent ran `cargo check` or `cargo test` between commits
3. Multiple agents were committing rapid-fire (timestamps within minutes of each other)
4. The test file `tests/roundtrip.rs` couldn't compile, so test failures were invisible

---

## What's Preserved at `282a6b7` (Current HEAD)

Already completed and working:
- ✅ Tier1 module split (`src/tier1/{sigpass,refpass,clnpass,t1_decode,t1_encode,flags}.rs`)
- ✅ Tier1 PassType/PassCursor/T1ScheduleCtx dispatch
- ✅ Tier1 flag/data slices replacing raw pointers
- ✅ TCD module split (`src/tcd/{mod,decode,encode,cblk,free_tile,marker_info,query,rate_alloc,tile_init}.rs`)
- ✅ J2K module dir (`src/j2k/{mod,params,markers,index,j2k_codec,j2k_types,j2k_convert,j2k_decode,j2k_encode}.rs`)
- ✅ HT-dec module split (`src/ht_dec/`)
- ✅ Safe image.rs methods (copy_props, alloc_data, set_data, take_data_ptr, etc.)
- ✅ Safe cio wrappers, math, consts
- ✅ Encode quality presets
- ✅ In-memory Stream + encode_to_vec
- ✅ Tests: roundtrip, repeat_encode, encode_to_vec, stream_mem

## What's Lost (on `broken/pre-dwt-refactor`)

### Salvageable (pure refactoring, known safe)

| Change | Files | How to grab |
|--------|-------|-------------|
| DWT module split | `src/dwt/{mod,int53,layout,norms,partial,real97,tile}.rs` | `git checkout broken/pre-dwt-refactor -- src/dwt/` |
| Coders module | `src/coders/{bio,mqc,tgt}.rs` | `git checkout broken/pre-dwt-refactor -- src/coders/` |
| Foundation module | `src/foundation/{mod,consts,math,profiler,function_list}.rs` | `git checkout broken/pre-dwt-refactor -- src/foundation/` |
| Numeric module | `src/numeric/{mod,invert,sparse_array}.rs` | `git checkout broken/pre-dwt-refactor -- src/numeric/` |
| BIO method migration | `src/coders/bio.rs` + callers | Grab bio.rs, update callers manually |
| T2 module split | `src/t2/{mod,t2_decode,t2_encode,packet_len,t2_types}.rs` | `git checkout broken/pre-dwt-refactor -- src/t2/` |
| PI module split | `src/pi/{mod,opj_pi,packet_iter/}.rs` | `git checkout broken/pre-dwt-refactor -- src/pi/` |
| sparse_array safe idioms | `src/sparse_array.rs` | `git show broken/pre-dwt-refactor:src/numeric/sparse_array.rs` |

### Must Redo From Scratch (had bugs or depended on broken Vec migration)

| Change | Why |
|--------|-----|
| `opj_image_comp.data` Vec migration | Produced wrong encoded output; root cause unknown |
| `#[repr(C)]` removal from `opj_image_comp` | Tied to Vec migration |
| j2k data-transfer rewrite (`a00155f` pattern) | Called nonexistent methods; needs proper implementation |
| Roundtrip test strict pixel additions | Need to re-add carefully with known-good baseline |

### Already Applied (in `a00155f`, need to be re-done correctly)

The original intent of `a00155f` was good — replace raw `.data.is_null()` checks and
`take_data_ptr()`/`set_data_ptr()` chains with cleaner methods. But the methods need
to be **defined first** in `image.rs` before being called. The proper order:

1. Add `has_data()` method to `opj_image_comp` (wrapper around `!self.data.is_null()`)
2. Add `data_mut_ptr()` (wrapper around `self.data`)  
3. Keep `take_data_ptr()` / `set_data_ptr()` (already exist)
4. Then migrate callers one file at a time, testing after each

---

## Recommended Re-application Order

1. **Fix `a00155f` properly** — add missing methods to `image.rs`, then re-apply the
   j2k data-transfer cleanup. Test after.
2. **Module reorganizations** (DWT, foundation, numeric, coders, t2, pi splits) — pure
   file moves, no logic changes. Grab whole directories.
3. **BIO method migration** — safe interface cleanup.
4. **Safe reader batches** — re-apply the markers.rs changes.
5. **sparse_array / stream cleanups** — trivial.
6. **Vec migration** — DO NOT ATTEMPT until everything else is green. When ready,
   keep `#[repr(C)]` and test with `OPENJP2_ROUNDTRIP_PIXEL_STRICT=1` after each step.

## Cherry-Pick Commands

```bash
# View a file from the broken branch:
git show broken/pre-dwt-refactor:src/coders/bio.rs

# Copy a specific directory:
git checkout broken/pre-dwt-refactor -- src/dwt/

# View what changed in a specific file:
git diff 282a6b7 broken/pre-dwt-refactor -- src/tcd/tile_init.rs

# Compare a specific commit's changes:
git diff 56483c6~1 56483c6 -- src/image.rs
```
