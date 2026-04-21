use crate::openjpeg::*;

extern "C" {
    pub(super) fn floor(_: core::ffi::c_double) -> core::ffi::c_double;

    pub(super) fn memcpy(
        _: *mut core::ffi::c_void,
        _: *const core::ffi::c_void,
        _: usize,
    ) -> *mut core::ffi::c_void;
}

// ============================================================================
// DWT Transform Dispatch (replaces function pointers with enum)
// ============================================================================

/// Specifies which DWT transform variant to use during encode
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum DwtTransform {
    /// 5-3 integer transform (lossless)
    Integer53,
    /// 9-7 float transform (lossy)
    Real97,
}

// ============================================================================
// Legacy function pointer types (deprecated, kept for transition)
// ============================================================================

#[deprecated(note = "Use DwtTransform enum instead")]
pub type opj_encode_and_deinterleave_h_one_row_fnptr_type = Option<
    unsafe extern "C" fn(
        _: *mut core::ffi::c_void,
        _: *mut core::ffi::c_void,
        _: OPJ_UINT32,
        _: OPJ_BOOL,
    ) -> (),
>;

#[deprecated(note = "Use DwtTransform enum instead")]
pub type opj_encode_and_deinterleave_v_fnptr_type = Option<
    unsafe extern "C" fn(
        _: *mut core::ffi::c_void,
        _: *mut core::ffi::c_void,
        _: OPJ_UINT32,
        _: OPJ_BOOL,
        _: OPJ_UINT32,
        _: OPJ_UINT32,
    ) -> (),
>;

/* * @name Local data structures */
/*@{*/

pub const VREG_INT_COUNT: usize = 4;

pub const PARALLEL_COLS_53: usize = 2 * VREG_INT_COUNT;

/// Borrowed view over an interleaved wavelet scratch buffer.
/// This is the primary DWT state type — it borrows scratch memory
/// and provides safe indexed access for the 5-3 integer transform.
pub struct DwtBuf<'a> {
    pub buf: &'a mut [i32],
    /// number of elements in high pass band
    pub dn: i32,
    /// number of elements in low pass band
    pub sn: i32,
    /// 0 = start on even coord, 1 = start on odd coord
    pub cas: i32,
}

impl<'a> DwtBuf<'a> {
    pub fn new(buf: &'a mut [i32], sn: i32, dn: i32, cas: i32) -> Self {
        Self { buf, sn, dn, cas }
    }

    #[inline(always)]
    fn sn_idx(&self, i: i32) -> i32 {
        i.clamp(0, self.sn - 1)
    }

    #[inline(always)]
    fn dn_idx(&self, i: i32) -> i32 {
        i.clamp(0, self.dn - 1)
    }

    #[inline(always)]
    pub(super) fn s_idx(&self, i: i32) -> usize {
        (self.cas + 2 * i) as usize
    }

    #[inline(always)]
    pub(super) fn d_idx(&self, i: i32) -> usize {
        (1 - self.cas + 2 * i) as usize
    }

    #[inline(always)]
    fn s__idx(&self, i: i32) -> usize {
        self.s_idx(self.sn_idx(i))
    }

    #[inline(always)]
    fn d__idx(&self, i: i32) -> usize {
        self.d_idx(self.dn_idx(i))
    }

    #[inline(always)]
    fn ss__idx(&self, i: i32) -> usize {
        self.s_idx(self.dn_idx(i))
    }

    #[inline(always)]
    fn dd__idx(&self, i: i32) -> usize {
        self.d_idx(self.sn_idx(i))
    }

