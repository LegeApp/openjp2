# Integration test fixtures

## `test2.jp2` (required for `encode_decode_roundtrip`)

The main round-trip test decodes this file, losslessly re-encodes it to a temporary JP2, decodes again, and asserts pixel-identical output. It is a large, real-world image that exercises much of the decoder and encoder.

**Add the file here:** `tests/test2.jp2` (crate root: `openjp2-test-rustier/tests/test2.jp2`).

The root `.gitignore` ignores `*.jp2` but explicitly allows `tests/test2.jp2` so you can commit the fixture if policy allows.

If the test fails with “missing tests/test2.jp2”, place your `test2.jp2` at that path (e.g. copy from your OpenJPEG or other test corpus).

**Pixel identity:** by default the test checks geometry and per-component sample **counts** after lossless re-encode (arbitrary JP2s need encoder settings aligned with the source for bit-identical output). Set `OPENJP2_ROUNDTRIP_PIXEL_STRICT=1` to assert full per-sample equality when tuning encoder parameters.

## Visual artifacts (`roundtrip-visual/`)

On each successful run, `encode_decode_roundtrip` writes **two timestamped files** under `roundtrip-visual/` at the **crate root** (the directory is created automatically): the re-encoded JP2 and a PNG of the decoded round-trip image. Filenames use local date/time (Windows-safe, no `:` in the time portion).

**PNG export:** Many JP2 files declare **sYCC** (`enumcs` 18): decoded planes are **Y, Cb, Cr**, not R, G, B. The test helper converts SYCC/EYCC to RGB for the PNG. If you still see edge differences vs another viewer, compare against `OPENJP2_ROUNDTRIP_PIXEL_STRICT=1` (pixel identity is **not** guaranteed for arbitrary JP2 re-encode settings).

## `lear.png` (required for `lear_png_encode_decode_visual_roundtrip`)

Place **`lear.png`** at the crate root (`openjp2-test-rustier/lear.png`), or set **`OPENJP2_LEAR_PNG`** to an absolute path. That test loads the PNG, encodes to JP2, decodes again, and writes another **JP2 + PNG pair** under `roundtrip-visual/` with the same timestamp pattern.
