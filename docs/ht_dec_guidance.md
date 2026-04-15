Here is the step-by-step guide I would hand to an agent for `ht_dec.rs`.

The overall rule is:

**Do not change the HTJ2K algorithm first. Change the representation first.**
Keep bit semantics identical, but replace raw-pointer readers, global mutable state, and monolithic control flow with typed Rust pieces. The file is currently organized around `dec_mel`, `rev_struct`, `frwd_struct`, a global `static mut`, and one huge `opj_t1_ht_decode_cblk` driver. Those are the first things to attack. 

---

# Phase 0: Freeze behavior before changing structure

Before refactoring, make sure the agent has:

* a corpus of HTJ2K blocks/files that currently decode correctly
* a way to compare decoded coefficient buffers, not just final images
* a way to run old-vs-new on the same codeblock and assert exact equality
* one focused benchmark around `opj_t1_ht_decode_cblk`

Do **not** start by “improving” logic. Start by making it testable.

A minimal harness target is:

```rust
fn decode_ht_block_old(...) -> Vec<i32>;
fn decode_ht_block_new(...) -> Vec<i32>;

assert_eq!(decode_ht_block_old(...), decode_ht_block_new(...));
```

---

# Phase 1: Eliminate the global mutable toggle first

The file currently has:

* `static mut only_cleanup_pass_is_decoded: OPJ_BOOL = 0i32;` 

That should become an explicit option, not global process state.

## Replace with

```rust
#[derive(Clone, Copy, Debug, Default)]
pub struct HtDecodeOptions {
    pub cleanup_only: bool,
}
```

Pass it into the decoder entrypoint:

```rust
pub fn decode_codeblock(
    t1: &mut opj_t1_t,
    cblk: &mut opj_tcd_cblk_dec_t,
    roishift: u32,
    cblksty: u32,
    options: HtDecodeOptions,
) -> Result<(), HtDecodeError> {
    // ...
}
```

## Agent instruction

* remove `static mut`
* thread the option explicitly through decode paths
* do not read ambient global state anymore

---

# Phase 2: Split the file before deep rewriting

Create a directory like:

* `ht_dec/mod.rs`
* `ht_dec/mel.rs`
* `ht_dec/rev.rs`
* `ht_dec/frwd.rs`
* `ht_dec/uvlc.rs`
* `ht_dec/block.rs`
* `ht_dec/errors.rs`

## `mod.rs`

Keep only:

* module declarations
* re-exports
* tiny shared helpers like `population_count`, `count_leading_zeros`

The current helpers like `population_count()` and `count_leading_zeros()` are already fine as pure Rust wrappers over builtins. 

Example:

```rust
pub mod mel;
pub mod rev;
pub mod frwd;
pub mod uvlc;
pub mod block;
pub mod errors;

#[inline]
pub fn population_count(val: u32) -> u32 {
    val.count_ones()
}

#[inline]
pub fn count_leading_zeros(val: u32) -> u32 {
    val.leading_zeros()
}
```

## Agent instruction

* do the split mechanically first
* keep names close to current functions
* keep call graph stable during the split

---

# Phase 3: Replace raw reader structs with typed Rust readers

This is the biggest upgrade.

The current file uses:

* `dec_mel`
* `rev_struct`
* `frwd_struct` 

These should become real Rust types over slices.

## Step 3A: Rewrite MEL reader

Current functions:

* `mel_read`
* `mel_decode`
* `mel_init`
* `mel_get_run` 

## New type

```rust
#[derive(Debug, Clone)]
pub struct MelReader<'a> {
    data: &'a [u8],
    pos: usize,
    tmp: u64,
    bits: i32,
    unstuff: bool,
    k: i32,
    num_runs: i32,
    runs: u64,
}
```

## New API

