use super::types::*;
use crate::foundation::math::*;
use crate::malloc::*;
use crate::numeric::sparse_array::*;
use crate::openjpeg::*;

pub(super) fn dwt_interleave_partial_h(
    dest: &mut [i32],
    cas: i32,
    sa: &SparseArray,
    sa_line: u32,
    sn: u32,
    win_l_x0: u32,
    win_l_x1: u32,
    win_h_x0: u32,
    win_h_x1: u32,
) {
    let low_start = cas as usize + 2 * win_l_x0 as usize;
    let ret = sparse_array_read(
        sa,
        win_l_x0,
        sa_line,
        win_l_x1,
        sa_line.wrapping_add(1u32),
        dest[low_start..].as_mut_ptr(),
        2,
        0,
        true,
    );
    assert!(ret);

    let high_start = (1 - cas) as usize + 2 * win_h_x0 as usize;
    let ret = sparse_array_read(
        sa,
        sn.wrapping_add(win_h_x0),
        sa_line,
        sn.wrapping_add(win_h_x1),
        sa_line.wrapping_add(1u32),
        dest[high_start..].as_mut_ptr(),
        2,
        0,
        true,
    );
    assert!(ret);
}
pub(super) fn dwt_interleave_partial_v(
    dest: &mut [i32],
    cas: i32,
    sa: &SparseArray,
    sa_col: u32,
    nb_cols: u32,
    sn: u32,
    win_l_y0: u32,
    win_l_y1: u32,
    win_h_y0: u32,
    win_h_y1: u32,
) {
    const PARTIAL_COLS: usize = 4;

    let low_start = cas as usize * PARTIAL_COLS + 2 * PARTIAL_COLS * win_l_y0 as usize;
    let ret = sparse_array_read(
        sa,
        sa_col,
        win_l_y0,
        sa_col.wrapping_add(nb_cols),
        win_l_y1,
        dest[low_start..].as_mut_ptr(),
        1,
        (2 * PARTIAL_COLS) as u32,
        true,
    );
    assert!(ret);

    let high_start = (1 - cas) as usize * PARTIAL_COLS + 2 * PARTIAL_COLS * win_h_y0 as usize;
    let ret = sparse_array_read(
        sa,
        sa_col,
        sn.wrapping_add(win_h_y0),
        sa_col.wrapping_add(nb_cols),
        sn.wrapping_add(win_h_y1),
        dest[high_start..].as_mut_ptr(),
        1,
        (2 * PARTIAL_COLS) as u32,
        true,
    );
    assert!(ret);
}

pub(super) fn dwt_band_coordinates(
    num_resolutions: u32,
    resno: u32,
    bandno: u32,
    tcx0: u32,
    tcy0: u32,
    tcx1: u32,
    tcy1: u32,
) -> (u32, u32, u32, u32) {
    let nb = if resno == 0 {
        num_resolutions.wrapping_sub(1)
    } else {
        num_resolutions.wrapping_sub(resno)
    };
    let x0b = bandno & 1;
    let y0b = bandno >> 1;

    let map_coord = |tc: u32, b0: u32| -> u32 {
        if nb == 0 {
            tc
        } else if tc <= (1u32 << nb.wrapping_sub(1)).wrapping_mul(b0) {
            0
        } else {
            opj_uint_ceildivpow2(
                tc.wrapping_sub((1u32 << nb.wrapping_sub(1)).wrapping_mul(b0)),
                nb,
            )
        }
    };

    (
        map_coord(tcx0, x0b),
        map_coord(tcy0, y0b),
        map_coord(tcx1, x0b),
        map_coord(tcy1, y0b),
    )
}

pub(super) fn dwt_segment_grow(filter_width: u32, max_size: u32, start: &mut u32, end: &mut u32) {
    *start = opj_uint_subs(*start, filter_width);
    *end = opj_uint_adds(*end, filter_width);
    *end = opj_uint_min(*end, max_size);
}

