# Round-trip encode/decode timing

This file tracks **wall-clock time** for the main integration round-trip (`encode_decode_roundtrip` in `tests/roundtrip.rs`): **64×64 RGB**, lossless JP2, file-backed stream.

It is meant to spot **performance trends** (improvements or regressions) while the codebase becomes safer and more idiomatic. Timings vary by machine, CPU governor, and load—compare **on the same host** over commits.

The test updates this file **automatically** when timings or `git` HEAD change (see HTML comment below). No environment variable is required. Use `ROUNDTRIP_TIMING_FORCE=1` to rewrite even when unchanged.

## Latest snapshot

<!-- roundtrip-timing-sig:5.683|5.427|11.110|1067de7aeeed -->

| Field | Value |
|-------|-------|
| **Git commit** | `1067de7aeeed` |
| **Commit date (author)** | `2026-04-13 21:33:20 -0700` |
| **Recorded at (wall)** | `1776142196.222 (seconds since UNIX epoch, wall clock when test ran)` |
| **Test** | `encode_decode_roundtrip` |
| **Image** | 64×64×3 RGB, `numresolution=3`, 1 layer, lossless, MCT off |
| **Encode** | 5.683 ms |
| **Decode** | 5.427 ms |
| **Total** | 11.110 ms |

### Notes

- Encode: `setup_encoder` through `flush` (excludes temp file creation).
- Decode: open file → `end_decompress` (excludes dropping codecs/streams after).
