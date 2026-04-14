# Round-trip encode/decode timing

This file tracks **wall-clock time** for the main integration round-trip (`encode_decode_roundtrip` in `tests/roundtrip.rs`): decode **`tests/test2.jp2`**, losslessly re-encode to a temp JP2, decode again, then assert identical pixels.

It is meant to spot **performance trends** (improvements or regressions) while the codebase becomes safer and more idiomatic. Timings vary by machine, CPU governor, and load—compare **on the same host** over commits.

The test updates this file **automatically** when timings or `git` HEAD change (see HTML comment below). No environment variable is required. Use `ROUNDTRIP_TIMING_FORCE=1` to rewrite even when unchanged.

## Latest snapshot

<!-- roundtrip-timing-sig:34.294|50.237|45.700|130.231|b37f207045ce -->

| Field | Value |
|-------|-------|
| **Git commit** | `b37f207045ce` |
| **Commit date (author)** | `2026-04-14 12:21:08 -0700` |
| **Recorded at (wall)** | `1776194606.583 (seconds since UNIX epoch, wall clock when test ran)` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 34.294 ms |
| **Re-encode** | 50.237 ms |
| **Decode round-trip** | 45.700 ms |
| **Total** | 130.231 ms |

### Notes

- **Decode fixture:** open `tests/test2.jp2` → `end_decompress` (file-backed stream).
- **Re-encode:** `setup_encoder` through `flush` on the decoded image (lossless, same path as synthetic tests).
- **Decode round-trip:** open temp JP2 → `end_decompress`.
