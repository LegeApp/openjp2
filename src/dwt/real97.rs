use crate::foundation::math::*;
use crate::openjpeg::*;
use crate::numeric::sparse_array::*;
use crate::malloc::*;
use super::types::*;

extern "C" {
    fn floor(_: core::ffi::c_double) -> core::ffi::c_double;
    fn memcpy(
        _: *mut core::ffi::c_void,
        _: *const core::ffi::c_void,
        _: usize,
    ) -> *mut core::ffi::c_void;
}
use super::partial::*;
use super::layout::*;

// ============================================================================
// Safe scalar forward 9-7 DWT kernels
// ============================================================================

/// Safe version: Scale interleaved low/high coefficients
/// Replaces pointer arithmetic with slice indexing
fn encode_step1_combined_safe(
    buf: &mut [f32],
    iters_c1: usize,
    iters_c2: usize,
    c1: f32,
    c2: f32,
) {
    debug_assert!((iters_c1 as i32 - iters_c2 as i32).abs() <= 1);

    let iters_common = iters_c1.min(iters_c2);

    // Process pairs: buf[2*i] *= c1, buf[2*i+1] *= c2
    for i in 0..iters_common {
        buf[2 * i] *= c1;
        buf[2 * i + 1] *= c2;
    }

    // Handle odd coefficient if one side has one extra
    if iters_common < iters_c1 {
        buf[2 * iters_common] *= c1;
    } else if iters_common < iters_c2 {
        buf[2 * iters_common + 1] *= c2;
    }
}

/// Safe version: Lifting step update from neighbors
/// Direct translation of C pointer walk to safe indexing.
/// C signature: encode_step2(fl, fw, end, m, c)
/// where fw starts at b+1, and the loop updates fw[-1] based on neighbors.
fn encode_step2_safe(
    buf: &mut [f32],
    fl_start: usize,  // "fl" pointer initial position
    fw_start: usize,  // "fw" pointer initial position (typically b + 1)
    end: usize,
    m: usize,
    c: f32,
) {
    let imax = end.min(m);
    let mut fl = fl_start;
    let mut fw = fw_start;

    if imax > 0 {
        // First update
        buf[fw - 1] += (buf[fl] + buf[fw]) * c;
        fw += 2;

        // Main loop
        for _i in 1..imax {
            buf[fw - 1] += (buf[fw - 2] + buf[fw]) * c;
            fw += 2;
        }
    }

    // Tail case
    if m < end {
        debug_assert!(m + 1 == end);
        buf[fw - 1] += 2.0 * buf[fw - 2] * c;
    }
}

/// Safe version: Full forward 9-7 transform in 1-D
fn encode_1_real_safe(buf: &mut [f32], dn: usize, sn: usize, cas: usize) {
    assert!(dn + sn > 1);



    let (a, b) = if cas == 0 { (0, 1) } else { (1, 0) };

    // Four lifting steps with alpha, beta, gamma, delta constants
    encode_step2_safe(buf, a, b + 1, dn, (dn as i32).min(sn as i32 - b as i32).max(0) as usize, opj_dwt_alpha);
    encode_step2_safe(buf, b, a + 1, sn, (sn as i32).min(dn as i32 - a as i32).max(0) as usize, opj_dwt_beta);
    encode_step2_safe(buf, a, b + 1, dn, (dn as i32).min(sn as i32 - b as i32).max(0) as usize, opj_dwt_gamma);
    encode_step2_safe(buf, b, a + 1, sn, (sn as i32).min(dn as i32 - a as i32).max(0) as usize, opj_dwt_delta);

    // Final scaling step
    if a == 0 {
        encode_step1_combined_safe(buf, sn, dn, opj_invK, opj_K);
    } else {
        encode_step1_combined_safe(buf, dn, sn, opj_K, opj_invK);
    }
}

/// Safe version: Horizontal row encode with deinterleave
fn encode_and_deinterleave_h_one_row_real_safe(
    row: &mut [f32],
    tmp: &mut [f32],
    width: usize,
    even: bool,
) {
    if width == 1 {
        return;
    }

    let sn = (width + if even { 1 } else { 0 }) >> 1;
    let dn = width - sn;
    let cas = if even { 0 } else { 1 };

    // Copy row to temp buffer
    tmp[..width].copy_from_slice(&row[..width]);

    // Forward transform in place
    encode_1_real_safe(&mut tmp[..width], dn, sn, cas);

    // Deinterleave: low coefficients first, then high
    deinterleave_h_f32(&tmp[..width], &mut row[..width], dn, sn, cas);
}

/// Safe float deinterleave: separate interleaved buffer into low/high bands
/// Input: interleaved buffer [a0, b0, a1, b1, ...] where cas determines which is low/high
/// Output: [low0, low1, ..., high0, high1, ...]
fn deinterleave_h_f32(src: &[f32], dst: &mut [f32], dn: usize, sn: usize, cas: usize) {
    // Copy low-pass coefficients (every 2nd element starting at cas)
    for i in 0..sn {
        dst[i] = src[cas + 2 * i];
    }
    // Copy high-pass coefficients (every 2nd element starting at 1-cas)
    for i in 0..dn {
        dst[sn + i] = src[(1 - cas) + 2 * i];
    }
}

// ============================================================================
// Legacy unsafe wrappers (for C ABI compatibility during transition)
// ============================================================================

// Legacy wrapper: delegates to safe version
pub(super) fn opj_dwt_encode_step1_combined(
    fw: *mut OPJ_FLOAT32,
    iters_c1: OPJ_UINT32,
    iters_c2: OPJ_UINT32,
    c1: OPJ_FLOAT32,
    c2: OPJ_FLOAT32,
) {
    unsafe {
        let len = ((iters_c1.max(iters_c2) * 2) as usize).max(1);
        let buf = std::slice::from_raw_parts_mut(fw, len);
        encode_step1_combined_safe(buf, iters_c1 as usize, iters_c2 as usize, c1, c2);
    }
}

// Legacy wrapper: delegates to safe version
pub(super) fn opj_dwt_encode_step2(
    fl: *mut OPJ_FLOAT32,
    fw: *mut OPJ_FLOAT32,
    end: OPJ_UINT32,
    m: OPJ_UINT32,
    c: OPJ_FLOAT32,
) {
    unsafe {
        // fl and fw point into the same interleaved buffer
        // We need to find the base and calculate relative indices
        let base = fl.min(fw);

        // Calculate offsets from base (in elements, not bytes)
        let fl_idx = fl.offset_from(base) as usize;
        let fw_idx = fw.offset_from(base) as usize;

        // Buffer length: fw can advance by 2*(m or end), need room for that plus tail case
        let max_offset = fw_idx + 2 * end.max(m) as usize + 2;
        let buf = std::slice::from_raw_parts_mut(base, max_offset);

        encode_step2_safe(buf, fl_idx, fw_idx, end as usize, m as usize, c);
    }
}
/* *
Forward 9-7 wavelet transform in 1-D
Legacy wrapper: delegates to safe version
*/
pub(super) fn opj_dwt_encode_1_real(
    aIn: *mut core::ffi::c_void,
    dn: OPJ_INT32,
    sn: OPJ_INT32,
    cas: OPJ_INT32,
) {
    unsafe {
        let len = (dn + sn) as usize;
        let buf = std::slice::from_raw_parts_mut(aIn as *mut f32, len);
        encode_1_real_safe(buf, dn as usize, sn as usize, cas as usize);
    }
}

