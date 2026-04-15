# Round-trip encode/decode timing

This file tracks **wall-clock time** for the main integration round-trip (`encode_decode_roundtrip` in `tests/roundtrip.rs`): decode **`tests/test2.jp2`**, losslessly re-encode to a temp JP2, decode again, then assert identical pixels.

It is meant to spot **performance trends** (improvements or regressions) while the codebase becomes safer and more idiomatic. Timings vary by machine, CPU governor, and load—compare **on the same host** over commits.

The test updates this file **automatically** when timings or `git` HEAD change (see HTML comment below). No environment variable is required. Use `ROUNDTRIP_TIMING_FORCE=1` to rewrite even when unchanged.

## Latest snapshot

<!-- roundtrip-timing-sig:32.556|46.811|33.012|112.379|6edc98b6b2f6 -->

| Field | Value |
|-------|-------|
| **Git commit** | `6edc98b6b2f6` |
| **Commit date (author)** | `2026-04-15 11:24:09 -0700` |
| **Recorded at (wall)** | `1776277761.815 (seconds since UNIX epoch, wall clock when test ran)` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 32.556 ms |
| **Re-encode** | 46.811 ms |
| **Decode round-trip** | 33.012 ms |
| **Total** | 112.379 ms |

### Notes

- **Decode fixture:** open `tests/test2.jp2` → `end_decompress` (file-backed stream).
- **Re-encode:** `setup_encoder` through `flush` on the decoded image (lossless, same path as synthetic tests).
- **Decode round-trip:** open temp JP2 → `end_decompress`.
