use super::types::*;
use crate::foundation::math::*;
use crate::malloc::*;
use crate::numeric::sparse_array::*;
use crate::openjpeg::*;

use super::layout::*;
use super::partial::*;

// ============================================================================
// Safe scalar forward 9-7 DWT kernels
// ============================================================================

/// Safe version: Scale interleaved low/high coefficients
/// Replaces pointer arithmetic with slice indexing
fn encode_step1_combined_safe(buf: &mut [f32], iters_c1: usize, iters_c2: usize, c1: f32, c2: f32) {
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
    fl_start: usize, // "fl" pointer initial position
    fw_start: usize, // "fw" pointer initial position (typically b + 1)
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
    encode_step2_safe(
        buf,
        a,
        b + 1,
        dn,
        (dn as i32).min(sn as i32 - b as i32).max(0) as usize,
        dwt_alpha,
    );
    encode_step2_safe(
        buf,
        b,
        a + 1,
        sn,
        (sn as i32).min(dn as i32 - a as i32).max(0) as usize,
        dwt_beta,
    );
    encode_step2_safe(
        buf,
        a,
        b + 1,
        dn,
        (dn as i32).min(sn as i32 - b as i32).max(0) as usize,
        dwt_gamma,
    );
    encode_step2_safe(
        buf,
        b,
        a + 1,
        sn,
        (sn as i32).min(dn as i32 - a as i32).max(0) as usize,
        dwt_delta,
    );

    // Final scaling step
    if a == 0 {
        encode_step1_combined_safe(buf, sn, dn, dwt_invK, dwt_K);
    } else {
        encode_step1_combined_safe(buf, dn, sn, dwt_K, dwt_invK);
    }
}

