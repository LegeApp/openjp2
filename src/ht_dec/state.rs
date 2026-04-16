//! Bundled HT decode state and scratch views (guidance Phases 8 and 11).

use core::marker::PhantomData;

use super::types::{dec_mel_t, frwd_struct_t, rev_struct_t};

/// Views into the HT Tier-1 flag slab: four 132-word planes plus 528 bytes of line state.
pub struct HtScratchViews<'a> {
    pub sigma1: &'a mut [u32],
    pub sigma2: &'a mut [u32],
    pub mbr1: &'a mut [u32],
    pub mbr2: &'a mut [u32],
    pub line_state: &'a mut [u8],
}

impl<'a> HtScratchViews<'a> {
    /// Split the HT `flags.words` buffer after `opj_t1_allocate_buffers` (HT path).
    ///
    /// Layout matches `block.rs`: 4×132 `u32` words, then 528 bytes of line state
    /// aliasing the next 132 `u32` words.
    pub fn from_flags_words(words: &'a mut [u32]) -> Option<Self> {
        if words.len() < 528 + 132 {
            return None;
        }
        let (planes, tail) = words.split_at_mut(528);
        let (s1, r) = planes.split_at_mut(132);
        let (s2, r) = r.split_at_mut(132);
        let (m1, m2) = r.split_at_mut(132);
        let line_u = &mut tail[..132];
        let line_state =
            unsafe { core::slice::from_raw_parts_mut(line_u.as_mut_ptr() as *mut u8, 528) };
        Some(HtScratchViews {
            sigma1: s1,
            sigma2: s2,
            mbr1: m1,
            mbr2: m2,
            line_state,
        })
    }
}

/// Coefficient / flag buffers for one HT codeblock (slice views).
pub struct HtBlockBuffers<'a> {
    pub coeffs: &'a mut [i32],
    pub width: usize,
    pub height: usize,
    pub scratch: HtScratchViews<'a>,
}

/// HT bitstream readers for one block (legacy struct state; slice-based readers follow).
pub struct HtBlockDecoder<'a> {
    pub mel: dec_mel_t,
    pub vlc: rev_struct_t,
    pub magsgn: frwd_struct_t,
    pub sigprop: frwd_struct_t,
    pub magref: rev_struct_t,
    _m: PhantomData<&'a [u8]>,
}

impl<'a> HtBlockDecoder<'a> {
    pub fn new_uninit() -> Self {
        Self {
            mel: dec_mel_t {
                data: core::ptr::null_mut(),
                tmp: 0,
                bits: 0,
                size: 0,
                unstuff: 0,
                k: 0,
                num_runs: 0,
                runs: 0,
            },
            vlc: rev_struct_t {
                data: core::ptr::null_mut(),
                tmp: 0,
                bits: 0,
                size: 0,
                unstuff: 0,
            },
            magsgn: frwd_struct_t {
                data: core::ptr::null(),
                tmp: 0,
                bits: 0,
                unstuff: 0,
                size: 0,
                X: 0,
            },
            sigprop: frwd_struct_t {
                data: core::ptr::null(),
                tmp: 0,
                bits: 0,
                unstuff: 0,
                size: 0,
                X: 0,
            },
            magref: rev_struct_t {
                data: core::ptr::null_mut(),
                tmp: 0,
                bits: 0,
                size: 0,
                unstuff: 0,
            },
            _m: PhantomData,
        }
    }
}