```rust
impl<'a> MelReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            tmp: 0,
            bits: 0,
            unstuff: false,
            k: 0,
            num_runs: 0,
            runs: 0,
        }
    }

    pub fn init_from_cleanup_segment(
        full_cleanup: &'a [u8],
        lcup: usize,
        scup: usize,
    ) -> Result<Self, HtDecodeError> {
        let start = lcup.checked_sub(scup).ok_or(HtDecodeError::InvalidLengths)?;
        let mel_slice = full_cleanup.get(start..lcup).ok_or(HtDecodeError::InvalidLengths)?;
        let mut reader = Self::new(mel_slice);
        reader.prime_alignment()?;
        Ok(reader)
    }

    pub fn get_run(&mut self) -> Result<i32, HtDecodeError> {
        if self.num_runs == 0 {
            self.decode_runs()?;
        }
        if self.num_runs == 0 {
            return Err(HtDecodeError::UnexpectedEndOfMel);
        }
        let run = (self.runs & 0x7f) as i32;
        self.runs >>= 7;
        self.num_runs -= 1;
        Ok(run)
    }
}
```

## What to preserve

Preserve exactly:

* unstuffing semantics
* `k` state transitions
* run packing semantics
* top-bit / MSB consumption order

## Agent instruction

* preserve logic line-for-line if needed
* but change the surface from raw pointers to slice indices
* return `Result` instead of relying on implicit invalid memory access

---

# Phase 4: Replace reverse bit readers

Current reverse-reader functions:

* `rev_read`
* `rev_init`
* `rev_fetch`
* `rev_advance`
* `rev_read_mrp`
* `rev_init_mrp`
* `rev_fetch_mrp`
* `rev_advance_mrp` 

These are two closely related readers, so build one shared type with mode.

## New type

```rust
#[derive(Debug, Clone, Copy)]
pub enum ReverseFillMode {
    DontCare,
    ZeroFill,
}

#[derive(Debug, Clone)]
pub struct ReverseBitReader<'a> {
    data: &'a [u8],
    pos: isize,   // reverse cursor
    tmp: u64,
    bits: u32,
    unstuff: bool,
    remaining: i32,
    fill_mode: ReverseFillMode,
}
```

## Minimal API

```rust
impl<'a> ReverseBitReader<'a> {
    pub fn new_vlc(data: &'a [u8], start_pos: usize, remaining: i32) -> Self {
        Self {
            data,
            pos: start_pos as isize,
            tmp: 0,
            bits: 0,
            unstuff: false,
            remaining,
            fill_mode: ReverseFillMode::DontCare,
        }
    }

    pub fn new_mrp(data: &'a [u8], start_pos: usize, remaining: i32) -> Self {
        Self {
            data,
            pos: start_pos as isize,
            tmp: 0,
            bits: 0,
            unstuff: true,
            remaining,
            fill_mode: ReverseFillMode::ZeroFill,
        }
    }

    pub fn fetch32(&mut self) -> Result<u32, HtDecodeError> {
        while self.bits < 32 {
            self.read_word()?;
            if self.bits >= 32 {
                break;
            }
            if matches!(self.fill_mode, ReverseFillMode::DontCare) && self.remaining <= 0 {
                break;
            }
        }
        Ok(self.tmp as u32)
    }

    pub fn advance(&mut self, n: u32) -> Result<u32, HtDecodeError> {
        if n > self.bits {
            return Err(HtDecodeError::BitUnderflow);
        }
        self.tmp >>= n;
        self.bits -= n;
        Ok(self.tmp as u32)
    }
}
```

## Agent instruction

* do **not** create separate totally unrelated implementations for VLC and MRP unless necessary
* factor shared logic, parameterize fill behavior
* keep exact stuffing behavior intact

---

# Phase 5: Replace forward bit reader

Current functions:

* `frwd_read`
* `frwd_init`
* `frwd_fetch`
* `frwd_advance` 

## New type

```rust
#[derive(Debug, Clone)]
pub struct ForwardBitReader<'a> {
    data: &'a [u8],
    pos: usize,
    tmp: u64,
    bits: u32,
    unstuff: bool,
    remaining: i32,
    fill_byte: u8, // 0x00 or 0xFF
}
```

