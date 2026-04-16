use crate::foundation::math::*;
use crate::openjpeg::*;
use crate::numeric::sparse_array::*;
use crate::malloc::*;
use super::types::*;

extern "C" {
    fn memcpy(
        _: *mut core::ffi::c_void,
        _: *const core::ffi::c_void,
        _: usize,
    ) -> *mut core::ffi::c_void;
}

pub(super) fn opj_dwt_interleave_partial_h(
    dest: *mut OPJ_INT32,
    cas: OPJ_INT32,
    sa: &SparseArray,
    sa_line: OPJ_UINT32,
    sn: OPJ_UINT32,
    win_l_x0: OPJ_UINT32,
    win_l_x1: OPJ_UINT32,
    win_h_x0: OPJ_UINT32,
    win_h_x1: OPJ_UINT32,
) {
    unsafe {
        let ret = sparse_array_read(
            sa,
            win_l_x0,
            sa_line,
            win_l_x1,
            sa_line.wrapping_add(1u32),
            dest.offset(cas as isize)
                .offset((2u32).wrapping_mul(win_l_x0) as isize),
            2 as OPJ_UINT32,
            0 as OPJ_UINT32,
            true,
        );
        assert!(ret);
        let ret = sparse_array_read(
            sa,
            sn.wrapping_add(win_h_x0),
            sa_line,
            sn.wrapping_add(win_h_x1),
            sa_line.wrapping_add(1u32),
            dest.offset(1)
                .offset(-(cas as isize))
                .offset((2u32).wrapping_mul(win_h_x0) as isize),
            2 as OPJ_UINT32,
            0 as OPJ_UINT32,
            true,
        );
        assert!(ret);
    }
}
pub(super) fn opj_dwt_interleave_partial_v(
    dest: *mut OPJ_INT32,
    cas: OPJ_INT32,
    sa: &SparseArray,
    sa_col: OPJ_UINT32,
    nb_cols: OPJ_UINT32,
    sn: OPJ_UINT32,
    win_l_y0: OPJ_UINT32,
    win_l_y1: OPJ_UINT32,
    win_h_y0: OPJ_UINT32,
    win_h_y1: OPJ_UINT32,
) {
    unsafe {
        let ret = sparse_array_read(
            sa,
            sa_col,
            win_l_y0,
            sa_col.wrapping_add(nb_cols),
            win_l_y1,
            dest.offset((cas * 4i32) as isize)
                .offset(((2i32 * 4i32) as core::ffi::c_uint).wrapping_mul(win_l_y0) as isize),
            1 as OPJ_UINT32,
            (2i32 * 4i32) as OPJ_UINT32,
            true,
        );
        assert!(ret);
        let ret = sparse_array_read(
            sa,
            sa_col,
            sn.wrapping_add(win_h_y0),
            sa_col.wrapping_add(nb_cols),
            sn.wrapping_add(win_h_y1),
            dest.offset(((1i32 - cas) * 4i32) as isize)
                .offset(((2i32 * 4i32) as core::ffi::c_uint).wrapping_mul(win_h_y0) as isize),
            1 as OPJ_UINT32,
            (2i32 * 4i32) as OPJ_UINT32,
            true,
        );
        assert!(ret);
    }
}

