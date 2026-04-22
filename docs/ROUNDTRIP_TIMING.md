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

<!-- roundtrip-timing-sig:39.091|41.327|31.380|111.798|11be79b7c249 -->

### Snapshot: 2026-04-15 21:52:21 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `11be79b7c249` |
| **Commit date (author)** | `2026-04-15 21:44:58 -0700` |
| **Recorded at (system time)** | `2026-04-15 21:52:21 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 39.091 ms |
| **Re-encode** | 41.327 ms |
| **Decode round-trip** | 31.380 ms |
| **Total** | 111.798 ms |

Change vs previous: Decode fixture +17.12%, re-encode +3.11%, decode round-trip +3.63%, total +7.77%.

<!-- roundtrip-timing-sig:36.104|44.367|35.174|115.645|575296a4056a -->

### Snapshot: 2026-04-20 19:32:09 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `575296a4056a` |
| **Commit date (author)** | `2026-04-15 21:53:45 -0700` |
| **Recorded at (system time)** | `2026-04-20 19:32:09 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 36.104 ms |
| **Re-encode** | 44.367 ms |
| **Decode round-trip** | 35.174 ms |
| **Total** | 115.645 ms |

Change vs previous: Decode fixture -7.64%, re-encode +7.35%, decode round-trip +12.09%, total +3.44%.

<!-- roundtrip-timing-sig:46.556|45.840|37.733|130.129|575296a4056a -->

### Snapshot: 2026-04-20 19:33:15 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `575296a4056a` |
| **Commit date (author)** | `2026-04-15 21:53:45 -0700` |
| **Recorded at (system time)** | `2026-04-20 19:33:15 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 46.556 ms |
| **Re-encode** | 45.840 ms |
| **Decode round-trip** | 37.733 ms |
| **Total** | 130.129 ms |

Change vs previous: Decode fixture +28.95%, re-encode +3.32%, decode round-trip +7.28%, total +12.52%.

<!-- roundtrip-timing-sig:35.893|43.755|35.759|115.408|22a9095b3ba5 -->

### Snapshot: 2026-04-20 19:48:07 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `22a9095b3ba5` |
| **Commit date (author)** | `2026-04-20 19:36:17 -0700` |
| **Recorded at (system time)** | `2026-04-20 19:48:07 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 35.893 ms |
| **Re-encode** | 43.755 ms |
| **Decode round-trip** | 35.759 ms |
| **Total** | 115.408 ms |

Change vs previous: Decode fixture -22.90%, re-encode -4.55%, decode round-trip -5.23%, total -11.31%.

<!-- roundtrip-timing-sig:33.415|42.315|35.362|111.092|a38b6701eb1f -->

### Snapshot: 2026-04-20 19:52:47 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `a38b6701eb1f` |
| **Commit date (author)** | `2026-04-20 19:49:43 -0700` |
| **Recorded at (system time)** | `2026-04-20 19:52:47 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 33.415 ms |
| **Re-encode** | 42.315 ms |
| **Decode round-trip** | 35.362 ms |
| **Total** | 111.092 ms |

Change vs previous: Decode fixture -6.90%, re-encode -3.29%, decode round-trip -1.11%, total -3.74%.

<!-- roundtrip-timing-sig:36.553|41.485|37.201|115.239|a38b6701eb1f -->

### Snapshot: 2026-04-20 19:52:57 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `a38b6701eb1f` |
| **Commit date (author)** | `2026-04-20 19:49:43 -0700` |
| **Recorded at (system time)** | `2026-04-20 19:52:57 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 36.553 ms |
| **Re-encode** | 41.485 ms |
| **Decode round-trip** | 37.201 ms |
| **Total** | 115.239 ms |

Change vs previous: Decode fixture +9.39%, re-encode -1.96%, decode round-trip +5.20%, total +3.73%.

<!-- roundtrip-timing-sig:33.354|39.196|31.631|104.181|a38b6701eb1f -->