## New API

```rust
impl<'a> ForwardBitReader<'a> {
    pub fn new(data: &'a [u8], fill_byte: u8) -> Self {
        Self {
            data,
            pos: 0,
            tmp: 0,
            bits: 0,
            unstuff: false,
            remaining: data.len() as i32,
            fill_byte,
        }
    }

    pub fn fetch32(&mut self) -> Result<u32, HtDecodeError> {
        while self.bits < 32 {
            self.read_word()?;
        }
        Ok(self.tmp as u32)
    }

    pub fn advance(&mut self, n: u32) -> Result<(), HtDecodeError> {
        if n > self.bits {
            return Err(HtDecodeError::BitUnderflow);
        }
        self.tmp >>= n;
        self.bits -= n;
        Ok(())
    }
}
```

## Agent instruction

* preserve stuffing rule around `0xFF`
* replace pointer arithmetic with `pos` and bounds-checked slice reads
* use `fill_byte = 0xFF` for MagSgn exhaustion and `0x00` for SPP exhaustion, matching current `X` behavior 

---

# Phase 6: Convert utility decoders to pure functions

Current functions:

* `decode_init_uvlc`
* `decode_noninit_uvlc` 

These should stop using out-pointers.

## Replace with

```rust
#[derive(Debug, Clone, Copy)]
pub struct UvlcPair {
    pub u0: u32,
    pub u1: u32,
    pub consumed_bits: u32,
}

pub fn decode_init_uvlc(vlc: u32, mode: u32) -> UvlcPair {
    // preserve current logic exactly
    // return UvlcPair instead of writing through *u
    todo!()
}

pub fn decode_noninit_uvlc(vlc: u32, mode: u32) -> UvlcPair {
    todo!()
}
```

## Agent instruction

* leave lookup tables as `const`
* keep arithmetic structure faithful
* make output explicit and side-effect free

---

# Phase 7: Define a real error type

Right now many routines assume success or fail by implicit memory misuse. Replace that with a dedicated error enum.

## Add

```rust
#[derive(Debug)]
pub enum HtDecodeError {
    InvalidLengths,
    BitUnderflow,
    UnexpectedEndOfMel,
    UnexpectedEndOfVlc,
    UnexpectedEndOfMagSgn,
    InvalidUnstuffSequence,
    InvalidCodeblock,
    UnsupportedMode,
    InternalInvariant(&'static str),
}
```

Then every reader / initializer returns `Result<_, HtDecodeError>`.

## Agent instruction

* do not return bool from low-level readers anymore
* bubble actual errors upward
* keep a final compatibility conversion at the public boundary if needed

---

# Phase 8: Create a typed scratch/state object for one HT decode

The current `opj_t1_ht_decode_cblk` allocates a large pile of locals:

* `mel`
* `vlc`
* `magsgn`
* `sigprop`
* `magref`
* various raw pointers and scratch arrays 

Replace that with a dedicated decode state struct.

## Add

```rust
pub struct HtBlockDecoder<'a> {
    mel: MelReader<'a>,
    vlc: ReverseBitReader<'a>,
    magsgn: ForwardBitReader<'a>,
    sigprop: ForwardBitReader<'a>,
    magref: ReverseBitReader<'a>,
}

pub struct HtBlockBuffers<'a> {
    pub coeffs: &'a mut [i32],
    pub width: usize,
    pub height: usize,
    pub flags: &'a mut [u32],
    pub line_state: &'a mut [u8],
}
```

## Agent instruction

* stop passing around many unrelated locals
* gather decode sub-readers into one object
* gather scratch buffers/views into one object

---

# Phase 9: Split `opj_t1_ht_decode_cblk` into phases

Do **not** keep one huge driver. The public entrypoint should become a coordinator.

The current entrypoint is `opj_t1_ht_decode_cblk(...)`. 

## Rewrite shape to

