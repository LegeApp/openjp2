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
                    self.buf[d] =
                        self.buf[d].wrapping_sub((self.buf[ss_curr] + self.buf[ss_next] + 2) >> 2);
                }
                for i in win_h_x0..win_h_x1 {
                    let dd_curr = self.dd__idx(i);
                    let dd_prev = self.dd__idx(i - 1);
                    let s = self.s_idx(i);
                    self.buf[s] =
                        self.buf[s].wrapping_add((self.buf[dd_curr] + self.buf[dd_prev]) >> 1);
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

/// Borrowed packed scratch buffer for the irreversible 9-7 inverse DWT.
///
/// The packed layout stores low/high coefficients in alternating group slots:
/// low band at `cas + 2*i`, high band at `(1-cas) + 2*i`. Each group contains
/// `NB_ELTS_V8` lanes used either for row blocks or column blocks.
pub(super) struct V8DwtBufMut<'a> {
    pub wavelet: &'a mut [opj_v8_t],
    /// number of elements in high pass band
    pub dn: i32,
    /// number of elements in low pass band
    pub sn: i32,
    /// 0 = start on even coord, 1 = start on odd coord
    pub cas: i32,
    /// start coord in low pass band
    pub win_l_x0: u32,
    /// end coord in low pass band
    pub win_l_x1: u32,
    /// start coord in high pass band
    pub win_h_x0: u32,
    /// end coord in high pass band
    pub win_h_x1: u32,
}

impl<'a> V8DwtBufMut<'a> {
    pub fn new(wavelet: &'a mut [opj_v8_t], sn: i32, dn: i32, cas: i32) -> Self {
        Self {
            wavelet,
            dn,
            sn,
            cas,
            win_l_x0: 0,
            win_l_x1: sn as u32,
            win_h_x0: 0,
            win_h_x1: dn as u32,
        }
    }

    pub fn with_windows(
        mut self,
        win_l_x0: u32,
        win_l_x1: u32,
        win_h_x0: u32,
        win_h_x1: u32,
    ) -> Self {
        self.win_l_x0 = win_l_x0;
        self.win_l_x1 = win_l_x1;
        self.win_h_x0 = win_h_x0;
        self.win_h_x1 = win_h_x1;
        self
    }

    pub fn set_windows(
        &mut self,
        win_l_x0: u32,
        win_l_x1: u32,
        win_h_x0: u32,
        win_h_x1: u32,
    ) {
        self.win_l_x0 = win_l_x0;
        self.win_l_x1 = win_l_x1;
        self.win_h_x0 = win_h_x0;
        self.win_h_x1 = win_h_x1;
    }

    pub fn scratch_groups(max_len: usize) -> Option<usize> {
        max_len.checked_mul(2)
    }

    pub fn as_f32_slice(&mut self, max_len: usize) -> Option<&mut [f32]> {
        let len = Self::scratch_groups(max_len)? * NB_ELTS_V8 as usize;
        unsafe {
            Some(core::slice::from_raw_parts_mut(self.wavelet.as_mut_ptr() as *mut f32, len))
        }
    }

    #[inline(always)]
    pub fn group_mut(&mut self, group: usize) -> &mut [OPJ_FLOAT32; NB_ELTS_V8 as usize] {
        unsafe { &mut self.wavelet[group].f }
    }

    #[inline(always)]
    pub fn sample_ptr(&mut self, sample: u32) -> *mut OPJ_INT32 {
        self.group_mut(sample as usize).as_mut_ptr() as *mut OPJ_INT32
    }

    #[inline(always)]
    pub fn band_sample_ptr(&mut self, low_band: bool, sample: u32) -> *mut OPJ_INT32 {
        let group = if low_band {
            self.cas as usize + 2 * sample as usize
        } else {
            (1 - self.cas) as usize + 2 * sample as usize
        };
        self.group_mut(group).as_mut_ptr() as *mut OPJ_INT32
    }

    #[inline(always)]
    pub fn band_lane_ptr(
        &mut self,
        low_band: bool,
        sample: u32,
        lane: u32,
    ) -> *mut OPJ_INT32 {
        unsafe { self.band_sample_ptr(low_band, sample).add(lane as usize) }
    }
}