/* *
Horizontal row encode with deinterleave
Legacy wrapper: delegates to safe version
*/
pub(super) unsafe extern "C" fn opj_dwt_encode_and_deinterleave_h_one_row_real(
    rowIn: *mut core::ffi::c_void,
    tmpIn: *mut core::ffi::c_void,
    width: OPJ_UINT32,
    even: OPJ_BOOL,
) {
    let width = width as usize;
    let row = std::slice::from_raw_parts_mut(rowIn as *mut f32, width);
    let tmp = std::slice::from_raw_parts_mut(tmpIn as *mut f32, width);
    encode_and_deinterleave_h_one_row_real_safe(row, tmp, width, even != 0);
}

/* * Fetch up to cols <= NB_ELTS_V8 for each line, and put them in tmpOut */
/* that has a NB_ELTS_V8 interleave factor. */

pub(super) fn opj_v8dwt_encode_step1(mut fw: *mut OPJ_FLOAT32, mut end: OPJ_UINT32, cst: OPJ_FLOAT32) {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut c: OPJ_UINT32 = 0;
        i = 0 as OPJ_UINT32;
        while i < end {
            c = 0 as OPJ_UINT32;
            while c < NB_ELTS_V8 {
                let fresh46 = &mut (*fw.offset((i * 2 * NB_ELTS_V8 + c) as isize));
                *fresh46 *= cst;
                c += 1
            }
            i += 1
        }
    }
}

pub(super) fn opj_v8dwt_encode_step2(
    mut fl: *mut OPJ_FLOAT32,
    mut fw: *mut OPJ_FLOAT32,
    mut end: OPJ_UINT32,
    mut m: OPJ_UINT32,
    mut cst: OPJ_FLOAT32,
) {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut imax = opj_uint_min(end, m);
        let mut c: OPJ_INT32 = 0;
        if imax > 0u32 {
            c = 0;
            while c < NB_ELTS_V8 as i32 {
                let fresh47 = &mut (*fw.offset((-(NB_ELTS_V8 as i32) + c) as isize));
                *fresh47 += (*fl.offset((0 * NB_ELTS_V8 as i32 + c) as isize)
                    + *fw.offset((0 * NB_ELTS_V8 as i32 + c) as isize))
                    * cst;
                c += 1
            }
            fw = fw.offset((2 * NB_ELTS_V8 as i32) as isize);
            i = 1 as OPJ_UINT32;
            while i < imax {
                c = 0;
                while c < NB_ELTS_V8 as i32 {
                    let fresh48 = &mut (*fw.offset((-(NB_ELTS_V8 as i32) + c) as isize));
                    *fresh48 += (*fw.offset((-2 * NB_ELTS_V8 as i32 + c) as isize)
                        + *fw.offset((0 * NB_ELTS_V8 as i32 + c) as isize))
                        * cst;
                    c += 1
                }
                fw = fw.offset((2 * NB_ELTS_V8 as i32) as isize);
                i += 1;
            }
        }
        if m < end {
            assert!(m.wrapping_add(1u32) == end);
            c = 0;
            while c < NB_ELTS_V8 as i32 {
                let fresh49 = &mut (*fw.offset((-(NB_ELTS_V8 as i32) + c) as isize));
                *fresh49 += 2 as core::ffi::c_float
                    * *fw.offset((-2 * NB_ELTS_V8 as i32 + c) as isize)
                    * cst;
                c += 1
            }
        };
    }
}

/* Forward 9-7 transform, for the vertical pass, processing cols columns */
/* where cols <= NB_ELTS_V8 */
pub(super) unsafe extern "C" fn opj_dwt_encode_and_deinterleave_v_real(
    mut arrayIn: *mut core::ffi::c_void,
    mut tmpIn: *mut core::ffi::c_void,
    mut height: OPJ_UINT32,
    mut even: OPJ_BOOL,
    mut stride_width: OPJ_UINT32,
    mut cols: OPJ_UINT32,
) {
    let mut array = arrayIn as *mut OPJ_FLOAT32;
    let mut tmp = tmpIn as *mut OPJ_FLOAT32;
    let sn = (height.wrapping_add(if even != 0 { 1 } else { 0 }) >> 1i32) as OPJ_INT32;
    let dn = height.wrapping_sub(sn as OPJ_UINT32) as OPJ_INT32;
    let mut a: OPJ_INT32 = 0;
    let mut b: OPJ_INT32 = 0;
    if height == 1u32 {
        return;
    }
    opj_dwt_fetch_cols_vertical_pass(arrayIn, tmpIn, height, stride_width, cols);
    if even != 0 {
        a = 0i32;
        b = 1i32
    } else {
        a = 1i32;
        b = 0i32
    }
    opj_v8dwt_encode_step2(
        tmp.offset((a * NB_ELTS_V8 as i32) as isize),
        tmp.offset(((b + 1i32) * NB_ELTS_V8 as i32) as isize),
        dn as OPJ_UINT32,
        opj_int_min(dn, sn - b) as OPJ_UINT32,
        opj_dwt_alpha,
    );
    opj_v8dwt_encode_step2(
        tmp.offset((b * NB_ELTS_V8 as i32) as isize),
        tmp.offset(((a + 1i32) * NB_ELTS_V8 as i32) as isize),
        sn as OPJ_UINT32,
        opj_int_min(sn, dn - a) as OPJ_UINT32,
        opj_dwt_beta,
    );
    opj_v8dwt_encode_step2(
        tmp.offset((a * NB_ELTS_V8 as i32) as isize),
        tmp.offset(((b + 1i32) * NB_ELTS_V8 as i32) as isize),
        dn as OPJ_UINT32,
        opj_int_min(dn, sn - b) as OPJ_UINT32,
        opj_dwt_gamma,
    );
    opj_v8dwt_encode_step2(
        tmp.offset((b * NB_ELTS_V8 as i32) as isize),
        tmp.offset(((a + 1i32) * NB_ELTS_V8 as i32) as isize),
        sn as OPJ_UINT32,
        opj_int_min(sn, dn - a) as OPJ_UINT32,
        opj_dwt_delta,
    );
    opj_v8dwt_encode_step1(
        tmp.offset((b * NB_ELTS_V8 as i32) as isize),
        dn as OPJ_UINT32,
        opj_K,
    );
    opj_v8dwt_encode_step1(
        tmp.offset((a * NB_ELTS_V8 as i32) as isize),
        sn as OPJ_UINT32,
        opj_invK,
    );
    if cols == NB_ELTS_V8 {
        opj_dwt_deinterleave_v_cols(
            tmp as *mut OPJ_INT32,
            array as *mut OPJ_INT32,
            dn,
            sn,
            stride_width,
            if even != 0 { 0i32 } else { 1i32 },
            NB_ELTS_V8,
        );
    } else {
        opj_dwt_deinterleave_v_cols(
            tmp as *mut OPJ_INT32,
            array as *mut OPJ_INT32,
            dn,
            sn,
            stride_width,
            if even != 0 { 0i32 } else { 1i32 },
            cols,
        );
    };
}

