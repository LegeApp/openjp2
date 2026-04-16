use crate::openjpeg::*;
use super::types::*;

pub(super) fn opj_dwt_deinterleave_h(
    mut a: *const OPJ_INT32,
    mut b: *mut OPJ_INT32,
    mut dn: OPJ_INT32,
    mut sn: OPJ_INT32,
    mut cas: OPJ_INT32,
) {
    unsafe {
        let mut i: OPJ_INT32 = 0;
        let mut l_dest = b;
        let mut l_src = a.offset(cas as isize);
        i = 0i32;
        while i < sn {
            let fresh0 = l_dest;
            l_dest = l_dest.offset(1);
            *fresh0 = *l_src;
            l_src = l_src.offset(2);
            i += 1
        }
        l_dest = b.offset(sn as isize);
        l_src = a.offset(1).offset(-(cas as isize));
        i = 0i32;
        while i < dn {
            let fresh1 = l_dest;
            l_dest = l_dest.offset(1);
            *fresh1 = *l_src;
            l_src = l_src.offset(2);
            i += 1
        }
    }
}

/// Safe horizontal 5-3 inverse DWT for one row.
/// Interleaves from row into buf, applies inverse wavelet, copies result back.
pub(super) fn idwt53_h_safe(buf: &mut [i32], sn: i32, dn: i32, cas: i32, row: &mut [i32]) {
    // Interleave: scatter from contiguous row into interleaved buf
    // Low pass coefficients: row[0..sn] → buf[cas], buf[cas+2], ...
    for i in 0..sn as usize {
        buf[cas as usize + 2 * i] = row[i];
    }
    // High pass coefficients: row[sn..sn+dn] → buf[1-cas], buf[3-cas], ...
    for i in 0..dn as usize {
        buf[(1 - cas) as usize + 2 * i] = row[sn as usize + i];
    }
    // Inverse wavelet transform
    {
        let mut dwt = DwtBuf::new(buf, sn, dn, cas);
        dwt.decode_1();
    }
    // Copy back
    let total = (sn + dn) as usize;
    row[..total].copy_from_slice(&buf[..total]);
}

/// Safe vertical 5-3 inverse DWT for nb_cols adjacent columns.
/// For each column, gathers strided data into buf, transforms, and scatters back.
pub(super) fn idwt53_v_safe(
    buf: &mut [i32],
    sn: i32,
    dn: i32,
    cas: i32,
    tile_data: &mut [i32],
    col_start: usize,
    stride: usize,
    nb_cols: usize,
) {
    let total = (sn + dn) as usize;
    for c in 0..nb_cols {
        let col = col_start + c;
        // Interleave: gather from strided column into buf
        // Low pass
        for k in 0..sn as usize {
            buf[cas as usize + 2 * k] = tile_data[col + k * stride];
        }
        // High pass
        for k in 0..dn as usize {
            buf[(1 - cas) as usize + 2 * k] = tile_data[col + (sn as usize + k) * stride];
        }
        // Inverse wavelet transform
        {
            let mut dwt = DwtBuf::new(buf, sn, dn, cas);
            dwt.decode_1();
        }
        // Copy back with stride
        for k in 0..total {
            tile_data[col + k * stride] = buf[k];
        }
    }
}


