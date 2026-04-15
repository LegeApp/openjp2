# Round-trip encode/decode timing

This file tracks **wall-clock time** for the main integration round-trip (`encode_decode_roundtrip` in `tests/roundtrip.rs`): decode **`tests/test2.jp2`**, losslessly re-encode to a temp JP2, decode again, then assert identical pixels.

It is meant to spot **performance trends** (improvements or regressions) while the codebase becomes safer and more idiomatic. Timings vary by machine, CPU governor, and load—compare **on the same host** over commits.

The test appends a new snapshot automatically when timings or `git` HEAD change. Use `ROUNDTRIP_TIMING_FORCE=1` to append even when unchanged.

## History

<!-- roundtrip-timing-sig:32.214|48.728|34.906|115.848|f1a5ebe2e554 -->

### Snapshot: 2026-04-15 13:54:26 -0700

| Field | Value |
|-------|-------|
| **Git commit** | `f1a5ebe2e554` |
| **Commit date (author)** | `2026-04-15 13:45:17 -0700` |
| **Recorded at (system time)** | `2026-04-15 13:54:26 -0700` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 32.214 ms |
| **Re-encode** | 48.728 ms |
| **Decode round-trip** | 34.906 ms |
| **Total** | 115.848 ms |

Change vs previous: n/a (first tracked snapshot in this file).

<!-- roundtrip-timing-sig:49.713|55.048|40.323|145.084|4ac0b02596c8 -->

### Snapshot: 2026-04-15 13:59:34 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `4ac0b02596c8` |
| **Commit date (author)** | `2026-04-15 13:57:42 -0700` |
| **Recorded at (system time)** | `2026-04-15 13:59:34 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 49.713 ms |
| **Re-encode** | 55.048 ms |
| **Decode round-trip** | 40.323 ms |
| **Total** | 145.084 ms |

Change vs previous: Decode fixture +54.32%, re-encode +12.97%, decode round-trip +15.52%, total +25.24%.

<!-- roundtrip-timing-sig:41.589|49.241|34.092|124.921|c02678569d5b -->

### Snapshot: 2026-04-15 14:01:41 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `c02678569d5b` |
| **Commit date (author)** | `2026-04-15 14:00:15 -0700` |
| **Recorded at (system time)** | `2026-04-15 14:01:41 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 41.589 ms |
| **Re-encode** | 49.241 ms |
| **Decode round-trip** | 34.092 ms |
| **Total** | 124.921 ms |

Change vs previous: Decode fixture -16.34%, re-encode -10.55%, decode round-trip -15.45%, total -13.90%.

<!-- roundtrip-timing-sig:36.663|53.136|37.976|127.775|4030b666411f -->

### Snapshot: 2026-04-15 14:11:50 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `4030b666411f` |
| **Commit date (author)** | `2026-04-15 14:06:56 -0700` |
| **Recorded at (system time)** | `2026-04-15 14:11:50 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 36.663 ms |
| **Re-encode** | 53.136 ms |
| **Decode round-trip** | 37.976 ms |
| **Total** | 127.775 ms |

Change vs previous: Decode fixture -11.84%, re-encode +7.91%, decode round-trip +11.39%, total +2.28%.

<!-- roundtrip-timing-sig:35.730|49.592|35.713|121.034|4030b666411f -->

### Snapshot: 2026-04-15 14:12:13 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `4030b666411f` |
| **Commit date (author)** | `2026-04-15 14:06:56 -0700` |
| **Recorded at (system time)** | `2026-04-15 14:12:13 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 35.730 ms |
| **Re-encode** | 49.592 ms |
| **Decode round-trip** | 35.713 ms |
| **Total** | 121.034 ms |

Change vs previous: Decode fixture -2.55%, re-encode -6.67%, decode round-trip -5.96%, total -5.28%.

<!-- roundtrip-timing-sig:33.507|47.149|36.079|116.735|0b13245b06dc -->

### Snapshot: 2026-04-15 14:41:52 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `0b13245b06dc` |
| **Commit date (author)** | `2026-04-15 14:20:48 -0700` |
| **Recorded at (system time)** | `2026-04-15 14:41:52 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 33.507 ms |
| **Re-encode** | 47.149 ms |
| **Decode round-trip** | 36.079 ms |
| **Total** | 116.735 ms |

Change vs previous: Decode fixture -6.22%, re-encode -4.93%, decode round-trip +1.03%, total -3.55%.

<!-- roundtrip-timing-sig:32.979|48.234|32.370|113.583|0b13245b06dc -->

### Snapshot: 2026-04-15 14:54:43 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `0b13245b06dc` |
| **Commit date (author)** | `2026-04-15 14:20:48 -0700` |
| **Recorded at (system time)** | `2026-04-15 14:54:43 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 32.979 ms |
| **Re-encode** | 48.234 ms |
| **Decode round-trip** | 32.370 ms |
| **Total** | 113.583 ms |

Change vs previous: Decode fixture -1.58%, re-encode +2.30%, decode round-trip -10.28%, total -2.70%.

<!-- roundtrip-timing-sig:32.437|47.016|34.361|113.814|0b13245b06dc -->

### Snapshot: 2026-04-15 14:58:09 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `0b13245b06dc` |
| **Commit date (author)** | `2026-04-15 14:20:48 -0700` |
| **Recorded at (system time)** | `2026-04-15 14:58:09 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 32.437 ms |
| **Re-encode** | 47.016 ms |
| **Decode round-trip** | 34.361 ms |
| **Total** | 113.814 ms |

Change vs previous: Decode fixture -1.64%, re-encode -2.53%, decode round-trip +6.15%, total +0.20%.

<!-- roundtrip-timing-sig:32.580|47.384|34.878|114.842|0b13245b06dc -->

### Snapshot: 2026-04-15 14:58:57 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `0b13245b06dc` |
| **Commit date (author)** | `2026-04-15 14:20:48 -0700` |
| **Recorded at (system time)** | `2026-04-15 14:58:57 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 32.580 ms |
| **Re-encode** | 47.384 ms |
| **Decode round-trip** | 34.878 ms |
| **Total** | 114.842 ms |

Change vs previous: Decode fixture +0.44%, re-encode +0.78%, decode round-trip +1.51%, total +0.90%.

<!-- roundtrip-timing-sig:36.410|50.134|36.405|122.949|a2f2dc2f3abd -->

### Snapshot: 2026-04-15 15:16:25 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `a2f2dc2f3abd` |
| **Commit date (author)** | `2026-04-15 15:14:52 -0700` |
| **Recorded at (system time)** | `2026-04-15 15:16:25 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 36.410 ms |
| **Re-encode** | 50.134 ms |
| **Decode round-trip** | 36.405 ms |
| **Total** | 122.949 ms |

Change vs previous: Decode fixture +11.76%, re-encode +5.80%, decode round-trip +4.38%, total +7.06%.
