use crate::openjpeg::*;

extern "C" {
    pub(super) fn floor(_: core::ffi::c_double) -> core::ffi::c_double;

    pub(super) fn memcpy(
        _: *mut core::ffi::c_void,
        _: *const core::ffi::c_void,
        _: usize,
    ) -> *mut core::ffi::c_void;
}

pub type opj_encode_and_deinterleave_h_one_row_fnptr_type = Option<
    unsafe extern "C" fn(
        _: *mut core::ffi::c_void,
        _: *mut core::ffi::c_void,
        _: OPJ_UINT32,
        _: OPJ_BOOL,
    ) -> (),
>;

/* Forward transform, for the vertical pass, processing cols columns */
/* where cols <= NB_ELTS_V8 */
/* Where void* is a OPJ_INT32* for 5x3 and OPJ_FLOAT32* for 9x7 */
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

pub type opj_dwt_t = dwt_local;

// Safe version for parallelization - uses slices instead of raw pointers
pub struct dwt_safe {
    /// number of elements in high pass band
    pub dn: i32,
    /// number of elements in low pass band  
    pub sn: i32,
    /// 0 = start on even coord, 1 = start on odd coord
    pub cas: i32,
}

impl dwt_safe {
    // Safe methods that work with mutable slices instead of raw pointers
    pub(super) fn sn_idx(&self, i: i32) -> i32 {
        i.clamp(0, self.sn - 1)
    }

    pub(super) fn dn_idx(&self, i: i32) -> i32 {
        i.clamp(0, self.dn - 1)
    }

    pub(super) fn s_idx(&self, i: i32) -> usize {
        (i * 2) as usize
    }

    pub(super) fn d_idx(&self, i: i32) -> usize {
        (1 + (i * 2)) as usize
    }

    pub(super) fn s__idx(&self, i: i32) -> usize {
        self.s_idx(self.sn_idx(i))
    }

    pub(super) fn d__idx(&self, i: i32) -> usize {
        self.d_idx(self.dn_idx(i))
    }

    pub(super) fn ss__idx(&self, i: i32) -> usize {
        self.s_idx(self.dn_idx(i))
    }

    pub(super) fn dd__idx(&self, i: i32) -> usize {
        self.d_idx(self.sn_idx(i))
    }
}

#[derive(Copy, Clone)]
pub struct dwt_local {
    pub mem: *mut OPJ_INT32,
    /// number of elements in high pass band
    pub dn: OPJ_INT32,
    /// number of elements in low pass band
    pub sn: OPJ_INT32,
    /// 0 = start on even coord, 1 = start on odd coord
    pub cas: OPJ_INT32,
}

impl dwt_local {
    pub(super) fn sn_idx(&self, i: i32) -> i32 {
        i.clamp(0, self.sn - 1)
    }

    pub(super) fn dn_idx(&self, i: i32) -> i32 {
        i.clamp(0, self.dn - 1)
    }

    pub(super) fn s_idx(&self, i: i32, chunk: isize) -> isize {
        (i * 2) as isize * chunk
    }

    pub(super) fn d_idx(&self, i: i32, chunk: isize) -> isize {
        (1 + (i * 2)) as isize * chunk
    }

    pub(super) fn s__idx(&self, i: i32, chunk: isize) -> isize {
        self.s_idx(self.sn_idx(i), chunk)
    }

    pub(super) fn d__idx(&self, i: i32, chunk: isize) -> isize {
        self.d_idx(self.dn_idx(i), chunk)
    }

    pub(super) fn ss__idx(&self, i: i32, chunk: isize) -> isize {
        self.s_idx(self.dn_idx(i), chunk)
    }

    pub(super) fn dd__idx(&self, i: i32, chunk: isize) -> isize {
        self.d_idx(self.sn_idx(i), chunk)
    }

    pub(super) fn m(&self, i: isize) -> i32 {
        unsafe { *self.mem.offset(i) }
    }

    pub(super) fn m_mut(&self, i: isize) -> &mut i32 {
        unsafe { &mut *self.mem.offset(i) }
    }

    pub(super) fn s(&self, i: i32) -> i32 {
        self.m(self.s_idx(i, 1))
    }

    pub(super) fn d(&self, i: i32) -> i32 {
        self.m(self.d_idx(i, 1))
    }

    pub(super) fn s_mut(&self, i: i32) -> &mut i32 {
        self.m_mut(self.s_idx(i, 1))
    }

    pub(super) fn d_mut(&self, i: i32) -> &mut i32 {
        self.m_mut(self.d_idx(i, 1))
    }

    pub(super) fn s_(&self, i: i32) -> i32 {
        self.m(self.s__idx(i, 1))
    }

    pub(super) fn d_(&self, i: i32) -> i32 {
        self.m(self.d__idx(i, 1))
    }

    pub(super) fn ss_(&self, i: i32) -> i32 {
        self.m(self.ss__idx(i, 1))
    }

    pub(super) fn dd_(&self, i: i32) -> i32 {
        self.m(self.dd__idx(i, 1))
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
