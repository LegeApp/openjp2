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

The integration test **writes `docs/ROUNDTRIP_TIMING.md` automatically** when the snapshot changes (timings + short `git` hash in an HTML comment). Identical re-runs do not dirty the file. Optional: `ROUNDTRIP_TIMING_FORCE=1` always rewrites; `ROUNDTRIP_TIMING_QUIET=1` suppresses the “updated …” line on stderr.

```powershell
cargo test -q --test roundtrip encode_decode_roundtrip -- --nocapture
```

Commit `docs/ROUNDTRIP_TIMING.md` when you want a durable record for that revision (compare on the same machine over time). The embedded hash is `git rev-parse --short HEAD` at test run time.

## Phase-boundary gates (run at the end of a larger phase)

### All features

```powershell
cargo test -q --all-features
```

### No default features (only when we are actively maintaining `no_std`/feature support)

```powershell
cargo test -q --no-default-features
```

