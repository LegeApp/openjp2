
**Lesson:** Early investment in **corpus tests** (JP2 and J2K), **roundtrip encode/decode**, **reference binary comparisons**, and **fuzz entry points** tied to the **slice decode API** pays off before the internal graph is huge.
---
## 10. Documentation and API contracts
**Zenwebp** and **HEIC** use **`#![warn(missing_docs)]` / `#![deny(missing_docs)]`**, detailed crate-level docs, and **`non_exhaustive`** where extension is expected.
**HEIC** documents **ICC / colour** behaviour and limits; **zenwebp** documents that ICC is **preserved but not applied**—clear contract for users.
**Lesson:** For openjp2-rs, document **colour space, bit depth, alpha, and ICC** behaviour explicitly (match libopenjpeg or document intentional differences).
---
## 11. What openjp2 already does that aligns with these lessons
- **`ht_dec/`** is split into **`block`, `state`, `phases`, `uvlc`, …** with a focused `mod.rs`—closer to the maintainability goal than monolithic C ports.
- **`encode.rs`** introduces **user-facing concepts** (quality, presets) decoupled from raw OpenJPEG parameters—good direction for a native API.
- **Feature flags** (`std`, `file-io`, `parallel`, `bench`) mirror patterns used elsewhere.
---
## 12. Suggested priorities for a “greenfield” openjp2-rs core
1. **Define layers:** `jp2_box` → `codestream` → `decode_context` → `image_buffer`, with owned types and `Result` at each boundary.
2. **Ship a Rust API first:** `DecodeConfig`, limits, probe, `decode_into`, optional cancel—then wrap C ABI if needed.
3. **Unify error story:** typed errors + optional `At`; avoid boolean + side-channel logging as the only failure path.
4. **Centralize limits** and apply them before allocations.
5. **Keep hot paths lean:** small internal errors; avoid `String` in inner loops.
6. **Plan SIMD like zenwebp’s cleanup doc:** one logical home per algorithm, shared tests.
7. **Grow tests/fuzz** alongside refactors, not after.
---
## Repositories reviewed
- `/mnt/Samsung980_1TB/Rust-projects/heic-decoder-comparison/heic-decoder-rs-new`
- `/mnt/Samsung980_1TB/Rust-projects/heic-decoder-comparison/zenwebp`
- `/mnt/Samsung980_1TB/Rust-projects/openjp2-test-rustier`
---
*Generated as an architecture review for internal refactor planning (April 2026).*