pub(super) fn dwt_init_sparse_array(
    tile: &DwtTileCompView<'_>,
    numres: u32,
) -> Option<SparseArray> {
    unsafe {
        let resolutions = tile.resolutions;
        let tr_max = &resolutions[numres.wrapping_sub(1) as usize];
        let w = (tr_max.x1 - tr_max.x0) as u32;
        let h = (tr_max.y1 - tr_max.y0) as u32;
        let mut sa = SparseArray::new(w, h, opj_uint_min(w, 64), opj_uint_min(h, 64))?;

        for (resno, res) in resolutions.iter().enumerate() {
            let resno = resno as u32;
            let precinct_count = (res.pw as usize).saturating_mul(res.ph as usize);
            let prev_resolution = resno.checked_sub(1).map(|idx| &resolutions[idx as usize]);

            for band in res.bands.iter().take(res.numbands as usize) {
                let precincts = core::slice::from_raw_parts(band.precincts, precinct_count);
                for precinct in precincts {
                    let cblk_count = (precinct.cw as usize).saturating_mul(precinct.ch as usize);
                    let cblks = core::slice::from_raw_parts(precinct.cblks.dec, cblk_count);
                    for cblk in cblks {
                        if cblk.decoded_data.is_null() {
                            continue;
                        }

                        let mut x = (cblk.x0 - band.x0) as u32;
                        let mut y = (cblk.y0 - band.y0) as u32;
                        let cblk_w = (cblk.x1 - cblk.x0) as u32;
                        let cblk_h = (cblk.y1 - cblk.y0) as u32;

                        if band.bandno & 1 != 0 {
                            if let Some(prev) = prev_resolution {
                                x = x.wrapping_add((prev.x1 - prev.x0) as u32);
                            }
                        }
                        if band.bandno & 2 != 0 {
                            if let Some(prev) = prev_resolution {
                                y = y.wrapping_add((prev.y1 - prev.y0) as u32);
                            }
                        }

                        if !sparse_array_write(
                            &mut sa,
                            x,
                            y,
                            x.wrapping_add(cblk_w),
                            y.wrapping_add(cblk_h),
                            cblk.decoded_data,
                            1,
                            cblk_w,
                            true,
                        ) {
                            return None;
                        }
                    }
                }
            }
        }
        Some(sa)
    }
}

#[derive(Copy, Clone)]
struct BandWindow1D {
    low0: u32,
    low1: u32,
    high0: u32,
    high1: u32,
}

#[derive(Copy, Clone)]
struct PartialWindows53 {
    x: BandWindow1D,
    y: BandWindow1D,
    tr_x0: u32,
    tr_x1: u32,
    tr_y0: u32,
    tr_y1: u32,
}

const PARTIAL_COLS_53: usize = 4;