/// Data variant for tile component (i32 or f32, or absent when stored separately)
pub enum DwtCompData<'a> {
    I32(&'a mut [i32]),
    F32(&'a mut [f32]),
    Empty,
}

impl<'a> DwtCompData<'a> {
    pub fn as_mut_ptr(&mut self) -> *mut OPJ_INT32 {
        match self {
            DwtCompData::I32(s) => s.as_mut_ptr(),
            DwtCompData::F32(s) => s.as_mut_ptr() as *mut OPJ_INT32,
            DwtCompData::Empty => std::ptr::null_mut(),
        }
    }
}

/// View over a tile component for DWT operations
pub struct DwtTileCompView<'a> {
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
    /// Partial-decode window bounds (tile-resolution coordinates)
    pub win_x0: u32,
    pub win_y0: u32,
    pub win_x1: u32,
    pub win_y1: u32,
    pub num_resolutions: u32,
    pub resolutions: &'a [opj_tcd_resolution_t],
    pub data: DwtCompData<'a>,
}

impl<'a> DwtTileCompView<'a> {
    /// Returns the last resolution entry, which has the full decoded dimensions
    pub(super) fn max_resolution(&self) -> &opj_tcd_resolution_t {
        &self.resolutions[self.resolutions.len() - 1]
    }
}

/// View for 5-3 integer DWT encode
pub struct DwtTileCompI32View<'a> {
    pub tile: DwtTileCompView<'a>,
}

/// View for 9-7 real DWT encode
pub struct DwtTileCompF32View<'a> {
    pub tile: DwtTileCompView<'a>,
}

/// View for 5-3 integer DWT decode
pub struct DwtDecodeI32View<'a> {
    pub tile: DwtTileCompView<'a>,
    /// Full tile data (whole-tile decode writes here)
    pub data: &'a mut [i32],
    /// Windowed output pointer (partial-decode writes here)
    pub data_win: *mut OPJ_INT32,
}

/// View for 9-7 real DWT decode
pub struct DwtDecodeF32View<'a> {
    pub tile: DwtTileCompView<'a>,
    /// Full tile data (whole-tile decode writes here)
    pub data: &'a mut [f32],
    /// Windowed output pointer (partial-decode writes here)
    pub data_win: *mut OPJ_INT32,
}

/* From table F.4 from the standard */
pub(super) const dwt_alpha: f32 = -1.586_134_3;
pub(super) const dwt_beta: f32 = -0.052980118;
pub(super) const dwt_gamma: f32 = 0.882_911_1;
pub(super) const dwt_delta: f32 = 0.443_506_87;
pub(super) const dwt_K: f32 = 1.230_174_1;
pub(super) const dwt_invK: f32 = 1.0 / 1.230_174_1;

/// Safe wrapper: get max resolution from a slice
pub(super) fn dwt_max_resolution_slice(resolutions: &[opj_tcd_resolution_t]) -> u32 {
    let mut max_resolution = 0u32;
    for resolution in resolutions.iter().skip(1) {
        let width = (resolution.x1 - resolution.x0) as u32;
        let height = (resolution.y1 - resolution.y0) as u32;
        max_resolution = max_resolution.max(width).max(height);
    }
    max_resolution
}

/// Get the span (width, height) of a resolution
pub(super) fn resolution_span(resolution: &opj_tcd_resolution_t) -> (usize, usize) {
    (
        (resolution.x1 - resolution.x0) as usize,
        (resolution.y1 - resolution.y0) as usize,
    )
}

/// Create a tile component view for i32 data from a raw pointer
pub(super) unsafe fn tile_i32_view<'a>(
    tilec: *mut opj_tcd_tilecomp_t,
    num_resolutions: u32,
    data_size: usize,
) -> DwtTileCompView<'a> {
    DwtTileCompView {
        x0: (*tilec).x0 as u32,
        y0: (*tilec).y0 as u32,
        x1: (*tilec).x1 as u32,
        y1: (*tilec).y1 as u32,
        win_x0: (*tilec).win_x0,
        win_y0: (*tilec).win_y0,
        win_x1: (*tilec).win_x1,
        win_y1: (*tilec).win_y1,
        num_resolutions,
        resolutions: std::slice::from_raw_parts((*tilec).resolutions, num_resolutions as usize),
        data: DwtCompData::I32(std::slice::from_raw_parts_mut(
            (*tilec).data as *mut i32,
            data_size,
        )),
    }
}

/// Create a tile component view for f32 data from a raw pointer
pub(super) unsafe fn tile_f32_view<'a>(
    tilec: *mut opj_tcd_tilecomp_t,
    num_resolutions: u32,
    data_size: usize,
) -> DwtTileCompView<'a> {
    DwtTileCompView {
        x0: (*tilec).x0 as u32,
        y0: (*tilec).y0 as u32,
        x1: (*tilec).x1 as u32,
        y1: (*tilec).y1 as u32,
        win_x0: (*tilec).win_x0,
        win_y0: (*tilec).win_y0,
        win_x1: (*tilec).win_x1,
        win_y1: (*tilec).win_y1,
        num_resolutions,
        resolutions: std::slice::from_raw_parts((*tilec).resolutions, num_resolutions as usize),
        data: DwtCompData::F32(std::slice::from_raw_parts_mut(
            (*tilec).data as *mut f32,
            data_size,
        )),
    }
}