pub(super) fn opj_dwt_get_band_coordinates(
    mut tilec: *mut opj_tcd_tilecomp_t,
    mut resno: OPJ_UINT32,
    mut bandno: OPJ_UINT32,
    mut tcx0: OPJ_UINT32,
    mut tcy0: OPJ_UINT32,
    mut tcx1: OPJ_UINT32,
    mut tcy1: OPJ_UINT32,
    mut tbx0: *mut OPJ_UINT32,
    mut tby0: *mut OPJ_UINT32,
    mut tbx1: *mut OPJ_UINT32,
    mut tby1: *mut OPJ_UINT32,
) {
    unsafe {
        /* Compute number of decomposition for this band. See table F-1 */
        let mut nb = if resno == 0u32 {
            (*tilec).numresolutions.wrapping_sub(1u32)
        } else {
            (*tilec).numresolutions.wrapping_sub(resno)
        };
        /* Map above tile-based coordinates to sub-band-based coordinates per */
        /* equation B-15 of the standard */
        let mut x0b = bandno & 1u32;
        let mut y0b = bandno >> 1i32;
        if !tbx0.is_null() {
            *tbx0 = if nb == 0u32 {
                tcx0
            } else if tcx0 <= ((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(x0b) {
                0u32
            } else {
                opj_uint_ceildivpow2(
                    tcx0.wrapping_sub(((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(x0b)),
                    nb,
                )
            }
        }
        if !tby0.is_null() {
            *tby0 = if nb == 0u32 {
                tcy0
            } else if tcy0 <= ((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(y0b) {
                0u32
            } else {
                opj_uint_ceildivpow2(
                    tcy0.wrapping_sub(((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(y0b)),
                    nb,
                )
            }
        }
        if !tbx1.is_null() {
            *tbx1 = if nb == 0u32 {
                tcx1
            } else if tcx1 <= ((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(x0b) {
                0u32
            } else {
                opj_uint_ceildivpow2(
                    tcx1.wrapping_sub(((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(x0b)),
                    nb,
                )
            }
        }
        if !tby1.is_null() {
            *tby1 = if nb == 0u32 {
                tcy1
            } else if tcy1 <= ((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(y0b) {
                0u32
            } else {
                opj_uint_ceildivpow2(
                    tcy1.wrapping_sub(((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(y0b)),
                    nb,
                )
            }
        };
    }
}
pub(super) fn opj_dwt_segment_grow(
    mut filter_width: OPJ_UINT32,
    mut max_size: OPJ_UINT32,
    mut start: *mut OPJ_UINT32,
    mut end: *mut OPJ_UINT32,
) {
    unsafe {
        *start = opj_uint_subs(*start, filter_width);
        *end = opj_uint_adds(*end, filter_width);
        *end = opj_uint_min(*end, max_size);
    }
}
pub(super) fn opj_dwt_init_sparse_array(
    mut tilec: *mut opj_tcd_tilecomp_t,
    mut numres: OPJ_UINT32,
) -> Option<SparseArray> {
    unsafe {
        let mut tr_max: *mut opj_tcd_resolution_t = &mut *(*tilec)
            .resolutions
            .offset(numres.wrapping_sub(1u32) as isize)
            as *mut opj_tcd_resolution_t;
        let mut w = ((*tr_max).x1 - (*tr_max).x0) as OPJ_UINT32;
        let mut h = ((*tr_max).y1 - (*tr_max).y0) as OPJ_UINT32;
        let mut resno: OPJ_UINT32 = 0;
        let mut bandno: OPJ_UINT32 = 0;
        let mut precno: OPJ_UINT32 = 0;
        let mut cblkno: OPJ_UINT32 = 0;
        let mut sa = SparseArray::new(
            w,
            h,
            opj_uint_min(w, 64 as OPJ_UINT32),
            opj_uint_min(h, 64 as OPJ_UINT32),
        )?;
        resno = 0 as OPJ_UINT32;
        while resno < numres {
            let mut res: *mut opj_tcd_resolution_t =
                &mut *(*tilec).resolutions.offset(resno as isize) as *mut opj_tcd_resolution_t;
            bandno = 0 as OPJ_UINT32;
            while bandno < (*res).numbands {
                let mut band: *mut opj_tcd_band_t =
                    &mut *(*res).bands.as_mut_ptr().offset(bandno as isize) as *mut opj_tcd_band_t;
                precno = 0 as OPJ_UINT32;
                while precno < (*res).pw.wrapping_mul((*res).ph) {
                    let mut precinct: *mut opj_tcd_precinct_t =
                        &mut *(*band).precincts.offset(precno as isize) as *mut opj_tcd_precinct_t;
                    cblkno = 0 as OPJ_UINT32;
                    while cblkno < (*precinct).cw.wrapping_mul((*precinct).ch) {
                        let mut cblk: *mut opj_tcd_cblk_dec_t =
                            &mut *(*precinct).cblks.dec.offset(cblkno as isize)
                                as *mut opj_tcd_cblk_dec_t;
                        if !(*cblk).decoded_data.is_null() {
                            let mut x = ((*cblk).x0 - (*band).x0) as OPJ_UINT32;
                            let mut y = ((*cblk).y0 - (*band).y0) as OPJ_UINT32;
                            let mut cblk_w = ((*cblk).x1 - (*cblk).x0) as OPJ_UINT32;
                            let mut cblk_h = ((*cblk).y1 - (*cblk).y0) as OPJ_UINT32;
                            if (*band).bandno & 1u32 != 0 {
                                let mut pres: *mut opj_tcd_resolution_t = &mut *(*tilec)
                                    .resolutions
                                    .offset(resno.wrapping_sub(1u32) as isize)
                                    as *mut opj_tcd_resolution_t;
                                x = x.wrapping_add(((*pres).x1 - (*pres).x0) as OPJ_UINT32)
                                    as OPJ_UINT32
                            }
                            if (*band).bandno & 2u32 != 0 {
                                let mut pres_0: *mut opj_tcd_resolution_t = &mut *(*tilec)
                                    .resolutions
                                    .offset(resno.wrapping_sub(1u32) as isize)
                                    as *mut opj_tcd_resolution_t;
                                y = (y as core::ffi::c_uint)
                                    .wrapping_add(((*pres_0).y1 - (*pres_0).y0) as OPJ_UINT32)
                                    as OPJ_UINT32
                            }
                            if !sparse_array_write(
                                &mut sa,
                                x,
                                y,
                                x.wrapping_add(cblk_w),
                                y.wrapping_add(cblk_h),
                                (*cblk).decoded_data,
                                1 as OPJ_UINT32,
                                cblk_w,
                                true,
                            ) {
                                return None;
                            }
                        }
                        cblkno += 1;
                    }
                    precno += 1;
                }
                bandno += 1;
            }
            resno += 1;
        }
        Some(sa)
    }
}

pub(super) fn opj_dwt_decode_partial_tile(
    mut tilec: *mut opj_tcd_tilecomp_t,
    mut numres: OPJ_UINT32,
) -> OPJ_BOOL {
    unsafe {
        let mut resno: OPJ_UINT32 = 0;
        let filter_width = 2u32;
        let mut tr = (*tilec).resolutions;
        let mut tr_max: *mut opj_tcd_resolution_t = &mut *(*tilec)
            .resolutions
            .offset(numres.wrapping_sub(1u32) as isize)
            as *mut opj_tcd_resolution_t;
        let mut rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
        let mut rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;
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
            let mut ret = sparse_array_read(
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
        let h_count = opj_dwt_max_resolution(tr, numres) as usize;
        if h_count > (usize::MAX / 4 / core::mem::size_of::<OPJ_INT32>()) {
            return 0i32;
        }
        let h_elems = h_count * 4;
        let mut _h_buf = match AlignedVec::<OPJ_INT32>::new(h_elems, 32) {
            Some(b) => b,
            None => return 0i32,
        };
        let buf = _h_buf.as_mut_slice();
        resno = 1 as OPJ_UINT32;
        while resno < numres {
            let mut i: OPJ_UINT32 = 0;
            let mut j: OPJ_UINT32 = 0;
            let mut win_ll_x0: OPJ_UINT32 = 0;
            let mut win_ll_y0: OPJ_UINT32 = 0;
            let mut win_ll_x1: OPJ_UINT32 = 0;
            let mut win_ll_y1: OPJ_UINT32 = 0;
            let mut win_hl_x0: OPJ_UINT32 = 0;
            let mut win_hl_x1: OPJ_UINT32 = 0;
            let mut win_lh_y0: OPJ_UINT32 = 0;
            let mut win_lh_y1: OPJ_UINT32 = 0;
            let mut win_tr_x0: OPJ_UINT32 = 0;
            let mut win_tr_x1: OPJ_UINT32 = 0;
            let mut win_tr_y0: OPJ_UINT32 = 0;
            let mut win_tr_y1: OPJ_UINT32 = 0;
            let mut tr_ll_x0: OPJ_UINT32 = 0;
            let mut tr_ll_y0: OPJ_UINT32 = 0;
            let mut tr_hl_x0: OPJ_UINT32 = 0;
            let mut tr_lh_y0: OPJ_UINT32 = 0;
            tr = tr.offset(1);
            let h_sn = rw as OPJ_INT32;
            let v_sn = rh as OPJ_INT32;
            rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
            rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;
            let h_dn = rw.wrapping_sub(h_sn as OPJ_UINT32) as OPJ_INT32;
            let h_cas = (*tr).x0 % 2i32;
            let v_dn = rh.wrapping_sub(v_sn as OPJ_UINT32) as OPJ_INT32;
            let v_cas = (*tr).y0 % 2i32;
            opj_dwt_get_band_coordinates(
                tilec, resno, 0 as OPJ_UINT32,
                win_tcx0, win_tcy0, win_tcx1, win_tcy1,
                &mut win_ll_x0, &mut win_ll_y0, &mut win_ll_x1, &mut win_ll_y1,
            );
            opj_dwt_get_band_coordinates(
                tilec, resno, 1 as OPJ_UINT32,
                win_tcx0, win_tcy0, win_tcx1, win_tcy1,
                &mut win_hl_x0, std::ptr::null_mut::<OPJ_UINT32>(),
                &mut win_hl_x1, std::ptr::null_mut::<OPJ_UINT32>(),
            );
            opj_dwt_get_band_coordinates(
                tilec, resno, 2 as OPJ_UINT32,
                win_tcx0, win_tcy0, win_tcx1, win_tcy1,
                std::ptr::null_mut::<OPJ_UINT32>(), &mut win_lh_y0,
                std::ptr::null_mut::<OPJ_UINT32>(), &mut win_lh_y1,
            );
            tr_ll_x0 = (*tr).bands[1_usize].x0 as OPJ_UINT32;
            tr_ll_y0 = (*tr).bands[0_usize].y0 as OPJ_UINT32;
            tr_hl_x0 = (*tr).bands[0_usize].x0 as OPJ_UINT32;
            tr_lh_y0 = (*tr).bands[1_usize].y0 as OPJ_UINT32;
            win_ll_x0 = opj_uint_subs(win_ll_x0, tr_ll_x0);
            win_ll_y0 = opj_uint_subs(win_ll_y0, tr_ll_y0);
            win_ll_x1 = opj_uint_subs(win_ll_x1, tr_ll_x0);
            win_ll_y1 = opj_uint_subs(win_ll_y1, tr_ll_y0);
            win_hl_x0 = opj_uint_subs(win_hl_x0, tr_hl_x0);
            win_hl_x1 = opj_uint_subs(win_hl_x1, tr_hl_x0);
            win_lh_y0 = opj_uint_subs(win_lh_y0, tr_lh_y0);
            win_lh_y1 = opj_uint_subs(win_lh_y1, tr_lh_y0);
            opj_dwt_segment_grow(filter_width, h_sn as OPJ_UINT32, &mut win_ll_x0, &mut win_ll_x1);
            opj_dwt_segment_grow(filter_width, h_dn as OPJ_UINT32, &mut win_hl_x0, &mut win_hl_x1);
            opj_dwt_segment_grow(filter_width, v_sn as OPJ_UINT32, &mut win_ll_y0, &mut win_ll_y1);
            opj_dwt_segment_grow(filter_width, v_dn as OPJ_UINT32, &mut win_lh_y0, &mut win_lh_y1);
            if h_cas == 0i32 {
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
            if v_cas == 0i32 {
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
            // Horizontal pass
            j = 0 as OPJ_UINT32;
            while j < rh {
                if j >= win_ll_y0 && j < win_ll_y1
                    || j >= win_lh_y0.wrapping_add(v_sn as OPJ_UINT32)
                        && j < win_lh_y1.wrapping_add(v_sn as OPJ_UINT32)
                {
                    // Edge-condition zeroing (safe)
                    if win_tr_x1 >= 1u32 && win_tr_x1 < rw {
                        buf[win_tr_x1 as usize - 1] = 0i32;
                    }
                    if win_tr_x1 < rw {
                        buf[win_tr_x1 as usize] = 0i32;
                    }
                    // Interleave from sparse array (boundary — uses buf.as_mut_ptr())
                    opj_dwt_interleave_partial_h(
                        buf.as_mut_ptr(),
                        h_cas,
                        &sa,
                        j,
                        h_sn as OPJ_UINT32,
                        win_ll_x0, win_ll_x1,
                        win_hl_x0, win_hl_x1,
                    );
                    // Partial decode (safe via DwtBuf)
                    {
                        let mut dwt = DwtBuf::new(buf, h_sn, h_dn, h_cas);
                        dwt.decode_partial_1(
                            win_ll_x0 as OPJ_INT32,
                            win_ll_x1 as OPJ_INT32,
                            win_hl_x0 as OPJ_INT32,
                            win_hl_x1 as OPJ_INT32,
                        );
                    }
                    // Write back to sparse array (boundary — uses buf.as_ptr())
                    if !sparse_array_write(
                        &mut sa,
                        win_tr_x0,
                        j,
                        win_tr_x1,
                        j.wrapping_add(1u32),
                        buf[win_tr_x0 as usize..].as_mut_ptr(),
                        1 as OPJ_UINT32,
                        0 as OPJ_UINT32,
                        true,
                    ) {
                        return 0i32;
                    }
                }
                j += 1;
            }
            // Vertical pass
            i = win_tr_x0;
            while i < win_tr_x1 {
                let mut nb_cols = opj_uint_min(4u32, win_tr_x1.wrapping_sub(i));
                // Interleave from sparse array (boundary — uses buf.as_mut_ptr())
                opj_dwt_interleave_partial_v(
                    buf.as_mut_ptr(),
                    v_cas,
                    &sa,
                    i,
                    nb_cols,
                    v_sn as OPJ_UINT32,
                    win_ll_y0, win_ll_y1,
                    win_lh_y0, win_lh_y1,
                );
                // Partial parallel decode (safe via DwtBuf)
                {
                    let mut dwt = DwtBuf::new(buf, v_sn, v_dn, v_cas);
                    dwt.decode_partial_1_parallel(
                        win_ll_y0 as OPJ_INT32,
                        win_ll_y1 as OPJ_INT32,
                        win_lh_y0 as OPJ_INT32,
                        win_lh_y1 as OPJ_INT32,
                    );
                }
                // Write back to sparse array (boundary — uses buf.as_ptr())
                if !sparse_array_write(
                    &mut sa,
                    i,
                    win_tr_y0,
                    i.wrapping_add(nb_cols),
                    win_tr_y1,
                    buf[(4u32).wrapping_mul(win_tr_y0) as usize..].as_mut_ptr(),
                    1 as OPJ_UINT32,
                    4 as OPJ_UINT32,
                    true,
                ) {
                    return 0i32;
                }
                i = (i as core::ffi::c_uint).wrapping_add(nb_cols) as OPJ_UINT32
            }
            resno += 1;
        }
        let mut ret_0 = sparse_array_read(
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
        1i32
    }
}


