use super::types::*;

/*
==========================================================
   DWT interface
==========================================================
*/

pub(super) fn encode_and_deinterleave_h_one_row_i32_safe(
    row: &mut [i32],
    tmp: &mut [i32],
    even: bool,
) {
    let width = row.len();
    debug_assert!(tmp.len() >= width);

    let sn = (width + if even { 1 } else { 0 }) >> 1;
    let dn = width - sn;

    if even {
        if width > 1 {
            for i in 0..sn.saturating_sub(1) {
                tmp[sn + i] = row[2 * i + 1] - ((row[2 * i] + row[2 * (i + 1)]) >> 1);
            }
            if width % 2 == 0 {
                let i = sn - 1;
                tmp[sn + i] = row[2 * i + 1] - row[2 * i];
            }

            row[0] += (tmp[sn] + tmp[sn] + 2) >> 2;
            for i in 1..dn {
                row[i] = row[2 * i] + ((tmp[sn + i - 1] + tmp[sn + i] + 2) >> 2);
            }
            if width % 2 == 1 {
                let i = dn - 1;
                row[i] = row[2 * i] + ((tmp[sn + i - 1] + tmp[sn + i - 1] + 2) >> 2);
            }
            row[sn..sn + dn].copy_from_slice(&tmp[sn..sn + dn]);
        }
    } else if width == 1 {
        row[0] *= 2;
    } else {
        tmp[sn] = row[0] - row[1];
        for i in 1..sn {
            tmp[sn + i] = row[2 * i] - ((row[2 * i + 1] + row[2 * (i - 1) + 1]) >> 1);
        }
        if width % 2 == 1 {
            let i = sn;
            tmp[sn + i] = row[2 * i] - row[2 * (i - 1) + 1];
        }

        for i in 0..dn.saturating_sub(1) {
            row[i] = row[2 * i + 1] + ((tmp[sn + i] + tmp[sn + i + 1] + 2) >> 2);
        }
        if width % 2 == 0 {
            let i = dn - 1;
            row[i] = row[2 * i + 1] + ((tmp[sn + i] + tmp[sn + i] + 2) >> 2);
        }
        row[sn..sn + dn].copy_from_slice(&tmp[sn..sn + dn]);
    }
}

pub(super) fn fetch_cols_vertical_pass_i32(
    array: &[i32],
    tmp: &mut [i32],
    height: usize,
    stride_width: usize,
    cols: usize,
) {
    let nb = NB_ELTS_V8 as usize;
    debug_assert!(cols <= nb);
    debug_assert!(tmp.len() >= height * nb);

    for row in 0..height {
        let src_base = row * stride_width;
        let dst_base = row * nb;
        tmp[dst_base..dst_base + cols].copy_from_slice(&array[src_base..src_base + cols]);
        for lane in cols..nb {
            tmp[dst_base + lane] = 0;
        }
    }
}

pub(super) fn deinterleave_v_cols_i32(
    src: &[i32],
    dst: &mut [i32],
    dn: usize,
    sn: usize,
    stride_width: usize,
    cas: usize,
    cols: usize,
) {
    let nb = NB_ELTS_V8 as usize;
    debug_assert!(cols <= nb);

    for i in 0..sn {
        let src_base = cas * nb + 2 * nb * i;
        let dst_base = i * stride_width;
        dst[dst_base..dst_base + cols].copy_from_slice(&src[src_base..src_base + cols]);
    }
    for i in 0..dn {
        let src_base = (1 - cas) * nb + 2 * nb * i;
        let dst_base = (sn + i) * stride_width;
        dst[dst_base..dst_base + cols].copy_from_slice(&src[src_base..src_base + cols]);
    }
}

pub(super) fn fetch_cols_vertical_pass_f32(
    array: &[f32],
    tmp: &mut [f32],
    height: usize,
    stride_width: usize,
    cols: usize,
) {
    let nb = NB_ELTS_V8 as usize;
    debug_assert!(cols <= nb);
    debug_assert!(tmp.len() >= height * nb);

    for row in 0..height {
        let src_base = row * stride_width;
        let dst_base = row * nb;
        tmp[dst_base..dst_base + cols].copy_from_slice(&array[src_base..src_base + cols]);
        for lane in cols..nb {
            tmp[dst_base + lane] = 0.0;
        }
    }
}