fn read_final_window_from_sparse_array_i32(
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

fn band_coordinates(
    num_resolutions: u32,
    resno: u32,
    bandno: u32,
    tcx0: u32,
    tcy0: u32,
    tcx1: u32,
    tcy1: u32,
) -> (u32, u32, u32, u32) {
    dwt_band_coordinates(num_resolutions, resno, bandno, tcx0, tcy0, tcx1, tcy1)
}

fn compute_partial_windows_53(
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
) -> PartialWindows53 {
    let (mut win_ll_x0, mut win_ll_y0, mut win_ll_x1, mut win_ll_y1) = band_coordinates(
        num_resolutions,
        resno,
        0,
        win_tcx0,
        win_tcy0,
        win_tcx1,
        win_tcy1,
    );
    let (mut win_hl_x0, _, mut win_hl_x1, _) = band_coordinates(
        num_resolutions,
        resno,
        1,
        win_tcx0,
        win_tcy0,
        win_tcx1,
        win_tcy1,
    );
    let (_, mut win_lh_y0, _, mut win_lh_y1) = band_coordinates(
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

    PartialWindows53 {
        x: BandWindow1D {
            low0: win_ll_x0,
            low1: win_ll_x1,
            high0: win_hl_x0,
            high1: win_hl_x1,
        },
        y: BandWindow1D {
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

fn horizontal_partial_row_overlaps(windows: &PartialWindows53, row: u32, v_sn: u32) -> bool {
    (row >= windows.y.low0 && row < windows.y.low1)
        || (row >= windows.y.high0.wrapping_add(v_sn) && row < windows.y.high1.wrapping_add(v_sn))
}

fn decode_horizontal_partial_band(
    sa: &mut SparseArray,
    scratch: &mut [i32],
    windows: &PartialWindows53,
    h_sn: i32,
    h_dn: i32,
    h_cas: i32,
    v_sn: u32,
    rh: u32,
) -> bool {
    for row in 0..rh {
        if !horizontal_partial_row_overlaps(windows, row, v_sn) {
            continue;
        }

        if windows.tr_x1 >= 1 && windows.tr_x1 < h_sn as u32 + h_dn as u32 {
            scratch[windows.tr_x1 as usize - 1] = 0;
        }
        if windows.tr_x1 < h_sn as u32 + h_dn as u32 {
            scratch[windows.tr_x1 as usize] = 0;
        }

        dwt_interleave_partial_h(
            scratch,
            h_cas,
            sa,
            row,
            h_sn as u32,
            windows.x.low0,
            windows.x.low1,
            windows.x.high0,
            windows.x.high1,
        );
        {
            let mut dwt = DwtBuf::new(scratch, h_sn, h_dn, h_cas);
            dwt.decode_partial_1(
                windows.x.low0 as i32,
                windows.x.low1 as i32,
                windows.x.high0 as i32,
                windows.x.high1 as i32,
            );
        }
        if !sparse_array_write(
            sa,
            windows.tr_x0,
            row,
            windows.tr_x1,
            row + 1,
            scratch[windows.tr_x0 as usize..].as_mut_ptr(),
            1,
            0,
            true,
        ) {
            return false;
        }
    }
    true
}

fn decode_vertical_partial_band(
    sa: &mut SparseArray,
    scratch: &mut [i32],
    windows: &PartialWindows53,
    v_sn: i32,
    v_dn: i32,
    v_cas: i32,
) -> bool {
    let mut col = windows.tr_x0;
    while col < windows.tr_x1 {
        let nb_cols = (windows.tr_x1 - col).min(PARTIAL_COLS_53 as u32);
        dwt_interleave_partial_v(
            scratch,
            v_cas,
            sa,
            col,
            nb_cols,
            v_sn as u32,
            windows.y.low0,
            windows.y.low1,
            windows.y.high0,
            windows.y.high1,
        );
        {
            let mut dwt = DwtBuf::new(scratch, v_sn, v_dn, v_cas);
            dwt.decode_partial_1_parallel(
                windows.y.low0 as i32,
                windows.y.low1 as i32,
                windows.y.high0 as i32,
                windows.y.high1 as i32,
            );
        }
        if !sparse_array_write(
            sa,
            col,
            windows.tr_y0,
            col + nb_cols,
            windows.tr_y1,
            scratch[PARTIAL_COLS_53 * windows.tr_y0 as usize..].as_mut_ptr(),
            1,
            PARTIAL_COLS_53 as u32,
            true,
        ) {
            return false;
        }
        col += nb_cols;
    }
    true
}

pub(super) fn dwt_decode_partial_tile(tile: DwtDecodeI32View<'_>, numres: u32) -> bool {
    let filter_width = 2u32;
    let resolutions = tile.tile.resolutions;
    let tr_max = &resolutions[numres as usize - 1];
    let (mut rw, mut rh) = resolution_span(&resolutions[0]);
    let win_tcx0 = tile.tile.win_x0;
    let win_tcy0 = tile.tile.win_y0;
    let win_tcx1 = tile.tile.win_x1;
    let win_tcy1 = tile.tile.win_y1;
    if tr_max.x0 == tr_max.x1 || tr_max.y0 == tr_max.y1 {
        return true;
    }
    let mut sa = if let Some(sa) = dwt_init_sparse_array(&tile.tile, numres) {
        sa
    } else {
        return false;
    };
    if numres == 1u32 {
        read_final_window_from_sparse_array_i32(&sa, tr_max, tile.data_win.as_mut_ptr());
        return true;
    }
    let h_count = dwt_max_resolution_slice(resolutions) as usize;
    if h_count > (usize::MAX / PARTIAL_COLS_53 / core::mem::size_of::<OPJ_INT32>()) {
        return false;
    }
    let h_elems = h_count * PARTIAL_COLS_53;
    let mut _h_buf = match AlignedVec::<OPJ_INT32>::new(h_elems, 32) {
        Some(b) => b,
        None => return false,
    };
    let buf = _h_buf.as_mut_slice();

    for (resno, tr) in resolutions.iter().enumerate().skip(1) {
        let resno = resno as u32;
        let h_sn = rw as i32;
        let v_sn = rh as i32;
        (rw, rh) = resolution_span(tr);
        let rw_u32 = rw as u32;
        let rh_u32 = rh as u32;
        let h_dn = rw as i32 - h_sn;
        let h_cas = tr.x0 % 2i32;
        let v_dn = rh as i32 - v_sn;
        let v_cas = tr.y0 % 2i32;
        let windows = compute_partial_windows_53(
            tile.tile.num_resolutions,
            resno,
            tr,
            filter_width,
            win_tcx0,
            win_tcy0,
            win_tcx1,
            win_tcy1,
            rw_u32,
            rh_u32,
            h_sn as u32,
            h_dn as u32,
            h_cas,
            v_sn as u32,
            v_dn as u32,
            v_cas,
        );
        if !decode_horizontal_partial_band(
            &mut sa,
            buf,
            &windows,
            h_sn,
            h_dn,
            h_cas,
            v_sn as u32,
            rh_u32,
        ) {
            return false;
        }
        if !decode_vertical_partial_band(&mut sa, buf, &windows, v_sn, v_dn, v_cas) {
            return false;
        }
    }
    read_final_window_from_sparse_array_i32(&sa, tr_max, tile.data_win.as_mut_ptr());
    true
}