    /// Inverse 5-3 wavelet transform in 1-D (safe, slice-based)
    pub(super) fn decode_1(&mut self) {
        if self.cas == 0 {
            if self.dn > 0 || self.sn > 1 {
                for i in 0..self.sn {
                    let d_prev = self.d__idx(i - 1);
                    let d_curr = self.d__idx(i);
                    let s = self.s_idx(i);
                    let val = (self.buf[d_prev] + self.buf[d_curr] + 2) >> 2;
                    self.buf[s] = self.buf[s].wrapping_sub(val);
                }
                for i in 0..self.dn {
                    let s_curr = self.s__idx(i);
                    let s_next = self.s__idx(i + 1);
                    let d = self.d_idx(i);
                    let val = (self.buf[s_curr] + self.buf[s_next]) >> 1;
                    self.buf[d] = self.buf[d].wrapping_add(val);
                }
            }
        } else {
            if self.sn == 0 && self.dn == 1 {
                self.buf[self.s_idx(0)] /= 2;
            } else {
                for i in 0..self.sn {
                    let ss_curr = self.ss__idx(i);
                    let ss_next = self.ss__idx(i + 1);
                    let d = self.d_idx(i);
                    let val = (self.buf[ss_curr] + self.buf[ss_next] + 2) >> 2;
                    self.buf[d] = self.buf[d].wrapping_sub(val);
                }
                for i in 0..self.dn {
                    let dd_curr = self.dd__idx(i);
                    let dd_prev = self.dd__idx(i - 1);
                    let s = self.s_idx(i);
                    let val = (self.buf[dd_curr] + self.buf[dd_prev]) >> 1;
                    self.buf[s] = self.buf[s].wrapping_add(val);
                }
            }
        }
    }

    /// Partial inverse 5-3 wavelet transform in 1-D (windowed, safe)
    pub(super) fn decode_partial_1(
        &mut self,
        win_l_x0: i32,
        win_l_x1: i32,
        win_h_x0: i32,
        win_h_x1: i32,
    ) {
        if self.cas == 0 {
            if self.dn > 0 || self.sn > 1 {
                for i in win_l_x0..win_l_x1 {
                    let d_prev = self.d__idx(i - 1);
                    let d_curr = self.d__idx(i);
                    let s = self.s_idx(i);
                    let val = (self.buf[d_prev] + self.buf[d_curr] + 2) >> 2;
                    self.buf[s] = self.buf[s].wrapping_sub(val);
                }
                for i in win_h_x0..win_h_x1 {
                    let s_curr = self.s__idx(i);
                    let s_next = self.s__idx(i + 1);
                    let d = self.d_idx(i);
                    let val = (self.buf[s_curr] + self.buf[s_next]) >> 1;
                    self.buf[d] = self.buf[d].wrapping_add(val);
                }
            }
        } else {
            if self.sn == 0 && self.dn == 1 {
                self.buf[self.s_idx(0)] /= 2;
            } else {
                for i in win_l_x0..win_l_x1 {
                    let ss_curr = self.ss__idx(i);
                    let ss_next = self.ss__idx(i + 1);
                    let d = self.d_idx(i);
                    self.buf[d] = self.buf[d].wrapping_sub(
                        (self.buf[ss_curr] + self.buf[ss_next] + 2) >> 2,
                    );
                }
                for i in win_h_x0..win_h_x1 {
                    let dd_curr = self.dd__idx(i);
                    let dd_prev = self.dd__idx(i - 1);
                    let s = self.s_idx(i);
                    self.buf[s] = self.buf[s].wrapping_add(
                        (self.buf[dd_curr] + self.buf[dd_prev]) >> 1,
                    );
                }
            }
        }
    }

