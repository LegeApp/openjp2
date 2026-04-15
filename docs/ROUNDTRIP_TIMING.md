# Round-trip encode/decode timing

This file tracks **wall-clock time** for the main integration round-trip (`encode_decode_roundtrip` in `tests/roundtrip.rs`): decode **`tests/test2.jp2`**, losslessly re-encode to a temp JP2, decode again, then assert identical pixels.

It is meant to spot **performance trends** (improvements or regressions) while the codebase becomes safer and more idiomatic. Timings vary by machine, CPU governor, and load—compare **on the same host** over commits.

The test updates this file **automatically** when timings or `git` HEAD change (see HTML comment below). No environment variable is required. Use `ROUNDTRIP_TIMING_FORCE=1` to rewrite even when unchanged.

## Latest snapshot

<!-- roundtrip-timing-sig:32.214|48.728|34.906|115.848|f1a5ebe2e554 -->

| Field | Value |
|-------|-------|
| **Git commit** | `f1a5ebe2e554` |
| **Commit date (author)** | `2026-04-15 13:45:17 -0700` |
| **Recorded at (wall)** | `1776286466.161 (seconds since UNIX epoch, wall clock when test ran)` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 32.214 ms |
| **Re-encode** | 48.728 ms |
| **Decode round-trip** | 34.906 ms |
| **Total** | 115.848 ms |

### Notes

- **Decode fixture:** open `tests/test2.jp2` → `end_decompress` (file-backed stream).
- **Re-encode:** `setup_encoder` through `flush` on the decoded image (lossless, same path as synthetic tests).
- **Decode round-trip:** open temp JP2 → `end_decompress`.