pub(super) fn deinterleave_v_cols_f32(
    src: &[f32],
    dst: &mut [f32],
    dn: usize,
    sn: usize,
    stride_width: usize,
    cas: usize,
    cols: usize,
) {
    let nb = NB_ELTS_V8 as usize;
    debug_assert!(cols <= nb);

    for i in 0..sn {
        let src_base = cas * nb + 2 * nb * i;
        let dst_base = i * stride_width;
        dst[dst_base..dst_base + cols].copy_from_slice(&src[src_base..src_base + cols]);
    }
    for i in 0..dn {
        let src_base = (1 - cas) * nb + 2 * nb * i;
        let dst_base = (sn + i) * stride_width;
        dst[dst_base..dst_base + cols].copy_from_slice(&src[src_base..src_base + cols]);
    }
}

pub(super) fn encode_and_deinterleave_v_i32_safe(
    array: &mut [i32],
    tmp: &mut [i32],
    height: usize,
    even: bool,
    stride_width: usize,
    cols: usize,
) {
    let sn = (height + if even { 1 } else { 0 }) >> 1;
    let dn = height - sn;
    let nb = NB_ELTS_V8 as usize;

    fetch_cols_vertical_pass_i32(array, tmp, height, stride_width, cols);

    let (low_offset, high_offset) = if even { (0usize, nb) } else { (nb, 0usize) };

    let s_idx = |i: usize, c: usize| low_offset + i * 2 * nb + c;
    let d_idx = |i: usize, c: usize| high_offset + i * 2 * nb + c;

    if even {
        if height > 1 {
            for i in 0..sn.saturating_sub(1) {
                for c in 0..nb {
                    let d = d_idx(i, c);
                    tmp[d] -= (tmp[s_idx(i, c)] + tmp[s_idx(i + 1, c)]) >> 1;
                }
            }
            if height % 2 == 0 {
                let i = sn - 1;
                for c in 0..nb {
                    let d = d_idx(i, c);
                    tmp[d] -= tmp[s_idx(i, c)];
                }
            }

            for c in 0..nb {
                let s = s_idx(0, c);
                let d = d_idx(0, c);
                tmp[s] += (tmp[d] + tmp[d] + 2) >> 2;
            }
            for i in 1..dn {
                for c in 0..nb {
                    let s = s_idx(i, c);
                    tmp[s] += (tmp[d_idx(i - 1, c)] + tmp[d_idx(i, c)] + 2) >> 2;
                }
            }
            if height % 2 == 1 {
                let i = dn - 1;
                for c in 0..nb {
                    let s = s_idx(i, c);
                    let d = d_idx(i - 1, c);
                    tmp[s] += (tmp[d] + tmp[d] + 2) >> 2;
                }
            }
        }
    } else if height == 1 {
        for c in 0..nb {
            let s = s_idx(0, c);
            tmp[s] *= 2;
        }
    } else {
        for c in 0..nb {
            let s = s_idx(0, c);
            tmp[s] -= tmp[d_idx(0, c)];
        }
        for i in 1..sn {
            for c in 0..nb {
                let s = s_idx(i, c);
                tmp[s] -= (tmp[d_idx(i, c)] + tmp[d_idx(i - 1, c)]) >> 1;
            }
        }
        if height % 2 == 1 {
            let i = sn;
            for c in 0..nb {
                let s = s_idx(i, c);
                tmp[s] -= tmp[d_idx(i - 1, c)];
            }
        }

        for i in 0..dn.saturating_sub(1) {
            for c in 0..nb {
                let d = d_idx(i, c);
                tmp[d] += (tmp[s_idx(i, c)] + tmp[s_idx(i + 1, c)] + 2) >> 2;
            }
        }
        if height % 2 == 0 {
            let i = dn - 1;
            for c in 0..nb {
                let d = d_idx(i, c);
                let s = s_idx(i, c);
                tmp[d] += (tmp[s] + tmp[s] + 2) >> 2;
            }
        }
    }

    let cas = if even { 0 } else { 1 };
    deinterleave_v_cols_i32(tmp, array, dn, sn, stride_width, cas, cols);
}