/* <summary>                            */
/* Forward 5-3 wavelet transform in 2-D. */
/* </summary>                           */
#[inline]

pub(super) fn opj_v8dwt_interleave_h(
    mut dwt: &opj_v8dwt_t,
    mut a: *mut OPJ_FLOAT32,
    mut width: OPJ_UINT32,
    mut remaining_height: OPJ_UINT32,
) {
    unsafe {
        let mut bi = (*dwt).wavelet.offset((*dwt).cas as isize) as *mut OPJ_FLOAT32;
        let mut i: OPJ_UINT32 = 0;
        let mut k: OPJ_UINT32 = 0;
        let mut x0 = (*dwt).win_l_x0;
        let mut x1 = (*dwt).win_l_x1;
        k = 0 as OPJ_UINT32;
        while k < 2u32 {
            if remaining_height >= NB_ELTS_V8
                && a as OPJ_SIZE_T & 0xf == 0
                && bi as OPJ_SIZE_T & 0xf == 0
            {
                /* Fast code path */
                i = x0;
                while i < x1 {
                    let mut j = i;
                    let mut dst = bi.offset((i * 2 * NB_ELTS_V8) as isize);
                    *dst.offset(0) = *a.offset(j as isize);
                    j += width;
                    *dst.offset(1) = *a.offset(j as isize);
                    j += width;
                    *dst.offset(2) = *a.offset(j as isize);
                    j += width;
                    *dst.offset(3) = *a.offset(j as isize);
                    j += width;
                    *dst.offset(4) = *a.offset(j as isize);
                    j += width;
                    *dst.offset(5) = *a.offset(j as isize);
                    j += width;
                    *dst.offset(6) = *a.offset(j as isize);
                    j += width;
                    *dst.offset(7) = *a.offset(j as isize);
                    i += 1;
                }
            } else {
                /* Slow code path */
                i = x0;
                while i < x1 {
                    let mut j = i;
                    let mut dst = bi.offset((i * 2 * NB_ELTS_V8) as isize);
                    *dst.offset(0) = *a.offset(j as isize);
                    j += width;
                    if remaining_height != 1u32 {
                        *dst.offset(1) = *a.offset(j as isize);
                        j += width;
                        if remaining_height != 2u32 {
                            *dst.offset(2) = *a.offset(j as isize);
                            j += width;
                            if remaining_height != 3u32 {
                                *dst.offset(3) = *a.offset(j as isize);
                                j += width;
                                if remaining_height != 4u32 {
                                    *dst.offset(4) = *a.offset(j as isize);
                                    j += width;
                                    if remaining_height != 5u32 {
                                        *dst.offset(5) = *a.offset(j as isize);
                                        j += width;
                                        if remaining_height != 6u32 {
                                            *dst.offset(6) = *a.offset(j as isize);
                                            j += width;
                                            if remaining_height != 7u32 {
                                                *dst.offset(7) = *a.offset(j as isize)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    i += 1;
                }
            }
            bi = (*dwt).wavelet.offset(1).offset(-((*dwt).cas as isize)) as *mut OPJ_FLOAT32;
            a = a.offset((*dwt).sn as isize);
            x0 = (*dwt).win_h_x0;
            x1 = (*dwt).win_h_x1;
            k += 1;
        }
    }
}

pub(super) fn opj_v8dwt_interleave_partial_h(
    mut dwt: &opj_v8dwt_t,
    sa: &SparseArray,
    sa_line: OPJ_UINT32,
    remaining_height: OPJ_UINT32,
) {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        i = 0 as OPJ_UINT32;
        while i < remaining_height {
            let ret = sparse_array_read(
                sa,
                (*dwt).win_l_x0,
                sa_line.wrapping_add(i),
                (*dwt).win_l_x1,
                sa_line.wrapping_add(i).wrapping_add(1u32),
                ((*dwt)
                    .wavelet
                    .offset((*dwt).cas as isize)
                    .offset((2u32).wrapping_mul((*dwt).win_l_x0) as isize)
                    as *mut OPJ_INT32)
                    .offset(i as isize),
                2 * NB_ELTS_V8,
                0 as OPJ_UINT32,
                true,
            );
            assert!(ret);
            let ret = sparse_array_read(
                sa,
                ((*dwt).sn as OPJ_UINT32).wrapping_add((*dwt).win_h_x0),
                sa_line.wrapping_add(i),
                ((*dwt).sn as OPJ_UINT32).wrapping_add((*dwt).win_h_x1),
                sa_line.wrapping_add(i).wrapping_add(1u32),
                ((*dwt)
                    .wavelet
                    .offset(1)
                    .offset(-((*dwt).cas as isize))
                    .offset((2u32).wrapping_mul((*dwt).win_h_x0) as isize)
                    as *mut OPJ_INT32)
                    .offset(i as isize),
                2 * NB_ELTS_V8,
                0 as OPJ_UINT32,
                true,
            );
            assert!(ret);
            i += 1;
        }
    }
}

#[inline]
pub(super) fn opj_v8dwt_interleave_v(
    mut dwt: &opj_v8dwt_t,
    mut a: *mut OPJ_FLOAT32,
    mut width: OPJ_UINT32,
    mut nb_elts_read: OPJ_UINT32,
) {
    unsafe {
        let mut bi = (*dwt).wavelet.offset((*dwt).cas as isize);
        let mut i: OPJ_UINT32 = 0;
        i = (*dwt).win_l_x0;
        while i < (*dwt).win_l_x1 {
            memcpy(
                &mut *bi.offset(i.wrapping_mul(2u32) as isize) as *mut opj_v8_t
                    as *mut core::ffi::c_void,
                &mut *a.add((i as usize).wrapping_mul(width as OPJ_SIZE_T)) as *mut OPJ_FLOAT32
                    as *const core::ffi::c_void,
                (nb_elts_read as OPJ_SIZE_T).wrapping_mul(core::mem::size_of::<OPJ_FLOAT32>()),
            );
            i += 1;
        }
        a = a.add(((*dwt).sn as OPJ_UINT32 as usize).wrapping_mul(width as OPJ_SIZE_T));
        bi = (*dwt).wavelet.offset(1).offset(-((*dwt).cas as isize));
        i = (*dwt).win_h_x0;
        while i < (*dwt).win_h_x1 {
            memcpy(
                &mut *bi.offset(i.wrapping_mul(2u32) as isize) as *mut opj_v8_t
                    as *mut core::ffi::c_void,
                &mut *a.add((i as usize).wrapping_mul(width as OPJ_SIZE_T)) as *mut OPJ_FLOAT32
                    as *const core::ffi::c_void,
                (nb_elts_read as OPJ_SIZE_T).wrapping_mul(core::mem::size_of::<OPJ_FLOAT32>()),
            );
            i += 1;
        }
    }
}
pub(super) fn opj_v8dwt_interleave_partial_v(
    mut dwt: &opj_v8dwt_t,
    sa: &SparseArray,
    sa_col: OPJ_UINT32,
    nb_elts_read: OPJ_UINT32,
) {
    unsafe {
        let ret = sparse_array_read(
            sa,
            sa_col,
            (*dwt).win_l_x0,
            sa_col.wrapping_add(nb_elts_read),
            (*dwt).win_l_x1,
            (*dwt)
                .wavelet
                .offset((*dwt).cas as isize)
                .offset((2u32).wrapping_mul((*dwt).win_l_x0) as isize)
                as *mut OPJ_INT32,
            1 as OPJ_UINT32,
            2 * NB_ELTS_V8,
            true,
        );
        assert!(ret);
        let ret = sparse_array_read(
            sa,
            sa_col,
            ((*dwt).sn as OPJ_UINT32).wrapping_add((*dwt).win_h_x0),
            sa_col.wrapping_add(nb_elts_read),
            ((*dwt).sn as OPJ_UINT32).wrapping_add((*dwt).win_h_x1),
            (*dwt)
                .wavelet
                .offset(1)
                .offset(-((*dwt).cas as isize))
                .offset((2u32).wrapping_mul((*dwt).win_h_x0) as isize)
                as *mut OPJ_INT32,
            1 as OPJ_UINT32,
            2 * NB_ELTS_V8,
            true,
        );
        assert!(ret);
    }
}

pub(super) fn opj_v8dwt_decode_step1(
    mut w: *mut opj_v8_t,
    mut start: OPJ_UINT32,
    mut end: OPJ_UINT32,
    c: OPJ_FLOAT32,
) {
    unsafe {
        let mut fw = w as *mut OPJ_FLOAT32;
        let mut i: OPJ_UINT32 = 0;
        /* To be adapted if NB_ELTS_V8 changes */
        i = start;
        while i < end {
            *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32) as isize) =
                *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32) as isize) * c;
            *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(1u32) as isize) =
                *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(1u32) as isize) * c;
            *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(2u32) as isize) =
                *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(2u32) as isize) * c;
            *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(3u32) as isize) =
                *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(3u32) as isize) * c;
            *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(4u32) as isize) =
                *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(4u32) as isize) * c;
            *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(5u32) as isize) =
                *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(5u32) as isize) * c;
            *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(6u32) as isize) =
                *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(6u32) as isize) * c;
            *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(7u32) as isize) =
                *fw.offset(i.wrapping_mul(2u32).wrapping_mul(8u32).wrapping_add(7u32) as isize) * c;
            i += 1;
        }
    }
}

