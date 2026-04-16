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

<!-- roundtrip-timing-sig:33.330|49.152|35.533|118.015|cd949006c849 -->

### Snapshot: 2026-04-15 15:28:27 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `cd949006c849` |
| **Commit date (author)** | `2026-04-15 15:27:16 -0700` |
| **Recorded at (system time)** | `2026-04-15 15:28:27 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 33.330 ms |
| **Re-encode** | 49.152 ms |
| **Decode round-trip** | 35.533 ms |
| **Total** | 118.015 ms |

Change vs previous: Decode fixture -8.46%, re-encode -1.96%, decode round-trip -2.39%, total -4.01%.

<!-- roundtrip-timing-sig:56.782|55.585|34.756|147.123|e88f2201c395 -->

### Snapshot: 2026-04-15 15:29:49 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `e88f2201c395` |
| **Commit date (author)** | `2026-04-15 15:29:17 -0700` |
| **Recorded at (system time)** | `2026-04-15 15:29:49 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 56.782 ms |
| **Re-encode** | 55.585 ms |
| **Decode round-trip** | 34.756 ms |
| **Total** | 147.123 ms |

Change vs previous: Decode fixture +70.36%, re-encode +13.09%, decode round-trip -2.19%, total +24.66%.

<!-- roundtrip-timing-sig:32.132|47.157|32.984|112.273|d974cb0dd10b -->

### Snapshot: 2026-04-15 15:35:05 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `d974cb0dd10b` |
| **Commit date (author)** | `2026-04-15 15:30:40 -0700` |
| **Recorded at (system time)** | `2026-04-15 15:35:05 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 32.132 ms |
| **Re-encode** | 47.157 ms |
| **Decode round-trip** | 32.984 ms |
| **Total** | 112.273 ms |

Change vs previous: Decode fixture -43.41%, re-encode -15.16%, decode round-trip -5.10%, total -23.69%.

<!-- roundtrip-timing-sig:33.122|48.632|35.037|116.792|1b6269cfd497 -->

### Snapshot: 2026-04-15 15:38:01 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `1b6269cfd497` |
| **Commit date (author)** | `2026-04-15 15:35:55 -0700` |
| **Recorded at (system time)** | `2026-04-15 15:38:01 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 33.122 ms |
| **Re-encode** | 48.632 ms |
| **Decode round-trip** | 35.037 ms |
| **Total** | 116.792 ms |

Change vs previous: Decode fixture +3.08%, re-encode +3.13%, decode round-trip +6.23%, total +4.03%.

<!-- roundtrip-timing-sig:34.535|45.926|33.643|114.103|b36dbcca5c14 -->

### Snapshot: 2026-04-15 15:43:33 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `b36dbcca5c14` |
| **Commit date (author)** | `2026-04-15 15:38:50 -0700` |
| **Recorded at (system time)** | `2026-04-15 15:43:33 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 34.535 ms |
| **Re-encode** | 45.926 ms |
| **Decode round-trip** | 33.643 ms |
| **Total** | 114.103 ms |

Change vs previous: Decode fixture +4.26%, re-encode -5.57%, decode round-trip -3.98%, total -2.30%.

<!-- roundtrip-timing-sig:32.386|49.215|35.506|117.108|fc77966ed6c6 -->

### Snapshot: 2026-04-15 15:49:46 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `fc77966ed6c6` |
| **Commit date (author)** | `2026-04-15 15:44:35 -0700` |
| **Recorded at (system time)** | `2026-04-15 15:49:46 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 32.386 ms |
| **Re-encode** | 49.215 ms |
| **Decode round-trip** | 35.506 ms |
| **Total** | 117.108 ms |

Change vs previous: Decode fixture -6.22%, re-encode +7.16%, decode round-trip +5.54%, total +2.63%.

<!-- roundtrip-timing-sig:39.531|57.451|33.892|130.875|b7773b243c52 -->

### Snapshot: 2026-04-15 15:54:34 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `b7773b243c52` |
| **Commit date (author)** | `2026-04-15 15:50:35 -0700` |
| **Recorded at (system time)** | `2026-04-15 15:54:34 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 39.531 ms |
| **Re-encode** | 57.451 ms |
| **Decode round-trip** | 33.892 ms |
| **Total** | 130.875 ms |

Change vs previous: Decode fixture +22.06%, re-encode +16.74%, decode round-trip -4.54%, total +11.76%.

<!-- roundtrip-timing-sig:56.640|68.714|33.776|159.130|9c850fb7c156 -->

### Snapshot: 2026-04-15 16:04:55 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `9c850fb7c156` |
| **Commit date (author)** | `2026-04-15 15:55:20 -0700` |
| **Recorded at (system time)** | `2026-04-15 16:04:55 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 56.640 ms |
| **Re-encode** | 68.714 ms |
| **Decode round-trip** | 33.776 ms |
| **Total** | 159.130 ms |