### Snapshot: 2026-04-20 19:54:05 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `a38b6701eb1f` |
| **Commit date (author)** | `2026-04-20 19:49:43 -0700` |
| **Recorded at (system time)** | `2026-04-20 19:54:05 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 33.354 ms |
| **Re-encode** | 39.196 ms |
| **Decode round-trip** | 31.631 ms |
| **Total** | 104.181 ms |

Change vs previous: Decode fixture -8.75%, re-encode -5.52%, decode round-trip -14.97%, total -9.60%.

<!-- roundtrip-timing-sig:34.958|42.871|33.371|111.200|a38b6701eb1f -->

### Snapshot: 2026-04-20 19:54:35 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `a38b6701eb1f` |
| **Commit date (author)** | `2026-04-20 19:49:43 -0700` |
| **Recorded at (system time)** | `2026-04-20 19:54:35 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 34.958 ms |
| **Re-encode** | 42.871 ms |
| **Decode round-trip** | 33.371 ms |
| **Total** | 111.200 ms |

Change vs previous: Decode fixture +4.81%, re-encode +9.38%, decode round-trip +5.50%, total +6.74%.

<!-- roundtrip-timing-sig:32.636|44.209|32.689|109.533|a38b6701eb1f -->

### Snapshot: 2026-04-20 19:54:44 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `a38b6701eb1f` |
| **Commit date (author)** | `2026-04-20 19:49:43 -0700` |
| **Recorded at (system time)** | `2026-04-20 19:54:44 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 32.636 ms |
| **Re-encode** | 44.209 ms |
| **Decode round-trip** | 32.689 ms |
| **Total** | 109.533 ms |

Change vs previous: Decode fixture -6.64%, re-encode +3.12%, decode round-trip -2.04%, total -1.50%.

<!-- roundtrip-timing-sig:34.132|44.977|33.221|112.330|a38b6701eb1f -->

### Snapshot: 2026-04-20 19:55:08 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `a38b6701eb1f` |
| **Commit date (author)** | `2026-04-20 19:49:43 -0700` |
| **Recorded at (system time)** | `2026-04-20 19:55:08 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 34.132 ms |
| **Re-encode** | 44.977 ms |
| **Decode round-trip** | 33.221 ms |
| **Total** | 112.330 ms |

Change vs previous: Decode fixture +4.58%, re-encode +1.74%, decode round-trip +1.63%, total +2.55%.

<!-- roundtrip-timing-sig:41.754|48.346|39.680|129.780|a38b6701eb1f -->

### Snapshot: 2026-04-20 19:56:08 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `a38b6701eb1f` |
| **Commit date (author)** | `2026-04-20 19:49:43 -0700` |
| **Recorded at (system time)** | `2026-04-20 19:56:08 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 41.754 ms |
| **Re-encode** | 48.346 ms |
| **Decode round-trip** | 39.680 ms |
| **Total** | 129.780 ms |

Change vs previous: Decode fixture +22.33%, re-encode +7.49%, decode round-trip +19.44%, total +15.53%.

<!-- roundtrip-timing-sig:34.431|48.992|30.824|114.247|a38b6701eb1f -->

### Snapshot: 2026-04-20 20:00:33 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `a38b6701eb1f` |
| **Commit date (author)** | `2026-04-20 19:49:43 -0700` |
| **Recorded at (system time)** | `2026-04-20 20:00:33 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 34.431 ms |
| **Re-encode** | 48.992 ms |
| **Decode round-trip** | 30.824 ms |
| **Total** | 114.247 ms |

Change vs previous: Decode fixture -17.54%, re-encode +1.34%, decode round-trip -22.32%, total -11.97%.

<!-- roundtrip-timing-sig:36.167|57.988|38.061|132.216|8bee93aff10f -->

### Snapshot: 2026-04-21 06:40:38 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `8bee93aff10f` |
| **Commit date (author)** | `2026-04-20 20:00:48 -0700` |
| **Recorded at (system time)** | `2026-04-21 06:40:38 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 36.167 ms |
| **Re-encode** | 57.988 ms |
| **Decode round-trip** | 38.061 ms |
| **Total** | 132.216 ms |

Change vs previous: Decode fixture +5.04%, re-encode +18.36%, decode round-trip +23.48%, total +15.73%.

<!-- roundtrip-timing-sig:35.313|42.873|33.842|112.029|317bb7f90c74 -->

### Snapshot: 2026-04-21 06:49:47 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `317bb7f90c74` |
| **Commit date (author)** | `2026-04-21 06:41:49 -0700` |
| **Recorded at (system time)** | `2026-04-21 06:49:47 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 35.313 ms |
| **Re-encode** | 42.873 ms |
| **Decode round-trip** | 33.842 ms |
| **Total** | 112.029 ms |