pub(super) fn opj_v8dwt_decode_step2(
    mut l: *mut opj_v8_t,
    mut w: *mut opj_v8_t,
    mut start: OPJ_UINT32,
    mut end: OPJ_UINT32,
    mut m: OPJ_UINT32,
    mut c: OPJ_FLOAT32,
) {
    unsafe {
        let mut fl = l as *mut OPJ_FLOAT32;
        let mut fw = w as *mut OPJ_FLOAT32;
        let mut i: OPJ_UINT32 = 0;
        let mut imax = opj_uint_min(end, m);
        if start > 0u32 {
            fw = fw.offset((2 * NB_ELTS_V8 * start) as isize);
            fl = fw.offset(-((2 * NB_ELTS_V8) as isize))
        }
        /* To be adapted if NB_ELTS_V8 changes */
        i = start;
        while i < imax {
            *fw.offset(-(8i32) as isize) =
                *fw.offset(-(8i32) as isize) + (*fl.offset(0) + *fw.offset(0)) * c;
            *fw.offset(-(7i32) as isize) =
                *fw.offset(-(7i32) as isize) + (*fl.offset(1) + *fw.offset(1)) * c;
            *fw.offset(-(6i32) as isize) =
                *fw.offset(-(6i32) as isize) + (*fl.offset(2) + *fw.offset(2)) * c;
            *fw.offset(-(5i32) as isize) =
                *fw.offset(-(5i32) as isize) + (*fl.offset(3) + *fw.offset(3)) * c;
            *fw.offset(-(4i32) as isize) =
                *fw.offset(-(4i32) as isize) + (*fl.offset(4) + *fw.offset(4)) * c;
            *fw.offset(-(3i32) as isize) =
                *fw.offset(-(3i32) as isize) + (*fl.offset(5) + *fw.offset(5)) * c;
            *fw.offset(-(2i32) as isize) =
                *fw.offset(-(2i32) as isize) + (*fl.offset(6) + *fw.offset(6)) * c;
            *fw.offset(-(1i32) as isize) =
                *fw.offset(-(1i32) as isize) + (*fl.offset(7) + *fw.offset(7)) * c;
            fl = fw;
            fw = fw.offset((2 * NB_ELTS_V8) as isize);
            i += 1;
        }
        if m < end {
            assert!(m.wrapping_add(1u32) == end);
            c += c;
            *fw.offset(-(8i32) as isize) = *fw.offset(-(8i32) as isize) + *fl.offset(0) * c;
            *fw.offset(-(7i32) as isize) = *fw.offset(-(7i32) as isize) + *fl.offset(1) * c;
            *fw.offset(-(6i32) as isize) = *fw.offset(-(6i32) as isize) + *fl.offset(2) * c;
            *fw.offset(-(5i32) as isize) = *fw.offset(-(5i32) as isize) + *fl.offset(3) * c;
            *fw.offset(-(4i32) as isize) = *fw.offset(-(4i32) as isize) + *fl.offset(4) * c;
            *fw.offset(-(3i32) as isize) = *fw.offset(-(3i32) as isize) + *fl.offset(5) * c;
            *fw.offset(-(2i32) as isize) = *fw.offset(-(2i32) as isize) + *fl.offset(6) * c;
            *fw.offset(-(1i32) as isize) = *fw.offset(-(1i32) as isize) + *fl.offset(7) * c
        };
    }
}
/* <summary>                             */
/* Inverse 9-7 wavelet transform in 1-D. */
/* </summary>                            */
pub(super) fn opj_v8dwt_decode(mut dwt: &opj_v8dwt_t) {
    unsafe {
        let mut a: OPJ_INT32 = 0;
        let mut b: OPJ_INT32 = 0;
        /* BUG_WEIRD_TWO_INVK (look for this identifier in tcd.c) */
        /* Historic value for 2 / opj_invK */
        /* Normally, we should use invK, but if we do so, we have failures in the */
        /* conformance test, due to MSE and peak errors significantly higher than */
        /* accepted value */
        /* Due to using two_invK instead of invK, we have to compensate in tcd.c */
        /* the computation of the stepsize for the non LL subbands */
        let two_invK = 1.625_732_4_f32;
        if (*dwt).cas == 0i32 {
            if !((*dwt).dn > 0i32 || (*dwt).sn > 1i32) {
                return;
            }
            a = 0i32;
            b = 1i32
        } else {
            if !((*dwt).sn > 0i32 || (*dwt).dn > 1i32) {
                return;
            }
            a = 1i32;
            b = 0i32
        }
        opj_v8dwt_decode_step1(
            (*dwt).wavelet.offset(a as isize),
            (*dwt).win_l_x0,
            (*dwt).win_l_x1,
            opj_K,
        );
        opj_v8dwt_decode_step1(
            (*dwt).wavelet.offset(b as isize),
            (*dwt).win_h_x0,
            (*dwt).win_h_x1,
            two_invK,
        );
        opj_v8dwt_decode_step2(
            (*dwt).wavelet.offset(b as isize),
            (*dwt).wavelet.offset(a as isize).offset(1),
            (*dwt).win_l_x0,
            (*dwt).win_l_x1,
            opj_int_min((*dwt).sn, (*dwt).dn - a) as OPJ_UINT32,
            -opj_dwt_delta,
        );
        opj_v8dwt_decode_step2(
            (*dwt).wavelet.offset(a as isize),
            (*dwt).wavelet.offset(b as isize).offset(1),
            (*dwt).win_h_x0,
            (*dwt).win_h_x1,
            opj_int_min((*dwt).dn, (*dwt).sn - b) as OPJ_UINT32,
            -opj_dwt_gamma,
        );
        opj_v8dwt_decode_step2(
            (*dwt).wavelet.offset(b as isize),
            (*dwt).wavelet.offset(a as isize).offset(1),
            (*dwt).win_l_x0,
            (*dwt).win_l_x1,
            opj_int_min((*dwt).sn, (*dwt).dn - a) as OPJ_UINT32,
            -opj_dwt_beta,
        );
        opj_v8dwt_decode_step2(
            (*dwt).wavelet.offset(a as isize),
            (*dwt).wavelet.offset(b as isize).offset(1),
            (*dwt).win_h_x0,
            (*dwt).win_h_x1,
            opj_int_min((*dwt).dn, (*dwt).sn - b) as OPJ_UINT32,
            -opj_dwt_alpha,
        );
    }
}