Change vs previous: Decode fixture +43.28%, re-encode +19.60%, decode round-trip -0.34%, total +21.59%.

<!-- roundtrip-timing-sig:34.324|47.047|35.957|117.328|496177684f78 -->

### Snapshot: 2026-04-15 16:15:07 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `496177684f78` |
| **Commit date (author)** | `2026-04-15 16:05:39 -0700` |
| **Recorded at (system time)** | `2026-04-15 16:15:07 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 34.324 ms |
| **Re-encode** | 47.047 ms |
| **Decode round-trip** | 35.957 ms |
| **Total** | 117.328 ms |

Change vs previous: Decode fixture -39.40%, re-encode -31.53%, decode round-trip +6.46%, total -26.27%.

<!-- roundtrip-timing-sig:40.378|47.203|34.246|121.827|218b1f6a4735 -->

### Snapshot: 2026-04-15 16:20:39 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `218b1f6a4735` |
| **Commit date (author)** | `2026-04-15 16:16:02 -0700` |
| **Recorded at (system time)** | `2026-04-15 16:20:39 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 40.378 ms |
| **Re-encode** | 47.203 ms |
| **Decode round-trip** | 34.246 ms |
| **Total** | 121.827 ms |

Change vs previous: Decode fixture +17.64%, re-encode +0.33%, decode round-trip -4.76%, total +3.83%.

<!-- roundtrip-timing-sig:54.447|49.763|35.445|139.655|de534cd37a0a -->

### Snapshot: 2026-04-15 16:25:30 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `de534cd37a0a` |
| **Commit date (author)** | `2026-04-15 16:21:23 -0700` |
| **Recorded at (system time)** | `2026-04-15 16:25:30 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 54.447 ms |
| **Re-encode** | 49.763 ms |
| **Decode round-trip** | 35.445 ms |
| **Total** | 139.655 ms |

Change vs previous: Decode fixture +34.84%, re-encode +5.42%, decode round-trip +3.50%, total +14.63%.

<!-- roundtrip-timing-sig:40.286|50.965|37.003|128.254|060f2c2c3949 -->

### Snapshot: 2026-04-15 16:31:01 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `060f2c2c3949` |
| **Commit date (author)** | `2026-04-15 16:26:19 -0700` |
| **Recorded at (system time)** | `2026-04-15 16:31:01 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 40.286 ms |
| **Re-encode** | 50.965 ms |
| **Decode round-trip** | 37.003 ms |
| **Total** | 128.254 ms |

Change vs previous: Decode fixture -26.01%, re-encode +2.42%, decode round-trip +4.40%, total -8.16%.

<!-- roundtrip-timing-sig:38.888|47.654|33.763|120.305|41da1c15f001 -->

### Snapshot: 2026-04-15 18:56:30 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `41da1c15f001` |
| **Commit date (author)** | `2026-04-15 16:31:47 -0700` |
| **Recorded at (system time)** | `2026-04-15 18:56:30 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 38.888 ms |
| **Re-encode** | 47.654 ms |
| **Decode round-trip** | 33.763 ms |
| **Total** | 120.305 ms |

Change vs previous: Decode fixture -3.47%, re-encode -6.50%, decode round-trip -8.76%, total -6.20%.

<!-- roundtrip-timing-sig:37.011|47.665|34.834|119.509|f5f1f2b2771e -->

### Snapshot: 2026-04-15 18:59:06 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `f5f1f2b2771e` |
| **Commit date (author)** | `2026-04-15 18:57:15 -0700` |
| **Recorded at (system time)** | `2026-04-15 18:59:06 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 37.011 ms |
| **Re-encode** | 47.665 ms |
| **Decode round-trip** | 34.834 ms |
| **Total** | 119.509 ms |

Change vs previous: Decode fixture -4.83%, re-encode +0.02%, decode round-trip +3.17%, total -0.66%.

<!-- roundtrip-timing-sig:36.814|52.052|36.153|125.019|6b9337d7162f -->

