# Test gates (openjp2)

This project is refactored incrementally. **After any possibly breaking change**, run the always-on gates below to ensure:
- no teardown heap corruption / AV
- round-trip encode/decode remains functional
- repeated in-process encode remains safe

## What counts as “possibly breaking”

Run gates after changes touching any of:
- allocation/free (`opj_malloc`, `opj_free`, aligned alloc, `Box::from_raw`, `CString::into_raw`, etc.)
- ownership / Drop / teardown (`Drop` impls, destroy functions, pointer nulling, `mem::forget`)
- stream I/O (`Stream`, callbacks, seek/skip/tell/flush)
- image buffers and component data (`opj_image`, `opj_image_comp`, component `data` pointers)
- tile pipeline (`tcd`, `t1`, `t2`, `dwt`, `mct`, `pi`, `bio`, marker parsing)
- `j2k` / `jp2` marker read/write or state machine logic

## Always-on gates (run after possibly breaking changes)

### 1) Fast unit suite (default features)

```powershell
cargo test -q
```

### 2) Repeat encode stress (teardown stability)

```powershell
$env:OPENJP2_STRESS_ITERS=200
cargo test -q --test repeat_encode
```

If you’re investigating drop/teardown ordering:

```powershell
$env:OPENJP2_TRACE_DROP=1
$env:OPENJP2_DROP_PROBE="normal" # or codec/stream/image forget probes
cargo test -q --test repeat_encode
```

### 3) Round-trip guardrail

```powershell
cargo test -q --test roundtrip
```

The main test prints **encode / decode / total** wall times (milliseconds) to stderr, e.g. `[roundtrip] encode_decode_roundtrip 64x64 RGB: encode=… ms decode=… ms total=… ms`.

To **refresh** the checked-in snapshot in `docs/ROUNDTRIP_TIMING.md` (timings plus **current `git` HEAD** for trend tracking):

```powershell
$env:UPDATE_ROUNDTRIP_TIMING="1"
cargo test -q --test roundtrip encode_decode_roundtrip -- --nocapture
```

Commit `docs/ROUNDTRIP_TIMING.md` when you want a durable record for that revision (compare on the same machine over time).

**Git commit field:** the table’s **Git commit** is `git rev-parse HEAD` at test run time. A reliable workflow is: **commit your code change first**, then run with `UPDATE_ROUNDTRIP_TIMING=1`, then **commit only** `docs/ROUNDTRIP_TIMING.md`. The hash then matches the tree you intended to benchmark (the commit you just made). If you regenerate after a later `git commit --amend`, run the refresh again so the hash stays accurate.

## Phase-boundary gates (run at the end of a larger phase)

### All features

```powershell
cargo test -q --all-features
```

### No default features (only when we are actively maintaining `no_std`/feature support)

```powershell
cargo test -q --no-default-features
```