```rust
pub(crate) fn opj_t1_ht_decode_cblk(
    t1: &mut opj_t1_t,
    cblk: *mut opj_tcd_cblk_dec_t,
    _orient: u32,
    roishift: u32,
    cblksty: u32,
    p_manager: &mut opj_event_mgr,
    _check_pterm: OPJ_BOOL,
) -> OPJ_BOOL {
    match decode_cblk_impl(t1, cblk, roishift, cblksty, p_manager) {
        Ok(()) => 1,
        Err(err) => {
            event_msg!(p_manager, EVT_ERROR, "HT decode failed: {:?}\n", err);
            0
        }
    }
}
```

Then implement:

```rust
fn decode_cblk_impl(
    t1: &mut opj_t1_t,
    cblk: *mut opj_tcd_cblk_dec_t,
    roishift: u32,
    cblksty: u32,
    p_manager: &mut opj_event_mgr,
) -> Result<(), HtDecodeError> {
    let desc = parse_codeblock_description(cblk)?;
    let mut buffers = prepare_ht_buffers(t1, desc.width, desc.height)?;
    let mut decoder = init_ht_readers(desc)?;

    decode_cleanup_pass(&mut decoder, &mut buffers, &desc)?;
    decode_sigprop_magref_passes(&mut decoder, &mut buffers, &desc)?;
    finalize_coefficients(&mut buffers, roishift, cblksty)?;

    Ok(())
}
```

## Agent instruction

Break the huge function into at least:

* `parse_codeblock_description`
* `prepare_ht_buffers`
* `init_ht_readers`
* `decode_cleanup_pass`
* `decode_sigprop_magref_passes`
* `finalize_coefficients`

Do that before trying to “improve” the internals.

---

# Phase 10: Replace raw T1 scratch setup with explicit preparation

The file already has an `opj_t1_allocate_buffers()` that resizes `t1.scratch.coeffs` and `t1.scratch.flags`. 

That is good direction. Build on it.

## Wrap it as

```rust
pub fn prepare_ht_scratch(
    t1: &mut opj_t1_t,
    width: u32,
    height: u32,
) -> Result<(), HtDecodeError> {
    if opj_t1_allocate_buffers(t1, width, height) == 0 {
        return Err(HtDecodeError::InvalidCodeblock);
    }
    Ok(())
}
```

Then stop manipulating those buffers directly through raw pointer assumptions in the high-level driver.

## Agent instruction

* keep current T1 scratch allocation logic initially
* just wrap it cleanly
* use typed views over the resulting buffers

---

# Phase 11: Convert local pointer-heavy scratch access into slices

In the large decode routine there are many scratch pointer locals like:

* `pflags`
* `sigma1`
* `sigma2`
* `mbr1`
* `mbr2`
* `sip`
* `lsp`
* `line_state` 

These should be turned into slices or views.

## Example

Instead of:

```rust
let mut sigma1 = std::ptr::null_mut::<u32>();
```

use:

```rust
struct HtScratchViews<'a> {
    sigma1: &'a mut [u32],
    sigma2: &'a mut [u32],
    mbr1: &'a mut [u32],
    mbr2: &'a mut [u32],
    line_state: &'a mut [u8],
}
```

Initialize from scratch storage once:

```rust
fn split_scratch(flags_words: &mut [u32], line_state: &mut [u8]) -> HtScratchViews<'_> {
    let (sigma1, rest) = flags_words.split_at_mut(132);
    let (sigma2, rest) = rest.split_at_mut(132);
    let (mbr1, rest)   = rest.split_at_mut(132);
    let (mbr2, _rest)  = rest.split_at_mut(132);

    HtScratchViews {
        sigma1,
        sigma2,
        mbr1,
        mbr2,
        line_state,
    }
}
```

## Agent instruction

* replace raw scratch pointers with slices as soon as possible
* do the slicing once, up front
* pass views, not naked pointers

---

# Phase 12: Keep low-level scalar logic close to original at first

This is critical.

Do **not** try to “optimize” or “simplify” the bit-unstuffing and state-machine math right away. Preserve the algorithm.

In practice that means:

* keep branch structure similar
* keep update ordering identical
* keep bit-consumption order identical
* keep lookup tables identical
* keep lane/quad ordering identical

The safe rewrite should change:

* types
* API
* ownership
* bounds handling

but not the mathematical semantics.

## Agent instruction

When rewriting a function like `mel_read`, `rev_read`, or `frwd_read`, the goal is:

* same input bytes
* same resulting `tmp`
* same `bits`
* same `unstuff`
* same cursor position

Do not “clean up” semantics until tests are exhaustive.

---

# Phase 13: Add micro-tests for the readers

Before optimizing, add direct tests for each reader.

## Examples

```rust
#[test]
fn mel_reader_matches_reference_run_sequence() {
    let data = [/* known bytes */];
    let mut r = MelReader::new(&data);
    // init same way old code would
    let runs = (0..4).map(|_| r.get_run().unwrap()).collect::<Vec<_>>();
    assert_eq!(runs, vec![/* expected */]);
}

#[test]
fn reverse_reader_unstuffs_7f_after_gt_8f() {
    let data = [0x90, 0x7f, 0x12, 0x34];
    let mut r = ReverseBitReader::new_vlc(&data, data.len() - 1, data.len() as i32);
    let x = r.fetch32().unwrap();
    assert_eq!(x, /* expected */);
}

#[test]
fn forward_reader_ff_unstuff_matches_reference() {
    let data = [0xff, 0x7f, 0xab, 0xcd];
    let mut r = ForwardBitReader::new(&data, 0xff);
    let x = r.fetch32().unwrap();
    assert_eq!(x, /* expected */);
}
```

## Agent instruction

* test readers independently from full HT block decode
* this is the fastest way to avoid regressions

---

# Phase 14: Only after the safe scalar version passes, profile

At this point, run benchmarks.

Look for hotspots in:

* reader fetch/advance routines
* cleanup-pass loops
* significance update loops
* coefficient writeback / quad iteration

Do **not** assume assembly is needed.

## Agent instruction

Profile first. Then choose among:

* inlining
* reducing bounds checks through better slicing
* `#[inline(always)]` on tiny reader methods
* targeted intrinsics
* or, only as a last resort, handwritten assembly

---

# Phase 15: Decide on intrinsics or assembly only if still necessary

My expectation is:

* safe scalar Rust will likely be good enough or close
* tiny intrinsics may help later
* handwritten assembly probably will not be worth the maintenance cost

If there is still a measured gap, prefer:

## Option A: compiler-friendly scalar rewrite

* flattened control flow
* small structs
* explicit `#[inline(always)]`
* no hidden aliasing

## Option B: architecture-specific intrinsics

Only for proven hotspots.

## Option C: assembly

Only if:

* benchmarked
* isolated
* heavily tested
* behind cfgs
* clearly justified

## Agent instruction

Default to:

1. safe Rust
2. intrinsics if needed
3. assembly only if unavoidable

---

# Suggested final module layout

Here is the concrete target layout I would tell the agent to build:

## `ht_dec/errors.rs`

```rust
#[derive(Debug)]
pub enum HtDecodeError {
    InvalidLengths,
    BitUnderflow,
    UnexpectedEndOfMel,
    UnexpectedEndOfVlc,
    UnexpectedEndOfMagSgn,
    InvalidUnstuffSequence,
    InvalidCodeblock,
    InternalInvariant(&'static str),
}
```

## `ht_dec/mel.rs`

```rust
pub struct MelReader<'a> { /* fields */ }

impl<'a> MelReader<'a> {
    pub fn init_from_cleanup_segment(...) -> Result<Self, HtDecodeError> { ... }
    fn prime_alignment(&mut self) -> Result<(), HtDecodeError> { ... }
    fn read_word(&mut self) -> Result<(), HtDecodeError> { ... }
    fn decode_runs(&mut self) -> Result<(), HtDecodeError> { ... }
    pub fn get_run(&mut self) -> Result<i32, HtDecodeError> { ... }
}
```