### Snapshot: 2026-04-15 19:02:27 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `6b9337d7162f` |
| **Commit date (author)** | `2026-04-15 18:59:55 -0700` |
| **Recorded at (system time)** | `2026-04-15 19:02:27 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 36.814 ms |
| **Re-encode** | 52.052 ms |
| **Decode round-trip** | 36.153 ms |
| **Total** | 125.019 ms |

Change vs previous: Decode fixture -0.53%, re-encode +9.20%, decode round-trip +3.79%, total +4.61%.

<!-- roundtrip-timing-sig:58.070|68.630|49.508|176.208|16fabf36b9c9 -->

### Snapshot: 2026-04-15 19:09:33 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `16fabf36b9c9` |
| **Commit date (author)** | `2026-04-15 19:03:14 -0700` |
| **Recorded at (system time)** | `2026-04-15 19:09:33 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 58.070 ms |
| **Re-encode** | 68.630 ms |
| **Decode round-trip** | 49.508 ms |
| **Total** | 176.208 ms |

Change vs previous: Decode fixture +57.74%, re-encode +31.85%, decode round-trip +36.94%, total +40.94%.

<!-- roundtrip-timing-sig:39.495|49.151|34.854|123.500|ddc3e9a1c333 -->

### Snapshot: 2026-04-15 19:12:29 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `ddc3e9a1c333` |
| **Commit date (author)** | `2026-04-15 19:10:24 -0700` |
| **Recorded at (system time)** | `2026-04-15 19:12:29 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 39.495 ms |
| **Re-encode** | 49.151 ms |
| **Decode round-trip** | 34.854 ms |
| **Total** | 123.500 ms |

Change vs previous: Decode fixture -31.99%, re-encode -28.38%, decode round-trip -29.60%, total -29.91%.

<!-- roundtrip-timing-sig:40.867|57.813|45.563|144.242|af2b860ab937 -->

### Snapshot: 2026-04-15 19:14:30 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `af2b860ab937` |
| **Commit date (author)** | `2026-04-15 19:13:14 -0700` |
| **Recorded at (system time)** | `2026-04-15 19:14:30 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 40.867 ms |
| **Re-encode** | 57.813 ms |
| **Decode round-trip** | 45.563 ms |
| **Total** | 144.242 ms |

Change vs previous: Decode fixture +3.47%, re-encode +17.62%, decode round-trip +30.72%, total +16.80%.

<!-- roundtrip-timing-sig:59.213|53.222|37.839|150.273|167e4259e166 -->

### Snapshot: 2026-04-15 19:20:48 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `167e4259e166` |
| **Commit date (author)** | `2026-04-15 19:15:20 -0700` |
| **Recorded at (system time)** | `2026-04-15 19:20:48 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 59.213 ms |
| **Re-encode** | 53.222 ms |
| **Decode round-trip** | 37.839 ms |
| **Total** | 150.273 ms |

Change vs previous: Decode fixture +44.89%, re-encode -7.94%, decode round-trip -16.95%, total +4.18%.

<!-- roundtrip-timing-sig:36.333|51.198|36.307|123.838|84630b31bd81 -->

### Snapshot: 2026-04-15 19:37:31 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `84630b31bd81` |
| **Commit date (author)** | `2026-04-15 19:21:39 -0700` |
| **Recorded at (system time)** | `2026-04-15 19:37:31 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 36.333 ms |
| **Re-encode** | 51.198 ms |
| **Decode round-trip** | 36.307 ms |
| **Total** | 123.838 ms |

Change vs previous: Decode fixture -38.64%, re-encode -3.80%, decode round-trip -4.05%, total -17.59%.

<!-- roundtrip-timing-sig:33.124|47.405|34.888|115.418|6e29b59d327a -->

### Snapshot: 2026-04-15 19:44:29 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `6e29b59d327a` |
| **Commit date (author)** | `2026-04-15 19:38:40 -0700` |
| **Recorded at (system time)** | `2026-04-15 19:44:29 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 33.124 ms |
| **Re-encode** | 47.405 ms |
| **Decode round-trip** | 34.888 ms |
| **Total** | 115.418 ms |

Change vs previous: Decode fixture -8.83%, re-encode -7.41%, decode round-trip -3.91%, total -6.80%.

<!-- roundtrip-timing-sig:33.005|55.955|33.759|122.719|6e29b59d327a -->

### Snapshot: 2026-04-15 19:45:47 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `6e29b59d327a` |
| **Commit date (author)** | `2026-04-15 19:38:40 -0700` |
| **Recorded at (system time)** | `2026-04-15 19:45:47 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 33.005 ms |
| **Re-encode** | 55.955 ms |
| **Decode round-trip** | 33.759 ms |
| **Total** | 122.719 ms |

Change vs previous: Decode fixture -0.36%, re-encode +18.04%, decode round-trip -3.24%, total +6.33%.

<!-- roundtrip-timing-sig:34.312|46.923|31.830|113.066|6016452087a6 -->