    /// Partial inverse 5-3 wavelet for parallel (multi-column, stride=4) paths
    pub(super) fn decode_partial_1_parallel(
        &mut self,
        win_l_x0: i32,
        win_l_x1: i32,
        win_h_x0: i32,
        win_h_x1: i32,
    ) {
        let chunk: usize = 4;
        if self.cas == 0 {
            if self.dn > 0 || self.sn > 1 {
                for i in win_l_x0..win_l_x1 {
                    let s_base = (self.cas + 2 * i) as usize * chunk;
                    let d0_idx = self.dn_idx(i - 1);
                    let d0_base = (1 - self.cas + 2 * d0_idx) as usize * chunk;
                    let d1_idx = self.dn_idx(i);
                    let d1_base = (1 - self.cas + 2 * d1_idx) as usize * chunk;
                    for off in 0..chunk {
                        let val = self.buf[s_base + off].wrapping_sub(
                            self.buf[d0_base + off]
                                .wrapping_add(self.buf[d1_base + off])
                                .wrapping_add(2)
                                >> 2,
                        );
                        self.buf[s_base + off] = val;
                    }
                }
                for i in win_h_x0..win_h_x1 {
                    let d_base = (1 - self.cas + 2 * i) as usize * chunk;
                    let s0_idx = self.sn_idx(i);
                    let s0_base = (self.cas + 2 * s0_idx) as usize * chunk;
                    let s1_idx = self.sn_idx(i + 1);
                    let s1_base = (self.cas + 2 * s1_idx) as usize * chunk;
                    for off in 0..chunk {
                        let val = self.buf[d_base + off].wrapping_add(
                            self.buf[s0_base + off].wrapping_add(self.buf[s1_base + off]) >> 1,
                        );
                        self.buf[d_base + off] = val;
                    }
                }
            }
        } else {
            if self.sn == 0 && self.dn == 1 {
                let s_base = (1 - self.cas) as usize * chunk;
                for off in 0..chunk {
                    self.buf[s_base + off] /= 2;
                }
            } else {
                for i in win_l_x0..win_l_x1 {
                    let d_base = (1 - self.cas + 2 * i) as usize * chunk;
                    let s0_idx = self.dn_idx(i);
                    let s0_base = (self.cas + 2 * s0_idx) as usize * chunk;
                    let s1_idx = self.dn_idx(i + 1);
                    let s1_base = (self.cas + 2 * s1_idx) as usize * chunk;
                    for off in 0..chunk {
                        let val = self.buf[d_base + off].wrapping_sub(
                            self.buf[s0_base + off]
                                .wrapping_add(self.buf[s1_base + off])
                                .wrapping_add(2)
                                >> 2,
                        );
                        self.buf[d_base + off] = val;
                    }
                }
                for i in win_h_x0..win_h_x1 {
                    let s_base = (self.cas + 2 * i) as usize * chunk;
                    let d0_idx = self.sn_idx(i);
                    let d0_base = (1 - self.cas + 2 * d0_idx) as usize * chunk;
                    let d1_idx = self.sn_idx(i - 1);
                    let d1_base = (1 - self.cas + 2 * d1_idx) as usize * chunk;
                    for off in 0..chunk {
                        let val = self.buf[s_base + off].wrapping_add(
                            self.buf[d0_base + off].wrapping_add(self.buf[d1_base + off]) >> 1,
                        );
                        self.buf[s_base + off] = val;
                    }
                }
            }
        }
    }
}

pub const NB_ELTS_V8: u32 = 8;
#[repr(C)]
#[derive(Copy, Clone)]
pub union opj_v8_t {
    pub f: [OPJ_FLOAT32; NB_ELTS_V8 as usize],
}

pub type opj_v8dwt_t = v8dwt_local;
#[repr(C)]
#[derive(Copy, Clone)]
pub struct v8dwt_local {
    pub wavelet: *mut opj_v8_t,
    /// number of elements in high pass band
    pub dn: OPJ_INT32,
    /// number of elements in low pass band
    pub sn: OPJ_INT32,
    /// 0 = start on even coord, 1 = start on odd coord
    pub cas: OPJ_INT32,
    /// start coord in low pass band
    pub win_l_x0: OPJ_UINT32,
    /// end coord in low pass band
    pub win_l_x1: OPJ_UINT32,
    /// start coord in high pass band
    pub win_h_x0: OPJ_UINT32,
    /// end coord in high pass band
    pub win_h_x1: OPJ_UINT32,
}

/* From table F.4 from the standard */
pub(super) const opj_dwt_alpha: f32 = -1.586_134_3;
pub(super) const opj_dwt_beta: f32 = -0.052980118;
pub(super) const opj_dwt_gamma: f32 = 0.882_911_1;
pub(super) const opj_dwt_delta: f32 = 0.443_506_87;
pub(super) const opj_K: f32 = 1.230_174_1;
pub(super) const opj_invK: f32 = 1.0 / 1.230_174_1;



pub(super) fn opj_dwt_max_resolution(mut r: *mut opj_tcd_resolution_t, mut i: OPJ_UINT32) -> OPJ_UINT32 {
    unsafe {
        let mut mr = 0 as OPJ_UINT32;
        let mut w: OPJ_UINT32 = 0;
        loop {
            i = i.wrapping_sub(1);
            if i == 0 {
                break;
            }
            r = r.offset(1);
            w = ((*r).x1 - (*r).x0) as OPJ_UINT32;
            if mr < w {
                mr = w
            }
            w = ((*r).y1 - (*r).y0) as OPJ_UINT32;
            if mr < w {
                mr = w
            }
        }
        mr
    }
}