Change vs previous: Decode fixture -2.36%, re-encode -26.07%, decode round-trip -11.08%, total -15.27%.

<!-- roundtrip-timing-sig:67.869|71.477|43.919|183.265|5a4360179db2 -->

### Snapshot: 2026-04-21 07:19:04 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 07:19:04 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 67.869 ms |
| **Re-encode** | 71.477 ms |
| **Decode round-trip** | 43.919 ms |
| **Total** | 183.265 ms |

Change vs previous: Decode fixture +92.19%, re-encode +66.72%, decode round-trip +29.78%, total +63.59%.

<!-- roundtrip-timing-sig:55.401|51.664|40.973|148.039|5a4360179db2 -->

### Snapshot: 2026-04-21 07:32:54 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 07:32:54 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 55.401 ms |
| **Re-encode** | 51.664 ms |
| **Decode round-trip** | 40.973 ms |
| **Total** | 148.039 ms |

Change vs previous: Decode fixture -18.37%, re-encode -27.72%, decode round-trip -6.71%, total -19.22%.

<!-- roundtrip-timing-sig:39.723|48.363|38.022|126.107|5a4360179db2 -->

### Snapshot: 2026-04-21 07:34:16 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 07:34:16 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 39.723 ms |
| **Re-encode** | 48.363 ms |
| **Decode round-trip** | 38.022 ms |
| **Total** | 126.107 ms |

Change vs previous: Decode fixture -28.30%, re-encode -6.39%, decode round-trip -7.20%, total -14.81%.

<!-- roundtrip-timing-sig:40.621|43.889|36.289|120.799|5a4360179db2 -->

### Snapshot: 2026-04-21 07:47:31 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 07:47:31 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 40.621 ms |
| **Re-encode** | 43.889 ms |
| **Decode round-trip** | 36.289 ms |
| **Total** | 120.799 ms |

Change vs previous: Decode fixture +2.26%, re-encode -9.25%, decode round-trip -4.56%, total -4.21%.

<!-- roundtrip-timing-sig:39.142|45.827|37.931|122.899|5a4360179db2 -->

### Snapshot: 2026-04-21 07:51:39 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 07:51:39 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 39.142 ms |
| **Re-encode** | 45.827 ms |
| **Decode round-trip** | 37.931 ms |
| **Total** | 122.899 ms |

Change vs previous: Decode fixture -3.64%, re-encode +4.41%, decode round-trip +4.52%, total +1.74%.

<!-- roundtrip-timing-sig:48.519|45.529|42.992|137.040|5a4360179db2 -->

### Snapshot: 2026-04-21 07:54:05 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 07:54:05 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 48.519 ms |
| **Re-encode** | 45.529 ms |
| **Decode round-trip** | 42.992 ms |
| **Total** | 137.040 ms |

Change vs previous: Decode fixture +23.96%, re-encode -0.65%, decode round-trip +13.34%, total +11.51%.

<!-- roundtrip-timing-sig:64.167|53.477|41.216|158.859|5a4360179db2 -->

### Snapshot: 2026-04-21 07:55:35 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 07:55:35 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 64.167 ms |
| **Re-encode** | 53.477 ms |
| **Decode round-trip** | 41.216 ms |
| **Total** | 158.859 ms |

Change vs previous: Decode fixture +32.25%, re-encode +17.46%, decode round-trip -4.13%, total +15.92%.

<!-- roundtrip-timing-sig:58.129|58.468|43.573|160.169|5a4360179db2 -->

### Snapshot: 2026-04-21 08:00:35 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 08:00:35 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 58.129 ms |
| **Re-encode** | 58.468 ms |
| **Decode round-trip** | 43.573 ms |
| **Total** | 160.169 ms |

Change vs previous: Decode fixture -9.41%, re-encode +9.33%, decode round-trip +5.72%, total +0.82%.

<!-- roundtrip-timing-sig:72.050|52.944|49.840|174.834|5a4360179db2 -->