/// Constructor for 5-3 integer DWT encode view
pub(crate) unsafe fn make_dwt_encode_i32_view<'a>(
    tilec: *mut opj_tcd_tilecomp_t,
) -> DwtTileCompI32View<'a> {
    let numres = (*tilec).numresolutions as usize;
    DwtTileCompI32View {
        tile: DwtTileCompView {
            x0: (*tilec).x0 as u32,
            y0: (*tilec).y0 as u32,
            x1: (*tilec).x1 as u32,
            y1: (*tilec).y1 as u32,
            win_x0: (*tilec).win_x0,
            win_y0: (*tilec).win_y0,
            win_x1: (*tilec).win_x1,
            win_y1: (*tilec).win_y1,
            num_resolutions: (*tilec).numresolutions,
            resolutions: std::slice::from_raw_parts((*tilec).resolutions, numres),
            data: DwtCompData::Empty,
        },
    }
}

/// Constructor for 9-7 real DWT encode view
pub(crate) unsafe fn make_dwt_encode_f32_view<'a>(
    tilec: *mut opj_tcd_tilecomp_t,
) -> DwtTileCompF32View<'a> {
    let numres = (*tilec).numresolutions as usize;
    DwtTileCompF32View {
        tile: DwtTileCompView {
            x0: (*tilec).x0 as u32,
            y0: (*tilec).y0 as u32,
            x1: (*tilec).x1 as u32,
            y1: (*tilec).y1 as u32,
            win_x0: (*tilec).win_x0,
            win_y0: (*tilec).win_y0,
            win_x1: (*tilec).win_x1,
            win_y1: (*tilec).win_y1,
            num_resolutions: (*tilec).numresolutions,
            resolutions: std::slice::from_raw_parts((*tilec).resolutions, numres),
            data: DwtCompData::Empty,
        },
    }
}

/// Constructor for 5-3 integer DWT decode view
pub(crate) unsafe fn make_dwt_decode_i32_view<'a>(
    tilec: *mut opj_tcd_tilecomp_t,
    numres: u32,
) -> DwtDecodeI32View<'a> {
    let w = ((*tilec).x1 - (*tilec).x0) as usize;
    let h = ((*tilec).y1 - (*tilec).y0) as usize;
    DwtDecodeI32View {
        tile: DwtTileCompView {
            x0: (*tilec).x0 as u32,
            y0: (*tilec).y0 as u32,
            x1: (*tilec).x1 as u32,
            y1: (*tilec).y1 as u32,
            win_x0: (*tilec).win_x0,
            win_y0: (*tilec).win_y0,
            win_x1: (*tilec).win_x1,
            win_y1: (*tilec).win_y1,
            num_resolutions: numres,
            resolutions: std::slice::from_raw_parts((*tilec).resolutions, numres as usize),
            data: DwtCompData::Empty,
        },
        data: std::slice::from_raw_parts_mut((*tilec).data as *mut i32, w * h),
        data_win: (*tilec).data_win,
    }
}

/// Constructor for 9-7 real DWT decode view (transitional: wraps raw pointer)
pub(crate) unsafe fn make_dwt_decode_f32_view<'a>(
    tilec: *mut opj_tcd_tilecomp_t,
    numres: u32,
) -> DwtDecodeF32View<'a> {
    let tile = DwtTileCompView {
        x0: (*tilec).x0 as u32,
        y0: (*tilec).y0 as u32,
        x1: (*tilec).x1 as u32,
        y1: (*tilec).y1 as u32,
        win_x0: (*tilec).win_x0,
        win_y0: (*tilec).win_y0,
        win_x1: (*tilec).win_x1,
        win_y1: (*tilec).win_y1,
        num_resolutions: numres,
        resolutions: std::slice::from_raw_parts((*tilec).resolutions, numres as usize),
        data: DwtCompData::Empty,
    };
    let max_res = tile.max_resolution();
    let data_len = ((max_res.x1 - max_res.x0) as usize) * ((max_res.y1 - max_res.y0) as usize);
    DwtDecodeF32View {
        tile,
        data: std::slice::from_raw_parts_mut((*tilec).data as *mut f32, data_len),
        data_win: (*tilec).data_win,
    }
}

pub(super) fn opj_dwt_max_resolution(
    mut r: *mut opj_tcd_resolution_t,
    mut i: OPJ_UINT32,
) -> OPJ_UINT32 {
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