### Snapshot: 2026-04-15 20:01:12 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `6016452087a6` |
| **Commit date (author)** | `2026-04-15 19:46:52 -0700` |
| **Recorded at (system time)** | `2026-04-15 20:01:12 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 34.312 ms |
| **Re-encode** | 46.923 ms |
| **Decode round-trip** | 31.830 ms |
| **Total** | 113.066 ms |

Change vs previous: Decode fixture +3.96%, re-encode -16.14%, decode round-trip -5.71%, total -7.87%.

<!-- roundtrip-timing-sig:33.228|45.054|31.715|109.996|ce064b4a541a -->

### Snapshot: 2026-04-15 20:20:17 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `ce064b4a541a` |
| **Commit date (author)** | `2026-04-15 20:02:16 -0700` |
| **Recorded at (system time)** | `2026-04-15 20:20:17 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 33.228 ms |
| **Re-encode** | 45.054 ms |
| **Decode round-trip** | 31.715 ms |
| **Total** | 109.996 ms |

Change vs previous: Decode fixture -3.16%, re-encode -3.98%, decode round-trip -0.36%, total -2.72%.

<!-- roundtrip-timing-sig:38.808|52.862|36.443|128.113|648b4104f26d -->

### Snapshot: 2026-04-15 20:45:05 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `648b4104f26d` |
| **Commit date (author)** | `2026-04-15 20:21:18 -0700` |
| **Recorded at (system time)** | `2026-04-15 20:45:05 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 38.808 ms |
| **Re-encode** | 52.862 ms |
| **Decode round-trip** | 36.443 ms |
| **Total** | 128.113 ms |

Change vs previous: Decode fixture +16.79%, re-encode +17.33%, decode round-trip +14.91%, total +16.47%.

<!-- roundtrip-timing-sig:43.503|46.869|32.997|123.370|648b4104f26d -->

### Snapshot: 2026-04-15 20:47:12 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `648b4104f26d` |
| **Commit date (author)** | `2026-04-15 20:21:18 -0700` |
| **Recorded at (system time)** | `2026-04-15 20:47:12 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 43.503 ms |
| **Re-encode** | 46.869 ms |
| **Decode round-trip** | 32.997 ms |
| **Total** | 123.370 ms |

Change vs previous: Decode fixture +12.10%, re-encode -11.34%, decode round-trip -9.45%, total -3.70%.

<!-- roundtrip-timing-sig:38.860|47.315|35.409|121.585|648b4104f26d -->

### Snapshot: 2026-04-15 20:51:24 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `648b4104f26d` |
| **Commit date (author)** | `2026-04-15 20:21:18 -0700` |
| **Recorded at (system time)** | `2026-04-15 20:51:24 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 38.860 ms |
| **Re-encode** | 47.315 ms |
| **Decode round-trip** | 35.409 ms |
| **Total** | 121.585 ms |

Change vs previous: Decode fixture -10.67%, re-encode +0.95%, decode round-trip +7.31%, total -1.45%.

<!-- roundtrip-timing-sig:32.030|38.619|29.326|99.975|648b4104f26d -->

### Snapshot: 2026-04-15 21:28:37 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `648b4104f26d` |
| **Commit date (author)** | `2026-04-15 20:21:18 -0700` |
| **Recorded at (system time)** | `2026-04-15 21:28:37 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 32.030 ms |
| **Re-encode** | 38.619 ms |
| **Decode round-trip** | 29.326 ms |
| **Total** | 99.975 ms |

Change vs previous: Decode fixture -17.58%, re-encode -18.38%, decode round-trip -17.18%, total -17.77%.

<!-- roundtrip-timing-sig:30.866|38.912|29.075|98.853|648b4104f26d -->

### Snapshot: 2026-04-15 21:32:38 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `648b4104f26d` |
| **Commit date (author)** | `2026-04-15 20:21:18 -0700` |
| **Recorded at (system time)** | `2026-04-15 21:32:38 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 30.866 ms |
| **Re-encode** | 38.912 ms |
| **Decode round-trip** | 29.075 ms |
| **Total** | 98.853 ms |

Change vs previous: Decode fixture -3.63%, re-encode +0.76%, decode round-trip -0.86%, total -1.12%.

<!-- roundtrip-timing-sig:33.377|40.082|30.280|103.738|648b4104f26d -->

### Snapshot: 2026-04-15 21:38:59 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `648b4104f26d` |
| **Commit date (author)** | `2026-04-15 20:21:18 -0700` |
| **Recorded at (system time)** | `2026-04-15 21:38:59 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 33.377 ms |
| **Re-encode** | 40.082 ms |
| **Decode round-trip** | 30.280 ms |
| **Total** | 103.738 ms |

Change vs previous: Decode fixture +8.14%, re-encode +3.01%, decode round-trip +4.14%, total +4.94%.