## `ht_dec/rev.rs`

```rust
pub enum ReverseFillMode { DontCare, ZeroFill }

pub struct ReverseBitReader<'a> { /* fields */ }

impl<'a> ReverseBitReader<'a> {
    pub fn new_vlc(...) -> Self { ... }
    pub fn new_mrp(...) -> Self { ... }
    fn prime_alignment_vlc(&mut self) -> Result<(), HtDecodeError> { ... }
    fn prime_alignment_mrp(&mut self) -> Result<(), HtDecodeError> { ... }
    fn read_word(&mut self) -> Result<(), HtDecodeError> { ... }
    pub fn fetch32(&mut self) -> Result<u32, HtDecodeError> { ... }
    pub fn advance(&mut self, n: u32) -> Result<u32, HtDecodeError> { ... }
}
```

## `ht_dec/frwd.rs`

```rust
pub struct ForwardBitReader<'a> { /* fields */ }

impl<'a> ForwardBitReader<'a> {
    pub fn new(data: &'a [u8], fill_byte: u8) -> Self { ... }
    fn prime_alignment(&mut self) -> Result<(), HtDecodeError> { ... }
    fn read_word(&mut self) -> Result<(), HtDecodeError> { ... }
    pub fn fetch32(&mut self) -> Result<u32, HtDecodeError> { ... }
    pub fn advance(&mut self, n: u32) -> Result<(), HtDecodeError> { ... }
}
```

## `ht_dec/uvlc.rs`

```rust
#[derive(Debug, Clone, Copy)]
pub struct UvlcPair {
    pub u0: u32,
    pub u1: u32,
    pub consumed_bits: u32,
}

pub fn decode_init_uvlc(vlc: u32, mode: u32) -> UvlcPair { ... }
pub fn decode_noninit_uvlc(vlc: u32, mode: u32) -> UvlcPair { ... }
```

## `ht_dec/block.rs`

```rust
pub struct HtDecodeOptions {
    pub cleanup_only: bool,
}

pub struct HtBlockDecoder<'a> {
    mel: MelReader<'a>,
    vlc: ReverseBitReader<'a>,
    magsgn: ForwardBitReader<'a>,
    sigprop: ForwardBitReader<'a>,
    magref: ReverseBitReader<'a>,
}

pub(crate) fn opj_t1_ht_decode_cblk(...) -> OPJ_BOOL {
    // thin wrapper
}

fn decode_cblk_impl(...) -> Result<(), HtDecodeError> { ... }
fn parse_codeblock_description(...) -> Result<CodeblockDesc, HtDecodeError> { ... }
fn prepare_ht_buffers(...) -> Result<HtBlockBuffers<'_>, HtDecodeError> { ... }
fn init_ht_readers(...) -> Result<HtBlockDecoder<'_>, HtDecodeError> { ... }
fn decode_cleanup_pass(...) -> Result<(), HtDecodeError> { ... }
fn decode_sigprop_magref_passes(...) -> Result<(), HtDecodeError> { ... }
fn finalize_coefficients(...) -> Result<(), HtDecodeError> { ... }
```

---

# The short version I would give the agent

1. Freeze behavior with old-vs-new block tests.
2. Remove `static mut`; make cleanup-only an explicit option.
3. Split `ht_dec.rs` into reader modules and block driver module.
4. Rewrite `dec_mel`, `rev_struct`, `frwd_struct` as safe slice-based readers.
5. Convert UVLC decoders to pure functions returning structs.
6. Introduce `HtDecodeError` and use `Result`.
7. Replace scratch raw pointers with slice-based views.
8. Refactor `opj_t1_ht_decode_cblk` into a phase-driven coordinator.
9. Keep bit semantics identical during the first rewrite.
10. Add focused tests for MEL/reverse/forward readers.
11. Benchmark the safe scalar version.
12. Only then consider intrinsics; assembly only as a last resort.

That is the path I would trust an agent to follow.

The key principle again is:

**preserve the algorithm, replace the representation.**
