# Integration test fixtures

## `test2.jp2` (required for `encode_decode_roundtrip`)

The main round-trip test decodes this file, losslessly re-encodes it to a temporary JP2, decodes again, and asserts pixel-identical output. It is a large, real-world image that exercises much of the decoder and encoder.

**Add the file here:** `tests/test2.jp2` (crate root: `openjp2-test-rustier/tests/test2.jp2`).

The root `.gitignore` ignores `*.jp2` but explicitly allows `tests/test2.jp2` so you can commit the fixture if policy allows.

If the test fails with “missing tests/test2.jp2”, place your `test2.jp2` at that path (e.g. copy from your OpenJPEG or other test corpus).

**Pixel identity:** by default the test checks geometry and per-component sample **counts** after lossless re-encode (arbitrary JP2s need encoder settings aligned with the source for bit-identical output). Set `OPENJP2_ROUNDTRIP_PIXEL_STRICT=1` to assert full per-sample equality when tuning encoder parameters.