/* <summary>                             */
/* Inverse 9-7 wavelet transform in 2-D. */
/* </summary>                            */

pub(super) fn opj_dwt_decode_tile_97(mut tilec: *mut opj_tcd_tilecomp_t, mut numres: OPJ_UINT32) -> OPJ_BOOL {
    unsafe {
        let mut h = opj_v8dwt_t {
            wavelet: std::ptr::null_mut::<opj_v8_t>(),
            dn: 0,
            sn: 0,
            cas: 0,
            win_l_x0: 0,
            win_l_x1: 0,
            win_h_x0: 0,
            win_h_x1: 0,
        }; /* width of the resolution level computed */
        let mut v = opj_v8dwt_t {
            wavelet: std::ptr::null_mut::<opj_v8_t>(),
            dn: 0,
            sn: 0,
            cas: 0,
            win_l_x0: 0,
            win_l_x1: 0,
            win_h_x0: 0,
            win_h_x1: 0,
        }; /* height of the resolution level computed */
        let mut res = (*tilec).resolutions;
        let mut rw = ((*res).x1 - (*res).x0) as OPJ_UINT32;
        let mut rh = ((*res).y1 - (*res).y0) as OPJ_UINT32;
        let mut w = ((*(*tilec)
            .resolutions
            .offset((*tilec).minimum_num_resolutions.wrapping_sub(1u32) as isize))
        .x1 - (*(*tilec)
            .resolutions
            .offset((*tilec).minimum_num_resolutions.wrapping_sub(1u32) as isize))
        .x0) as OPJ_UINT32;
        let mut l_data_size: OPJ_SIZE_T = 0;
        if numres == 1u32 {
            return 1i32;
        }
        l_data_size = opj_dwt_max_resolution(res, numres) as OPJ_SIZE_T;
        /* overflow check */
        if l_data_size > (usize::MAX).wrapping_div(core::mem::size_of::<opj_v8_t>()) {
            /* FIXME event manager error callback */
            return 0i32;
        }
        let _h_buf = match AlignedVec::<opj_v8_t>::new(l_data_size, 16) {
            Some(b) => b,
            None => return 0i32,
        };
        h.wavelet = _h_buf.as_mut_ptr(); /* width of the resolution level computed */
        v.wavelet = h.wavelet; /* height of the resolution level computed */
        loop {
            numres = numres.wrapping_sub(1);
            if numres == 0 {
                break;
            }
            let mut aj = (*tilec).data as *mut OPJ_FLOAT32;
            let mut j: OPJ_UINT32 = 0;
            h.sn = rw as OPJ_INT32;
            v.sn = rh as OPJ_INT32;
            res = res.offset(1);
            rw = ((*res).x1 - (*res).x0) as OPJ_UINT32;
            rh = ((*res).y1 - (*res).y0) as OPJ_UINT32;
            h.dn = rw.wrapping_sub(h.sn as OPJ_UINT32) as OPJ_INT32;
            h.cas = (*res).x0 % 2i32;
            h.win_l_x0 = 0 as OPJ_UINT32;
            h.win_l_x1 = h.sn as OPJ_UINT32;
            h.win_h_x0 = 0 as OPJ_UINT32;
            h.win_h_x1 = h.dn as OPJ_UINT32;
            j = 0 as OPJ_UINT32;
            while j + (NB_ELTS_V8 - 1) < rh {
                let mut k: OPJ_UINT32 = 0;
                opj_v8dwt_interleave_h(&h, aj, w, NB_ELTS_V8);
                opj_v8dwt_decode(&h);
                /* To be adapted if NB_ELTS_V8 changes */
                k = 0 as OPJ_UINT32;
                while k < rw {
                    *aj.offset(k as isize) = (*h.wavelet.offset(k as isize)).f[0_usize];
                    *aj.add((k as usize).wrapping_add(w as OPJ_SIZE_T)) =
                        (*h.wavelet.offset(k as isize)).f[1];
                    *aj.add((k as usize).wrapping_add((w as OPJ_SIZE_T).wrapping_mul(2))) =
                        (*h.wavelet.offset(k as isize)).f[2];
                    *aj.add((k as usize).wrapping_add((w as OPJ_SIZE_T).wrapping_mul(3))) =
                        (*h.wavelet.offset(k as isize)).f[3];
                    k += 1;
                }
                k = 0 as OPJ_UINT32;
                while k < rw {
                    *aj.add((k as usize).wrapping_add((w as OPJ_SIZE_T).wrapping_mul(4))) =
                        (*h.wavelet.offset(k as isize)).f[4];
                    *aj.add((k as usize).wrapping_add((w as OPJ_SIZE_T).wrapping_mul(5))) =
                        (*h.wavelet.offset(k as isize)).f[5];
                    *aj.add((k as usize).wrapping_add((w as OPJ_SIZE_T).wrapping_mul(6))) =
                        (*h.wavelet.offset(k as isize)).f[6];
                    *aj.add((k as usize).wrapping_add((w as OPJ_SIZE_T).wrapping_mul(7))) =
                        (*h.wavelet.offset(k as isize)).f[7];
                    k += 1;
                }
                aj = aj.offset((w * NB_ELTS_V8) as isize);
                j += NB_ELTS_V8;
            }
            if j < rh {
                let mut k_0: OPJ_UINT32 = 0;
                opj_v8dwt_interleave_h(&h, aj, w, rh.wrapping_sub(j));
                opj_v8dwt_decode(&h);
                k_0 = 0 as OPJ_UINT32;
                while k_0 < rw {
                    let mut l: OPJ_UINT32 = 0;
                    l = 0 as OPJ_UINT32;
                    while l < rh.wrapping_sub(j) {
                        *aj.add(
                            (k_0 as usize).wrapping_add((w as OPJ_SIZE_T).wrapping_mul(l as usize)),
                        ) = (*h.wavelet.offset(k_0 as isize)).f[l as usize];
                        l += 1;
                    }
                    k_0 += 1;
                }
            }
            v.dn = rh.wrapping_sub(v.sn as OPJ_UINT32) as OPJ_INT32;
            v.cas = (*res).y0 % 2i32;
            v.win_l_x0 = 0 as OPJ_UINT32;
            v.win_l_x1 = v.sn as OPJ_UINT32;
            v.win_h_x0 = 0 as OPJ_UINT32;
            v.win_h_x1 = v.dn as OPJ_UINT32;
            aj = (*tilec).data as *mut OPJ_FLOAT32;
            j = rw;
            while j > (NB_ELTS_V8 - 1) {
                let mut k_1: OPJ_UINT32 = 0;
                opj_v8dwt_interleave_v(&v, aj, w, NB_ELTS_V8);
                opj_v8dwt_decode(&v);
                k_1 = 0 as OPJ_UINT32;
                while k_1 < rh {
                    memcpy(
                        &mut *aj.add((k_1 as usize).wrapping_mul(w as OPJ_SIZE_T))
                            as *mut OPJ_FLOAT32 as *mut core::ffi::c_void,
                        &mut *v.wavelet.offset(k_1 as isize) as *mut opj_v8_t
                            as *const core::ffi::c_void,
                        NB_ELTS_V8 as usize * core::mem::size_of::<OPJ_FLOAT32>(),
                    );
                    k_1 += 1;
                }
                aj = aj.offset(8);
                j -= NB_ELTS_V8;
            }
            if rw & (NB_ELTS_V8 - 1) != 0 {
                let mut k_2: OPJ_UINT32 = 0;
                j = rw & (NB_ELTS_V8 - 1);
                opj_v8dwt_interleave_v(&v, aj, w, j);
                opj_v8dwt_decode(&v);
                k_2 = 0 as OPJ_UINT32;
                while k_2 < rh {
                    memcpy(
                        &mut *aj.add((k_2 as usize).wrapping_mul(w as OPJ_SIZE_T))
                            as *mut OPJ_FLOAT32 as *mut core::ffi::c_void,
                        &mut *v.wavelet.offset(k_2 as isize) as *mut opj_v8_t
                            as *const core::ffi::c_void,
                        (j as OPJ_SIZE_T).wrapping_mul(core::mem::size_of::<OPJ_FLOAT32>()),
                    );
                    k_2 += 1;
                }
            }
        }
        drop(_h_buf);
        1i32
    }
}