/// Safe version: Horizontal row encode with deinterleave
pub(super) fn encode_and_deinterleave_h_one_row_real_safe(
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

/// Safe version: Vertical column encode with deinterleave
pub(super) fn encode_and_deinterleave_v_real_safe(
    array: &mut [f32],
    tmp: &mut [f32],
    height: usize,
    even: bool,
    stride_width: usize,
    cols: usize,
) {
    let sn = ((height + if even { 1 } else { 0 }) / 2) as i32;
    let dn = height as i32 - sn;
    if height == 1 {
        return;
    }

    // Phase 1: gather cols columns from tile rows into packed tmp buffer
    fetch_cols_vertical_pass_f32(array, tmp, height, stride_width, cols);

    // Phase 2: forward 9-7 transform on the packed buffer
    let nb = NB_ELTS_V8 as usize;
    v8_encode_1_real_safe(&mut tmp[..height * nb], dn as usize, sn as usize, even);

    // Phase 3: scatter packed result back into tile column layout
    let cas = if even { 0 } else { 1 };
    deinterleave_v_cols_f32(tmp, array, dn as usize, sn as usize, stride_width, cas, cols);
}

// ============================================================================
// Safe v8 packed encode kernels (NB_ELTS_V8-wide SIMD-style operations)
// ============================================================================

/// Safe v8 step1: Scale every element in packed groups of NB_ELTS_V8
/// buf layout: groups of NB_ELTS_V8 f32s at stride 2*NB_ELTS_V8
/// Scales buf[offset + i*2*NB + c] *= cst for i in 0..end, c in 0..NB
fn v8_encode_step1_safe(buf: &mut [f32], offset: usize, end: usize, cst: f32) {
    let nb = NB_ELTS_V8 as usize;
    for i in 0..end {
        let base = offset + i * 2 * nb;
        for c in 0..nb {
            buf[base + c] *= cst;
        }
    }
}

/// Safe v8 step2: Lifting update in packed groups of NB_ELTS_V8
/// Updates buf[fw - NB + c] += (buf[fl + c] + buf[fw + c]) * cst
/// then advances fw by 2*NB, fl tracks previous fw position.
fn v8_encode_step2_safe(
    buf: &mut [f32],
    fl_offset: usize,
    fw_offset: usize,
    end: usize,
    m: usize,
    cst: f32,
) {
    let nb = NB_ELTS_V8 as usize;
    let imax = end.min(m);
    let mut fw = fw_offset;
    let fl = fl_offset;

    if imax > 0 {
        // First iteration: uses fl (may differ from fw - 2*nb)
        for c in 0..nb {
            buf[fw - nb + c] += (buf[fl + c] + buf[fw + c]) * cst;
        }
        fw += 2 * nb;

        // Main loop: fl is implicitly fw - 2*nb
        for _i in 1..imax {
            for c in 0..nb {
                buf[fw - nb + c] += (buf[fw - 2 * nb + c] + buf[fw + c]) * cst;
            }
            fw += 2 * nb;
        }
    }

    // Tail case: mirror boundary
    if m < end {
        debug_assert!(m + 1 == end);
        for c in 0..nb {
            buf[fw - nb + c] += 2.0 * buf[fw - 2 * nb + c] * cst;
        }
    }
}

/// Safe v8 packed forward 9-7 transform in 1-D
/// Operates on a packed buffer of height * NB_ELTS_V8 floats.
/// Layout: element[i] occupies buf[i*NB_ELTS_V8 .. (i+1)*NB_ELTS_V8]
/// with even/odd interleaving at stride 2*NB_ELTS_V8.
fn v8_encode_1_real_safe(buf: &mut [f32], dn: usize, sn: usize, even: bool) {
    let nb = NB_ELTS_V8 as usize;
    let (a, b) = if even { (0, 1) } else { (1, 0) };

    // Four lifting steps with alpha, beta, gamma, delta
    v8_encode_step2_safe(
        buf,
        a * nb,
        (b + 1) * nb,
        dn,
        (dn as i32).min(sn as i32 - b as i32).max(0) as usize,
        dwt_alpha,
    );
    v8_encode_step2_safe(
        buf,
        b * nb,
        (a + 1) * nb,
        sn,
        (sn as i32).min(dn as i32 - a as i32).max(0) as usize,
        dwt_beta,
    );
    v8_encode_step2_safe(
        buf,
        a * nb,
        (b + 1) * nb,
        dn,
        (dn as i32).min(sn as i32 - b as i32).max(0) as usize,
        dwt_gamma,
    );
    v8_encode_step2_safe(
        buf,
        b * nb,
        (a + 1) * nb,
        sn,
        (sn as i32).min(dn as i32 - a as i32).max(0) as usize,
        dwt_delta,
    );

    // Final scaling
    v8_encode_step1_safe(buf, b * nb, dn, dwt_K);
    v8_encode_step1_safe(buf, a * nb, sn, dwt_invK);
}

/// Safe v8 decode step1: scale every NB-wide group from start..end at stride 2*NB
/// w_offset is the flat f32 index of the band start (wavelet[a] or wavelet[b])
fn v8_decode_step1_safe(buf: &mut [f32], w_offset: usize, start: usize, end: usize, c: f32) {
    let nb = NB_ELTS_V8 as usize;
    for i in start..end {
        let base = w_offset + i * 2 * nb;
        for lane in 0..nb {
            buf[base + lane] *= c;
        }
    }
}

/// Safe v8 decode step2: lifting update with window support
/// l_offset: flat f32 index of the "l" pointer (wavelet[b] or wavelet[a])
/// w_offset: flat f32 index of the "w" pointer (wavelet[a+1] or wavelet[b+1])
/// start > 0 skips ahead: fw = w + 2*NB*start, fl = fw - 2*NB
fn v8_decode_step2_safe(
    buf: &mut [f32],
    l_offset: usize,
    w_offset: usize,
    start: usize,
    end: usize,
    m: usize,
    c: f32,
) {
    let nb = NB_ELTS_V8 as usize;
    let imax = end.min(m);
    let mut fw = w_offset + 2 * nb * start;
    let mut fl = if start > 0 { fw - 2 * nb } else { l_offset };

    for _i in start..imax {
        for lane in 0..nb {
            buf[fw - nb + lane] += (buf[fl + lane] + buf[fw + lane]) * c;
        }
        fl = fw;
        fw += 2 * nb;
    }

    if m < end {
        debug_assert!(m + 1 == end);
        let c2 = c + c;
        for lane in 0..nb {
            buf[fw - nb + lane] += buf[fl + lane] * c2;
        }
    }
}

/// Safe v8 inverse 9-7 transform in 1-D
/// buf: flat f32 slice over the interleaved wavelet buffer (length ≥ 2*(sn+dn)*NB)
/// win_l / win_h: subwindow ranges for partial decode support
fn v8_decode_safe(
    buf: &mut [f32],
    sn: i32,
    dn: i32,
    cas: i32,
    win_l_x0: usize,
    win_l_x1: usize,
    win_h_x0: usize,
    win_h_x1: usize,
) {
    let nb = NB_ELTS_V8 as usize;
    // BUG_WEIRD_TWO_INVK: historic constant; compensated in tcd.c step-size calc
    let _two_invK = 1.625_732_4_f32;

    let (a, b) = if cas == 0 {
        if dn <= 0 && sn <= 1 {
            return;
        }
        (0usize, 1usize)
    } else {
        if sn <= 0 && dn <= 1 {
            return;
        }
        (1usize, 0usize)
    };

    // Step 1: scale low-pass (a) and high-pass (b) bands
    v8_decode_step1_safe(buf, a * nb, win_l_x0, win_l_x1, dwt_K);
    v8_decode_step1_safe(buf, b * nb, win_h_x0, win_h_x1, dwt_invK);

    // Four inverse lifting steps (delta → gamma → beta → alpha)
    v8_decode_step2_safe(
        buf,
        b * nb,
        (a + 1) * nb,
        win_l_x0,
        win_l_x1,
        (sn.min(dn - a as i32)).max(0) as usize,
        -dwt_delta,
    );
    v8_decode_step2_safe(
        buf,
        a * nb,
        (b + 1) * nb,
        win_h_x0,
        win_h_x1,
        (dn.min(sn - b as i32)).max(0) as usize,
        -dwt_gamma,
    );
    v8_decode_step2_safe(
        buf,
        b * nb,
        (a + 1) * nb,
        win_l_x0,
        win_l_x1,
        (sn.min(dn - a as i32)).max(0) as usize,
        -dwt_beta,
    );
    v8_decode_step2_safe(
        buf,
        a * nb,
        (b + 1) * nb,
        win_h_x0,
        win_h_x1,
        (dn.min(sn - b as i32)).max(0) as usize,
        -dwt_alpha,
    );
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
pub(super) unsafe fn opj_dwt_encode_and_deinterleave_h_one_row_real(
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

// Legacy wrapper: delegates to safe v8 step1
pub(super) fn opj_v8dwt_encode_step1(fw: *mut OPJ_FLOAT32, end: OPJ_UINT32, cst: OPJ_FLOAT32) {
    unsafe {
        let nb = NB_ELTS_V8 as usize;
        let len = end as usize * 2 * nb;
        let buf = std::slice::from_raw_parts_mut(fw, len.max(1));
        v8_encode_step1_safe(buf, 0, end as usize, cst);
    }
}

// Legacy wrapper: delegates to safe v8 step2
pub(super) fn opj_v8dwt_encode_step2(
    fl: *mut OPJ_FLOAT32,
    fw: *mut OPJ_FLOAT32,
    end: OPJ_UINT32,
    m: OPJ_UINT32,
    cst: OPJ_FLOAT32,
) {
    unsafe {
        let nb = NB_ELTS_V8 as usize;
        // fl and fw point into the same packed buffer
        let base = fl.min(fw.sub(nb));
        let fl_idx = fl.offset_from(base) as usize;
        let fw_idx = fw.offset_from(base) as usize;
        // Buffer needs room for fw advancing by 2*nb*end, plus one group ahead
        let max_offset = fw_idx + 2 * nb * end.max(m) as usize + nb;
        let buf = std::slice::from_raw_parts_mut(base, max_offset);
        v8_encode_step2_safe(buf, fl_idx, fw_idx, end as usize, m as usize, cst);
    }
}

/* Forward 9-7 transform, for the vertical pass, processing cols columns */
/* where cols <= NB_ELTS_V8 */
pub(super) unsafe fn opj_dwt_encode_and_deinterleave_v_real(
    arrayIn: *mut core::ffi::c_void,
    tmpIn: *mut core::ffi::c_void,
    height: OPJ_UINT32,
    even: OPJ_BOOL,
    stride_width: OPJ_UINT32,
    cols: OPJ_UINT32,
) {
    let nb = NB_ELTS_V8 as usize;
    let height = height as usize;
    let stride_width = stride_width as usize;
    let cols = cols as usize;
    let array = std::slice::from_raw_parts_mut(
        arrayIn as *mut f32,
        (height.saturating_sub(1)) * stride_width + cols,
    );
    let tmp = std::slice::from_raw_parts_mut(tmpIn as *mut f32, height * nb);
    encode_and_deinterleave_v_real_safe(array, tmp, height, even != 0, stride_width, cols);
}

/* <summary>                            */
/* Forward 5-3 wavelet transform in 2-D. */
/* </summary>                           */
#[inline]

fn v8dwt_interleave_h(
    dwt: &mut V8DwtBufMut<'_>,
    src: &[f32],
    width: usize,
    remaining_height: usize,
) {
    let cas = dwt.cas as usize;
    let high_cas = (1 - dwt.cas) as usize;
    let sn = dwt.sn as usize;
    for x in dwt.win_l_x0..dwt.win_l_x1 {
        let group = dwt.group_mut(cas + 2 * x as usize);
        for lane in 0..remaining_height {
            group[lane] = src[lane * width + x as usize];
        }
    }
    for x in dwt.win_h_x0..dwt.win_h_x1 {
        let group = dwt.group_mut(high_cas + 2 * x as usize);
        for lane in 0..remaining_height {
            group[lane] = src[lane * width + sn + x as usize];
        }
    }
}

fn v8dwt_interleave_partial_h(
    dwt: &mut V8DwtBufMut<'_>,
    sa: &SparseArray,
    sa_line: u32,
    remaining_height: u32,
) {
    for lane in 0..remaining_height {
        let ret = sparse_array_read(
            sa,
            dwt.win_l_x0,
            sa_line + lane,
            dwt.win_l_x1,
            sa_line + lane + 1,
            dwt.band_lane_ptr(true, dwt.win_l_x0, lane),
            2 * NB_ELTS_V8,
            0,
            true,
        );
        assert!(ret);

        let ret = sparse_array_read(
            sa,
            dwt.sn as u32 + dwt.win_h_x0,
            sa_line + lane,
            dwt.sn as u32 + dwt.win_h_x1,
            sa_line + lane + 1,
            dwt.band_lane_ptr(false, dwt.win_h_x0, lane),
            2 * NB_ELTS_V8,
            0,
            true,
        );
        assert!(ret);
    }
}

fn v8dwt_interleave_v(
    dwt: &mut V8DwtBufMut<'_>,
    src: &[f32],
    width: usize,
    nb_elts_read: usize,
) {
    let cas = dwt.cas as usize;
    let high_cas = (1 - dwt.cas) as usize;
    let sn = dwt.sn as usize;
    for y in dwt.win_l_x0..dwt.win_l_x1 {
        let row = &src[y as usize * width..][..nb_elts_read];
        dwt.group_mut(cas + 2 * y as usize)[..nb_elts_read].copy_from_slice(row);
    }
    for y in dwt.win_h_x0..dwt.win_h_x1 {
        let row = &src[(sn + y as usize) * width..][..nb_elts_read];
        dwt.group_mut(high_cas + 2 * y as usize)[..nb_elts_read]
            .copy_from_slice(row);
    }
}

fn v8dwt_interleave_partial_v(
    dwt: &mut V8DwtBufMut<'_>,
    sa: &SparseArray,
    sa_col: u32,
    nb_elts_read: u32,
) {
    let ret = sparse_array_read(
        sa,
        sa_col,
        dwt.win_l_x0,
        sa_col + nb_elts_read,
        dwt.win_l_x1,
        dwt.band_sample_ptr(true, dwt.win_l_x0),
        1,
        2 * NB_ELTS_V8,
        true,
    );
    assert!(ret);

    let ret = sparse_array_read(
        sa,
        sa_col,
        dwt.sn as u32 + dwt.win_h_x0,
        sa_col + nb_elts_read,
        dwt.sn as u32 + dwt.win_h_x1,
        dwt.band_sample_ptr(false, dwt.win_h_x0),
        1,
        2 * NB_ELTS_V8,
        true,
    );
    assert!(ret);
}

fn v8dwt_decode(dwt: &mut V8DwtBufMut<'_>) {
    let sn = dwt.sn;
    let dn = dwt.dn;
    let cas = dwt.cas;
    let win_l_x0 = dwt.win_l_x0 as usize;
    let win_l_x1 = dwt.win_l_x1 as usize;
    let win_h_x0 = dwt.win_h_x0 as usize;
    let win_h_x1 = dwt.win_h_x1 as usize;
    let max_len = (sn.max(0) as usize).saturating_add(dn.max(0) as usize);
    let buf = dwt
        .as_f32_slice(max_len)
        .expect("packed 9-7 scratch length overflow");
    v8_decode_safe(buf, sn, dn, cas, win_l_x0, win_l_x1, win_h_x0, win_h_x1);
}

fn scatter_row_block_from_packed(
    dwt: &mut V8DwtBufMut<'_>,
    dst: &mut [f32],
    width: usize,
    rw: usize,
    rows: usize,
) {
    for x in 0..rw {
        let group = dwt.group_mut(x);
        for lane in 0..rows {
            dst[lane * width + x] = group[lane];
        }
    }
}

fn scatter_col_block_from_packed(
    dwt: &mut V8DwtBufMut<'_>,
    dst: &mut [f32],
    width: usize,
    rh: usize,
    cols: usize,
) {
    for y in 0..rh {
        let group = dwt.group_mut(y);
        dst[y * width..y * width + cols].copy_from_slice(&group[..cols]);
    }
}

#[derive(Copy, Clone)]
struct BandWindow1D97 {
    low0: u32,
    low1: u32,
    high0: u32,
    high1: u32,
}

#[derive(Copy, Clone)]
struct PartialWindows97 {
    x: BandWindow1D97,
    y: BandWindow1D97,
    tr_x0: u32,
    tr_x1: u32,
    tr_y0: u32,
    tr_y1: u32,
}

fn read_final_window_from_sparse_array_f32(
    sa: &SparseArray,
    tr_max: &opj_tcd_resolution_t,
    data_win: *mut OPJ_INT32,
) {
    let ret = sparse_array_read(
        sa,
        tr_max.win_x0.wrapping_sub(tr_max.x0 as u32),
        tr_max.win_y0.wrapping_sub(tr_max.y0 as u32),
        tr_max.win_x1.wrapping_sub(tr_max.x0 as u32),
        tr_max.win_y1.wrapping_sub(tr_max.y0 as u32),
        data_win,
        1,
        tr_max.win_x1.wrapping_sub(tr_max.win_x0),
        true,
    );
    assert!(ret);
}

fn compute_partial_windows_97(
    num_resolutions: u32,
    resno: u32,
    tr: &opj_tcd_resolution_t,
    filter_width: u32,
    win_tcx0: u32,
    win_tcy0: u32,
    win_tcx1: u32,
    win_tcy1: u32,
    rw: u32,
    rh: u32,
    h_sn: u32,
    h_dn: u32,
    h_cas: i32,
    v_sn: u32,
    v_dn: u32,
    v_cas: i32,
) -> PartialWindows97 {
    let (mut win_ll_x0, mut win_ll_y0, mut win_ll_x1, mut win_ll_y1) = dwt_band_coordinates(
        num_resolutions,
        resno,
        0,
        win_tcx0,
        win_tcy0,
        win_tcx1,
        win_tcy1,
    );
    let (mut win_hl_x0, _, mut win_hl_x1, _) = dwt_band_coordinates(
        num_resolutions,
        resno,
        1,
        win_tcx0,
        win_tcy0,
        win_tcx1,
        win_tcy1,
    );
    let (_, mut win_lh_y0, _, mut win_lh_y1) = dwt_band_coordinates(
        num_resolutions,
        resno,
        2,
        win_tcx0,
        win_tcy0,
        win_tcx1,
        win_tcy1,
    );

    let tr_ll_x0 = tr.bands[1].x0 as u32;
    let tr_ll_y0 = tr.bands[0].y0 as u32;
    let tr_hl_x0 = tr.bands[0].x0 as u32;
    let tr_lh_y0 = tr.bands[1].y0 as u32;

    win_ll_x0 = opj_uint_subs(win_ll_x0, tr_ll_x0);
    win_ll_y0 = opj_uint_subs(win_ll_y0, tr_ll_y0);
    win_ll_x1 = opj_uint_subs(win_ll_x1, tr_ll_x0);
    win_ll_y1 = opj_uint_subs(win_ll_y1, tr_ll_y0);
    win_hl_x0 = opj_uint_subs(win_hl_x0, tr_hl_x0);
    win_hl_x1 = opj_uint_subs(win_hl_x1, tr_hl_x0);
    win_lh_y0 = opj_uint_subs(win_lh_y0, tr_lh_y0);
    win_lh_y1 = opj_uint_subs(win_lh_y1, tr_lh_y0);

    dwt_segment_grow(filter_width, h_sn, &mut win_ll_x0, &mut win_ll_x1);
    dwt_segment_grow(filter_width, h_dn, &mut win_hl_x0, &mut win_hl_x1);
    dwt_segment_grow(filter_width, v_sn, &mut win_ll_y0, &mut win_ll_y1);
    dwt_segment_grow(filter_width, v_dn, &mut win_lh_y0, &mut win_lh_y1);

    let (tr_x0, tr_x1) = if h_cas == 0 {
        (
            opj_uint_min(2 * win_ll_x0, 2 * win_hl_x0 + 1),
            opj_uint_min(opj_uint_max(2 * win_ll_x1, 2 * win_hl_x1 + 1), rw),
        )
    } else {
        (
            opj_uint_min(2 * win_hl_x0, 2 * win_ll_x0 + 1),
            opj_uint_min(opj_uint_max(2 * win_hl_x1, 2 * win_ll_x1 + 1), rw),
        )
    };
    let (tr_y0, tr_y1) = if v_cas == 0 {
        (
            opj_uint_min(2 * win_ll_y0, 2 * win_lh_y0 + 1),
            opj_uint_min(opj_uint_max(2 * win_ll_y1, 2 * win_lh_y1 + 1), rh),
        )
    } else {
        (
            opj_uint_min(2 * win_lh_y0, 2 * win_ll_y0 + 1),
            opj_uint_min(opj_uint_max(2 * win_lh_y1, 2 * win_ll_y1 + 1), rh),
        )
    };

    PartialWindows97 {
        x: BandWindow1D97 {
            low0: win_ll_x0,
            low1: win_ll_x1,
            high0: win_hl_x0,
            high1: win_hl_x1,
        },
        y: BandWindow1D97 {
            low0: win_ll_y0,
            low1: win_ll_y1,
            high0: win_lh_y0,
            high1: win_lh_y1,
        },
        tr_x0,
        tr_x1,
        tr_y0,
        tr_y1,
    }
}

fn horizontal_partial_row_overlaps(block_y: u32, rows: u32, windows: &PartialWindows97, v_sn: u32) -> bool {
    let block_end = block_y + rows;
    (block_end > windows.y.low0 && block_y < windows.y.low1)
        || (block_end > windows.y.high0 + v_sn && block_y < windows.y.high1 + v_sn)
}

fn decode_horizontal_partial_band(
    sa: &mut SparseArray,
    dwt: &mut V8DwtBufMut<'_>,
    rh: u32,
    v_sn: u32,
    windows: &PartialWindows97,
) -> bool {
    let mut j = 0;
    while j < rh {
        let rows = NB_ELTS_V8.min(rh - j);
        if horizontal_partial_row_overlaps(j, rows, windows, v_sn) {
            v8dwt_interleave_partial_h(dwt, sa, j, rows);
            v8dwt_decode(dwt);
            let block_end = j + rows;
            if !sparse_array_write(
                sa,
                windows.tr_x0,
                j,
                windows.tr_x1,
                block_end,
                dwt.sample_ptr(windows.tr_x0),
                NB_ELTS_V8,
                1,
                true,
            ) {
                return false;
            }
        }
        j += NB_ELTS_V8;
    }
    true
}

fn decode_vertical_partial_band(
    sa: &mut SparseArray,
    dwt: &mut V8DwtBufMut<'_>,
    windows: &PartialWindows97,
) -> bool {
    let mut j = windows.tr_x0;
    while j < windows.tr_x1 {
        let cols = NB_ELTS_V8.min(windows.tr_x1 - j);
        v8dwt_interleave_partial_v(dwt, sa, j, cols);
        v8dwt_decode(dwt);
        if !sparse_array_write(
            sa,
            j,
            windows.tr_y0,
            j + cols,
            windows.tr_y1,
            dwt.sample_ptr(windows.tr_y0),
            1,
            NB_ELTS_V8,
            true,
        ) {
            return false;
        }
        j += NB_ELTS_V8;
    }
    true
}

pub(super) fn opj_dwt_decode_tile_97(mut tile: DwtDecodeF32View<'_>, numres: u32) -> bool {
    if numres <= 1 {
        return true;
    }

    let resolutions = tile.tile.resolutions;
    let mut rw = (resolutions[0].x1 - resolutions[0].x0) as usize;
    let mut rh = (resolutions[0].y1 - resolutions[0].y0) as usize;
    let max_res = tile.tile.max_resolution();
    let stride = (max_res.x1 - max_res.x0) as usize;
    let max_len = dwt_max_resolution_slice(resolutions) as usize;
    let scratch_groups = match V8DwtBufMut::scratch_groups(max_len) {
        Some(groups) => groups,
        None => return false,
    };
    let mut scratch = match AlignedVec::<opj_v8_t>::new(scratch_groups, 16) {
        Some(buf) => buf,
        None => return false,
    };

    for resolution in resolutions.iter().skip(1) {
        let h_sn = rw as i32;
        let v_sn = rh as i32;
        rw = (resolution.x1 - resolution.x0) as usize;
        rh = (resolution.y1 - resolution.y0) as usize;
        let h_dn = rw as i32 - h_sn;
        let v_dn = rh as i32 - v_sn;

        {
            let mut h = V8DwtBufMut::new(scratch.as_mut_slice(), h_sn, h_dn, resolution.x0 % 2)
                .with_windows(0, h_sn as u32, 0, h_dn as u32);
            let mut j = 0usize;
            while j < rh {
                let rows = (NB_ELTS_V8 as usize).min(rh - j);
                let row_start = j * stride;
                v8dwt_interleave_h(&mut h, &tile.data[row_start..], stride, rows);
                v8dwt_decode(&mut h);
                scatter_row_block_from_packed(&mut h, &mut tile.data[row_start..], stride, rw, rows);
                j += NB_ELTS_V8 as usize;
            }
        }

        {
            let mut v = V8DwtBufMut::new(scratch.as_mut_slice(), v_sn, v_dn, resolution.y0 % 2)
                .with_windows(0, v_sn as u32, 0, v_dn as u32);
            let mut j = 0usize;
            while j < rw {
                let cols = (NB_ELTS_V8 as usize).min(rw - j);
                v8dwt_interleave_v(&mut v, &tile.data[j..], stride, cols);
                v8dwt_decode(&mut v);
                scatter_col_block_from_packed(&mut v, &mut tile.data[j..], stride, rh, cols);
                j += NB_ELTS_V8 as usize;
            }
        }
    }

    true
}

pub(super) fn opj_dwt_decode_partial_97(tile: DwtDecodeF32View<'_>, numres: u32) -> bool {
    let resolutions = tile.tile.resolutions;
    if numres == 0 || resolutions.is_empty() {
        return false;
    }

    let tr_max = &resolutions[numres as usize - 1];
    if tr_max.x0 == tr_max.x1 || tr_max.y0 == tr_max.y1 {
        return true;
    }

    let mut sa = match dwt_init_sparse_array(&tile.tile, numres) {
        Some(sa) => sa,
        None => return false,
    };

    if numres == 1 {
        read_final_window_from_sparse_array_f32(&sa, tr_max, tile.data_win);
        return true;
    }

    let max_len = dwt_max_resolution_slice(resolutions) as usize;
    let scratch_groups = match V8DwtBufMut::scratch_groups(max_len) {
        Some(groups) => groups,
        None => return false,
    };
    let mut scratch = match AlignedVec::<opj_v8_t>::new(scratch_groups, 16) {
        Some(buf) => buf,
        None => return false,
    };

    let filter_width = 4u32;
    let mut rw = (resolutions[0].x1 - resolutions[0].x0) as u32;
    let mut rh = (resolutions[0].y1 - resolutions[0].y0) as u32;

    for (resno, resolution) in resolutions.iter().enumerate().skip(1).take(numres as usize - 1) {
        let h_sn = rw;
        let v_sn = rh;
        rw = (resolution.x1 - resolution.x0) as u32;
        rh = (resolution.y1 - resolution.y0) as u32;
        let h_dn = rw - h_sn;
        let v_dn = rh - v_sn;
        let windows = compute_partial_windows_97(
            tile.tile.num_resolutions,
            resno as u32,
            resolution,
            filter_width,
            tile.tile.win_x0,
            tile.tile.win_y0,
            tile.tile.win_x1,
            tile.tile.win_y1,
            rw,
            rh,
            h_sn,
            h_dn,
            resolution.x0 % 2,
            v_sn,
            v_dn,
            resolution.y0 % 2,
        );

        {
            let mut h = V8DwtBufMut::new(
                scratch.as_mut_slice(),
                h_sn as i32,
                h_dn as i32,
                resolution.x0 % 2,
            )
            .with_windows(
                windows.x.low0,
                windows.x.low1,
                windows.x.high0,
                windows.x.high1,
            );
            if !decode_horizontal_partial_band(&mut sa, &mut h, rh, v_sn, &windows) {
                return false;
            }
        }

        {
            let mut v = V8DwtBufMut::new(
                scratch.as_mut_slice(),
                v_sn as i32,
                v_dn as i32,
                resolution.y0 % 2,
            )
            .with_windows(
                windows.y.low0,
                windows.y.low1,
                windows.y.high0,
                windows.y.high1,
            );
            if !decode_vertical_partial_band(&mut sa, &mut v, &windows) {
                return false;
            }
        }
    }

    read_final_window_from_sparse_array_f32(&sa, tr_max, tile.data_win);
    true
}
