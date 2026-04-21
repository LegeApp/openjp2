use super::types::*;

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