pub(super) fn opj_dwt_decode_partial_97(
    mut tilec: *mut opj_tcd_tilecomp_t,
    mut numres: OPJ_UINT32,
) -> OPJ_BOOL {
    unsafe {
        let mut h = opj_v8dwt_t {
            wavelet: std::ptr::null_mut::<opj_v8_t>(),
            dn: 0,
            sn: 0,
            cas: 0,
            win_l_x0: 0,
            win_l_x1: 0,
            win_h_x0: 0,
            win_h_x1: 0,
        };
        let mut v = opj_v8dwt_t {
            wavelet: std::ptr::null_mut::<opj_v8_t>(),
            dn: 0,
            sn: 0,
            cas: 0,
            win_l_x0: 0,
            win_l_x1: 0,
            win_h_x0: 0,
            win_h_x1: 0,
        };
        let mut resno: OPJ_UINT32 = 0;
        /* This value matches the maximum left/right extension given in tables */
        /* F.2 and F.3 of the standard. Note: in opj_tcd_is_subband_area_of_interest() */
        /* we currently use 3. */
        let filter_width = 4u32; /* width of the resolution level computed */
        let mut tr = (*tilec).resolutions; /* height of the resolution level computed */
        let mut tr_max: *mut opj_tcd_resolution_t = &mut *(*tilec)
            .resolutions
            .offset(numres.wrapping_sub(1u32) as isize)
            as *mut opj_tcd_resolution_t;
        let mut rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
        let mut rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;
        let mut l_data_size: OPJ_SIZE_T = 0;
        /* Compute the intersection of the area of interest, expressed in tile coordinates */
        /* with the tile coordinates */
        let mut win_tcx0 = (*tilec).win_x0;
        let mut win_tcy0 = (*tilec).win_y0;
        let mut win_tcx1 = (*tilec).win_x1;
        let mut win_tcy1 = (*tilec).win_y1;
        if (*tr_max).x0 == (*tr_max).x1 || (*tr_max).y0 == (*tr_max).y1 {
            return 1i32;
        }
        let mut sa = if let Some(sa) = opj_dwt_init_sparse_array(tilec, numres) {
            sa
        } else {
            return 0i32;
        };
        if numres == 1u32 {
            let ret = sparse_array_read(
                &sa,
                (*tr_max).win_x0.wrapping_sub((*tr_max).x0 as OPJ_UINT32),
                (*tr_max).win_y0.wrapping_sub((*tr_max).y0 as OPJ_UINT32),
                (*tr_max).win_x1.wrapping_sub((*tr_max).x0 as OPJ_UINT32),
                (*tr_max).win_y1.wrapping_sub((*tr_max).y0 as OPJ_UINT32),
                (*tilec).data_win,
                1 as OPJ_UINT32,
                (*tr_max).win_x1.wrapping_sub((*tr_max).win_x0),
                true,
            );
            assert!(ret);
            return 1i32;
        }
        l_data_size = opj_dwt_max_resolution(tr, numres) as OPJ_SIZE_T;
        /* overflow check */
        if l_data_size > (usize::MAX).wrapping_div(core::mem::size_of::<opj_v8_t>()) {
            /* FIXME event manager error callback */
            return 0i32;
        }
        let _h_buf = match AlignedVec::<opj_v8_t>::new(l_data_size, 16) {
            Some(b) => b,
            None => return 0i32,
        };
        h.wavelet = _h_buf.as_mut_ptr();
        v.wavelet = h.wavelet;
        resno = 1 as OPJ_UINT32;
        while resno < numres {
            let mut j: OPJ_UINT32 = 0;
            /* Window of interest subband-based coordinates */
            let mut win_ll_x0: OPJ_UINT32 = 0;
            let mut win_ll_y0: OPJ_UINT32 = 0;
            let mut win_ll_x1: OPJ_UINT32 = 0;
            let mut win_ll_y1: OPJ_UINT32 = 0;
            let mut win_hl_x0: OPJ_UINT32 = 0;
            let mut win_hl_x1: OPJ_UINT32 = 0;
            let mut win_lh_y0: OPJ_UINT32 = 0;
            let mut win_lh_y1: OPJ_UINT32 = 0;
            /* Window of interest tile-resolution-based coordinates */
            let mut win_tr_x0: OPJ_UINT32 = 0;
            let mut win_tr_x1: OPJ_UINT32 = 0;
            let mut win_tr_y0: OPJ_UINT32 = 0;
            let mut win_tr_y1: OPJ_UINT32 = 0;
            /* Tile-resolution subband-based coordinates */
            let mut tr_ll_x0: OPJ_UINT32 = 0;
            let mut tr_ll_y0: OPJ_UINT32 = 0;
            let mut tr_hl_x0: OPJ_UINT32 = 0;
            let mut tr_lh_y0: OPJ_UINT32 = 0;
            tr = tr.offset(1);
            h.sn = rw as OPJ_INT32;
            v.sn = rh as OPJ_INT32;
            rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
            rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;
            h.dn = rw.wrapping_sub(h.sn as OPJ_UINT32) as OPJ_INT32;
            h.cas = (*tr).x0 % 2i32;
            v.dn = rh.wrapping_sub(v.sn as OPJ_UINT32) as OPJ_INT32;
            v.cas = (*tr).y0 % 2i32;
            /* Get the subband coordinates for the window of interest */
            /* LL band */
            opj_dwt_get_band_coordinates(
                tilec,
                resno,
                0 as OPJ_UINT32,
                win_tcx0,
                win_tcy0,
                win_tcx1,
                win_tcy1,
                &mut win_ll_x0,
                &mut win_ll_y0,
                &mut win_ll_x1,
                &mut win_ll_y1,
            );
            /* HL band */
            opj_dwt_get_band_coordinates(
                tilec,
                resno,
                1 as OPJ_UINT32,
                win_tcx0,
                win_tcy0,
                win_tcx1,
                win_tcy1,
                &mut win_hl_x0,
                std::ptr::null_mut::<OPJ_UINT32>(),
                &mut win_hl_x1,
                std::ptr::null_mut::<OPJ_UINT32>(),
            );
            /* LH band */
            opj_dwt_get_band_coordinates(
                tilec,
                resno,
                2 as OPJ_UINT32,
                win_tcx0,
                win_tcy0,
                win_tcx1,
                win_tcy1,
                std::ptr::null_mut::<OPJ_UINT32>(),
                &mut win_lh_y0,
                std::ptr::null_mut::<OPJ_UINT32>(),
                &mut win_lh_y1,
            );
            /* Beware: band index for non-LL0 resolution are 0=HL, 1=LH and 2=HH */
            tr_ll_x0 = (*tr).bands[1_usize].x0 as OPJ_UINT32;
            tr_ll_y0 = (*tr).bands[0_usize].y0 as OPJ_UINT32;
            tr_hl_x0 = (*tr).bands[0_usize].x0 as OPJ_UINT32;
            tr_lh_y0 = (*tr).bands[1_usize].y0 as OPJ_UINT32;
            /* Subtract the origin of the bands for this tile, to the subwindow */
            /* of interest band coordinates, so as to get them relative to the */
            /* tile */
            win_ll_x0 = opj_uint_subs(win_ll_x0, tr_ll_x0);
            win_ll_y0 = opj_uint_subs(win_ll_y0, tr_ll_y0);
            win_ll_x1 = opj_uint_subs(win_ll_x1, tr_ll_x0);
            win_ll_y1 = opj_uint_subs(win_ll_y1, tr_ll_y0);
            win_hl_x0 = opj_uint_subs(win_hl_x0, tr_hl_x0);
            win_hl_x1 = opj_uint_subs(win_hl_x1, tr_hl_x0);
            win_lh_y0 = opj_uint_subs(win_lh_y0, tr_lh_y0);
            win_lh_y1 = opj_uint_subs(win_lh_y1, tr_lh_y0);
            opj_dwt_segment_grow(
                filter_width,
                h.sn as OPJ_UINT32,
                &mut win_ll_x0,
                &mut win_ll_x1,
            );
            opj_dwt_segment_grow(
                filter_width,
                h.dn as OPJ_UINT32,
                &mut win_hl_x0,
                &mut win_hl_x1,
            );
            opj_dwt_segment_grow(
                filter_width,
                v.sn as OPJ_UINT32,
                &mut win_ll_y0,
                &mut win_ll_y1,
            );
            opj_dwt_segment_grow(
                filter_width,
                v.dn as OPJ_UINT32,
                &mut win_lh_y0,
                &mut win_lh_y1,
            );
            /* Compute the tile-resolution-based coordinates for the window of interest */
            if h.cas == 0i32 {
                win_tr_x0 = opj_uint_min(
                    (2u32).wrapping_mul(win_ll_x0),
                    (2u32).wrapping_mul(win_hl_x0).wrapping_add(1u32),
                );
                win_tr_x1 = opj_uint_min(
                    opj_uint_max(
                        (2u32).wrapping_mul(win_ll_x1),
                        (2u32).wrapping_mul(win_hl_x1).wrapping_add(1u32),
                    ),
                    rw,
                )
            } else {
                win_tr_x0 = opj_uint_min(
                    (2u32).wrapping_mul(win_hl_x0),
                    (2u32).wrapping_mul(win_ll_x0).wrapping_add(1u32),
                );
                win_tr_x1 = opj_uint_min(
                    opj_uint_max(
                        (2u32).wrapping_mul(win_hl_x1),
                        (2u32).wrapping_mul(win_ll_x1).wrapping_add(1u32),
                    ),
                    rw,
                )
            }
            if v.cas == 0i32 {
                win_tr_y0 = opj_uint_min(
                    (2u32).wrapping_mul(win_ll_y0),
                    (2u32).wrapping_mul(win_lh_y0).wrapping_add(1u32),
                );
                win_tr_y1 = opj_uint_min(
                    opj_uint_max(
                        (2u32).wrapping_mul(win_ll_y1),
                        (2u32).wrapping_mul(win_lh_y1).wrapping_add(1u32),
                    ),
                    rh,
                )
            } else {
                win_tr_y0 = opj_uint_min(
                    (2u32).wrapping_mul(win_lh_y0),
                    (2u32).wrapping_mul(win_ll_y0).wrapping_add(1u32),
                );
                win_tr_y1 = opj_uint_min(
                    opj_uint_max(
                        (2u32).wrapping_mul(win_lh_y1),
                        (2u32).wrapping_mul(win_ll_y1).wrapping_add(1u32),
                    ),
                    rh,
                )
            }
            h.win_l_x0 = win_ll_x0;
            h.win_l_x1 = win_ll_x1;
            h.win_h_x0 = win_hl_x0;
            h.win_h_x1 = win_hl_x1;
            j = 0 as OPJ_UINT32;
            while j + (NB_ELTS_V8 - 1) < rh {
                if j + (NB_ELTS_V8 - 1) >= win_ll_y0 && j < win_ll_y1
                    || j + (NB_ELTS_V8 - 1) >= win_lh_y0.wrapping_add(v.sn as OPJ_UINT32)
                        && j < win_lh_y1.wrapping_add(v.sn as OPJ_UINT32)
                {
                    opj_v8dwt_interleave_partial_h(
                        &h,
                        &sa,
                        j,
                        opj_uint_min(NB_ELTS_V8, rh.wrapping_sub(j)),
                    );
                    opj_v8dwt_decode(&h);
                    if !sparse_array_write(
                        &mut sa,
                        win_tr_x0,
                        j,
                        win_tr_x1,
                        j.wrapping_add(8u32),
                        &mut *(*h.wavelet.offset(win_tr_x0 as isize))
                            .f
                            .as_mut_ptr()
                            .offset(0) as *mut OPJ_FLOAT32
                            as *mut OPJ_INT32,
                        NB_ELTS_V8,
                        1 as OPJ_UINT32,
                        true,
                    ) {
                        /* FIXME event manager error callback */
                        drop(_h_buf);
                        return 0i32;
                    }
                }
                j += NB_ELTS_V8;
            }
            if j < rh
                && (j + (NB_ELTS_V8 - 1) >= win_ll_y0 && j < win_ll_y1
                    || j + (NB_ELTS_V8 - 1) >= win_lh_y0.wrapping_add(v.sn as OPJ_UINT32)
                        && j < win_lh_y1.wrapping_add(v.sn as OPJ_UINT32))
            {
                opj_v8dwt_interleave_partial_h(&h, &sa, j, rh.wrapping_sub(j));
                opj_v8dwt_decode(&h);
                if !sparse_array_write(
                    &mut sa,
                    win_tr_x0,
                    j,
                    win_tr_x1,
                    rh,
                    &mut *(*h.wavelet.offset(win_tr_x0 as isize))
                        .f
                        .as_mut_ptr()
                        .offset(0) as *mut OPJ_FLOAT32 as *mut OPJ_INT32,
                    NB_ELTS_V8,
                    1 as OPJ_UINT32,
                    true,
                ) {
                    /* FIXME event manager error callback */
                    drop(_h_buf);
                    return 0i32;
                }
            }
            v.win_l_x0 = win_ll_y0;
            v.win_l_x1 = win_ll_y1;
            v.win_h_x0 = win_lh_y0;
            v.win_h_x1 = win_lh_y1;
            j = win_tr_x0;
            while j < win_tr_x1 {
                let mut nb_elts = opj_uint_min(NB_ELTS_V8, win_tr_x1.wrapping_sub(j));
                opj_v8dwt_interleave_partial_v(&v, &sa, j, nb_elts);
                opj_v8dwt_decode(&v);
                if !sparse_array_write(
                    &mut sa,
                    j,
                    win_tr_y0,
                    j.wrapping_add(nb_elts),
                    win_tr_y1,
                    &mut *(*h.wavelet.offset(win_tr_y0 as isize))
                        .f
                        .as_mut_ptr()
                        .offset(0) as *mut OPJ_FLOAT32 as *mut OPJ_INT32,
                    1 as OPJ_UINT32,
                    NB_ELTS_V8,
                    true,
                ) {
                    /* FIXME event manager error callback */
                    drop(_h_buf);
                    return 0i32;
                }
                j += NB_ELTS_V8;
            }
            resno += 1;
        }
        let ret_0 = sparse_array_read(
            &sa,
            (*tr_max).win_x0.wrapping_sub((*tr_max).x0 as OPJ_UINT32),
            (*tr_max).win_y0.wrapping_sub((*tr_max).y0 as OPJ_UINT32),
            (*tr_max).win_x1.wrapping_sub((*tr_max).x0 as OPJ_UINT32),
            (*tr_max).win_y1.wrapping_sub((*tr_max).y0 as OPJ_UINT32),
            (*tilec).data_win,
            1 as OPJ_UINT32,
            (*tr_max).win_x1.wrapping_sub((*tr_max).win_x0),
            true,
        );
        assert!(ret_0);
        drop(_h_buf);
        1i32
    }
}