### Snapshot: 2026-04-21 08:02:36 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 08:02:36 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 72.050 ms |
| **Re-encode** | 52.944 ms |
| **Decode round-trip** | 49.840 ms |
| **Total** | 174.834 ms |

Change vs previous: Decode fixture +23.95%, re-encode -9.45%, decode round-trip +14.38%, total +9.16%.

<!-- roundtrip-timing-sig:58.071|63.011|44.935|166.018|5a4360179db2 -->

### Snapshot: 2026-04-21 08:08:08 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 08:08:08 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 58.071 ms |
| **Re-encode** | 63.011 ms |
| **Decode round-trip** | 44.935 ms |
| **Total** | 166.018 ms |

Change vs previous: Decode fixture -19.40%, re-encode +19.02%, decode round-trip -9.84%, total -5.04%.

<!-- roundtrip-timing-sig:46.197|56.686|45.992|148.875|5a4360179db2 -->

### Snapshot: 2026-04-21 08:10:07 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 08:10:07 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 46.197 ms |
| **Re-encode** | 56.686 ms |
| **Decode round-trip** | 45.992 ms |
| **Total** | 148.875 ms |

Change vs previous: Decode fixture -20.45%, re-encode -10.04%, decode round-trip +2.35%, total -10.33%.

<!-- roundtrip-timing-sig:66.164|52.117|45.521|163.801|5a4360179db2 -->

### Snapshot: 2026-04-21 08:14:49 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 08:14:49 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 66.164 ms |
| **Re-encode** | 52.117 ms |
| **Decode round-trip** | 45.521 ms |
| **Total** | 163.801 ms |

Change vs previous: Decode fixture +43.22%, re-encode -8.06%, decode round-trip -1.02%, total +10.03%.

<!-- roundtrip-timing-sig:58.738|59.272|41.989|159.999|5a4360179db2 -->

### Snapshot: 2026-04-21 08:22:05 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 08:22:05 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 58.738 ms |
| **Re-encode** | 59.272 ms |
| **Decode round-trip** | 41.989 ms |
| **Total** | 159.999 ms |

Change vs previous: Decode fixture -11.22%, re-encode +13.73%, decode round-trip -7.76%, total -2.32%.

<!-- roundtrip-timing-sig:37.956|42.293|45.589|125.839|5a4360179db2 -->

### Snapshot: 2026-04-21 08:51:31 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 08:51:31 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 37.956 ms |
| **Re-encode** | 42.293 ms |
| **Decode round-trip** | 45.589 ms |
| **Total** | 125.839 ms |

Change vs previous: Decode fixture -35.38%, re-encode -28.65%, decode round-trip +8.57%, total -21.35%.

<!-- roundtrip-timing-sig:101.047|89.251|61.804|252.101|5a4360179db2 -->

### Snapshot: 2026-04-21 09:00:39 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `5a4360179db2` |
| **Commit date (author)** | `2026-04-21 06:50:46 -0700` |
| **Recorded at (system time)** | `2026-04-21 09:00:39 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 101.047 ms |
| **Re-encode** | 89.251 ms |
| **Decode round-trip** | 61.804 ms |
| **Total** | 252.101 ms |

Change vs previous: Decode fixture +166.22%, re-encode +111.03%, decode round-trip +35.57%, total +100.34%.

<!-- roundtrip-timing-sig:38.347|42.161|32.413|112.921|d8cfe2769987 -->

### Snapshot: 2026-04-21 11:28:27 -07:00

| Field | Value |
|-------|-------|
| **Git commit** | `d8cfe2769987` |
| **Commit date (author)** | `2026-04-21 11:18:47 -0700` |
| **Recorded at (system time)** | `2026-04-21 11:28:27 -07:00` |
| **Test** | `encode_decode_roundtrip` |
| **Fixture** | `tests/test2.jp2` (see `tests/README.md`) |
| **Decode fixture** | 38.347 ms |
| **Re-encode** | 42.161 ms |
| **Decode round-trip** | 32.413 ms |
| **Total** | 112.921 ms |

Change vs previous: Decode fixture -62.05%, re-encode -52.76%, decode round-trip -47.56%, total -55.21%.
