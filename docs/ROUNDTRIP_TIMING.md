# Round-trip encode/decode timing

This file tracks **wall-clock time** for the main integration round-trip (`encode_decode_roundtrip` in `tests/roundtrip.rs`): decode **`tests/test2.jp2`**, losslessly re-encode to a temp JP2, decode again, then assert identical pixels.

It is meant to spot **performance trends** (improvements or regressions) while the codebase becomes safer and more idiomatic. Timings vary by machine, CPU governor, and load—compare **on the same host** over commits.

The test updates this file **automatically** when timings or `git` HEAD change (see HTML comment below). No environment variable is required. Use `ROUNDTRIP_TIMING_FORCE=1` to rewrite even when unchanged.

## Latest snapshot

<!-- roundtrip-timing-sig:66.568|82.040|64.678|213.286|62d3a0108d77 -->

| Field | Value |
|-------|-------|
| **Git commit** | `62d3a0108d77` |
| **Commit date (author)** | `2026-04-14 12:05:49 -0700` |
| **Recorded at (wall)** | `1776193812.964 (seconds since UNIX epoch, wall clock when test ran)` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 66.568 ms |
| **Re-encode** | 82.040 ms |
| **Decode round-trip** | 64.678 ms |
| **Total** | 213.286 ms |

### Notes

- **Decode fixture:** open `tests/test2.jp2` → `end_decompress` (file-backed stream).
- **Re-encode:** `setup_encoder` through `flush` on the decoded image (lossless, same path as synthetic tests).
- **Decode round-trip:** open temp JP2 → `end_decompress`.
