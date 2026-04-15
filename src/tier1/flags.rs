//! Packed significance / visit flags for Tier-1 (one `u32` per four vertical samples).

use crate::foundation::consts::*;
use crate::openjpeg::*;

#[derive(Default)]
pub(crate) struct FlagGrid {
    pub(crate) words: Vec<opj_flag_t>,
    pub(crate) stride: usize,
    pub(crate) width: u32,
    pub(crate) height: u32,
}

impl FlagGrid {
    /// HTJ2K Tier-1 path uses a different packed flag buffer size; only resize the word slab.
    pub(crate) fn resize_words_only(&mut self, len: usize) {
        if self.words.len() != len {
            self.words = vec![0; len];
        } else {
            self.words.fill(0);
        }
        self.stride = 0;
        self.width = 0;
        self.height = 0;
    }

    /// Resize and initialize borders to match `opj_t1_allocate_buffers` flag-plane setup.
    pub(crate) fn reset(&mut self, w: u32, h: u32) {
        assert!(w <= 1024);
        assert!(h <= 1024);
        assert!(w.wrapping_mul(h) <= 4096);

        let flags_stride = w.wrapping_add(2) as usize;
        let flags_height = h.wrapping_add(3).wrapping_div(4);
        let flagslen = flags_height
            .wrapping_add(2)
            .wrapping_mul(w.wrapping_add(2)) as usize;

        self.words.clear();
        self.words.resize(flagslen, 0);
        self.stride = flags_stride;
        self.width = w;
        self.height = h;

        for x in 0..flags_stride {
            self.words[x] = T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3;
        }
        let bottom_row = flags_height.wrapping_add(1).wrapping_mul(w.wrapping_add(2)) as usize;
        for x in 0..flags_stride {
            self.words[bottom_row + x] = T1_PI_0 | T1_PI_1 | T1_PI_2 | T1_PI_3;
        }
        if h % 4 != 0 {
            let p = flags_height.wrapping_mul(w.wrapping_add(2)) as usize;
            let v = if h % 4 == 1 {
                T1_PI_1 | T1_PI_2 | T1_PI_3
            } else if h % 4 == 2 {
                T1_PI_2 | T1_PI_3
            } else if h % 4 == 3 {
                T1_PI_3
            } else {
                0
            };
            for x in 0..flags_stride {
                self.words[p + x] = v;
            }
        }
    }

    #[inline]
    pub(crate) fn word_index_sample(&self, x: u32, y: u32) -> usize {
        y.wrapping_div(4)
            .wrapping_add(1) as usize
            * self.stride
            + x.wrapping_add(1) as usize
    }

    #[inline]
    pub(crate) fn start_mqc_flag_index(&self, flags_stride: u32) -> usize {
        flags_stride as usize + 1
    }
}

/// Update significance neighbours after a sample becomes significant (`fc` = center flag word).
#[inline]
pub(crate) fn update_flags_words(
    words: &mut [opj_flag_t],
    stride: usize,
    fc: usize,
    ci: u32,
    sign: u32,
    vsc: u32,
) {
    words[fc - 1] |= T1_SIGMA_5 << (3_u32.wrapping_mul(ci));
    words[fc] |= ((sign << T1_CHI_1_I) | T1_SIGMA_4) << (3_u32.wrapping_mul(ci));
    words[fc + 1] |= T1_SIGMA_3 << (3_u32.wrapping_mul(ci));

    if ci == 0 && vsc == 0 {
        let north = fc - stride;
        words[north] |= (sign << T1_CHI_5_I) | T1_SIGMA_16;
        words[north - 1] |= T1_SIGMA_17;
        words[north + 1] |= T1_SIGMA_15;
    }

    if ci == 3 {
        let south = fc + stride;
        words[south] |= (sign << T1_CHI_0_I) | T1_SIGMA_1;
        words[south - 1] |= T1_SIGMA_2;
        words[south + 1] |= T1_SIGMA_0;
    }
}
