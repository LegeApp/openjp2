# Round-trip encode/decode timing

This file tracks **wall-clock time** for the main integration round-trip (`encode_decode_roundtrip` in `tests/roundtrip.rs`): **64×64 RGB**, lossless JP2, file-backed stream.

It is meant to spot **performance trends** (improvements or regressions) while the codebase becomes safer and more idiomatic. Timings vary by machine, CPU governor, and load—compare **on the same host** over commits.

## How to refresh

From the crate root, after a successful run:

```powershell
$env:UPDATE_ROUNDTRIP_TIMING="1"
cargo test -q --test roundtrip encode_decode_roundtrip -- --nocapture
```

Then commit this file together with the code change you are measuring (or when you intentionally snapshot performance).

The **Git commit** field is **HEAD when this file was generated** (see also **Commit date**).

---

## Latest snapshot

| Field | Value |
|-------|-------|
| **Git commit** | `4155798c2aa7` |
| **Commit date (author)** | `2026-04-13 21:31:42 -0700` |
| **Recorded at (wall)** | `1776141111.167 (seconds since UNIX epoch, wall clock when test ran)` |
| **Test** | `encode_decode_roundtrip` |
| **Image** | 64×64×3 RGB, `numresolution=3`, 1 layer, lossless, MCT off |
| **Encode** | 15.366 ms |
| **Decode** | 4.907 ms |
| **Total** | 20.273 ms |

### Notes

- Encode: `setup_encoder` through `flush` (excludes temp file creation).
- Decode: open file → `end_decompress` (excludes dropping codecs/streams after).
