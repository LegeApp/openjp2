use crate::openjpeg::*;
use crate::malloc::*;
use super::types::*;

extern "C" {
    fn memcpy(
        _: *mut core::ffi::c_void,
        _: *const core::ffi::c_void,
        _: usize,
    ) -> *mut core::ffi::c_void;
}
use super::int53::*;
use super::layout::*;
use super::real97::*;
use super::partial::*;

pub(super) fn opj_dwt_encode_procedure(
    mut tilec: *mut opj_tcd_tilecomp_t,
    mut p_encode_and_deinterleave_v: opj_encode_and_deinterleave_v_fnptr_type,
    mut p_encode_and_deinterleave_h_one_row: opj_encode_and_deinterleave_h_one_row_fnptr_type,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_INT32 = 0;
        let mut w: OPJ_UINT32 = 0;
        let mut l: OPJ_INT32 = 0;
        let mut l_cur_res = std::ptr::null_mut::<opj_tcd_resolution_t>();
        let mut l_last_res = std::ptr::null_mut::<opj_tcd_resolution_t>();
        let mut tiledp = (*tilec).data;
        w = ((*tilec).x1 - (*tilec).x0) as OPJ_UINT32;
        l = (*tilec).numresolutions as OPJ_INT32 - 1i32;
        l_cur_res = (*tilec).resolutions.offset(l as isize);
        l_last_res = l_cur_res.offset(-1);
        let l_count =
            opj_dwt_max_resolution((*tilec).resolutions, (*tilec).numresolutions) as usize;
        /* overflow check */
        if l_count
            > (usize::MAX).wrapping_div(NB_ELTS_V8 as usize * core::mem::size_of::<OPJ_INT32>())
        {
            /* FIXME event manager error callback */
            return 0i32;
        }
        let l_elems = l_count * NB_ELTS_V8 as usize;
        let _bj_buf = AlignedVec::<OPJ_INT32>::new(l_elems, 32);
        let bj = _bj_buf.as_ref().map_or(std::ptr::null_mut(), |b| b.as_mut_ptr());
        /* l_elems is equal to 0 when numresolutions == 1 but bj is not used */
        /* in that case, so do not error out */
        if l_elems != 0 && bj.is_null() {
            return 0i32;
        } /* width of the resolution level computed   */
        i = l; /* height of the resolution level computed  */
        loop {
            let fresh50 = i; /* width of the resolution level once lower than computed one                                       */
            i -= 1; /* height of the resolution level once lower than computed one                                      */
            if fresh50 == 0 {
                break; /* 0 = non inversion on horizontal filtering 1 = inversion between low-pass and high-pass filtering */
            } /* 0 = non inversion on vertical filtering 1 = inversion between low-pass and high-pass filtering   */
            let mut j: OPJ_UINT32 = 0;
            let mut rw: OPJ_UINT32 = 0;
            let mut rh: OPJ_UINT32 = 0;
            let mut cas_col: OPJ_INT32 = 0;
            let mut cas_row: OPJ_INT32 = 0;
            rw = ((*l_cur_res).x1 - (*l_cur_res).x0) as OPJ_UINT32;
            rh = ((*l_cur_res).y1 - (*l_cur_res).y0) as OPJ_UINT32;
            cas_row = (*l_cur_res).x0 & 1i32;
            cas_col = (*l_cur_res).y0 & 1i32;
            /* Perform vertical pass */
            j = 0 as OPJ_UINT32;
            while j + NB_ELTS_V8 - 1 < rw {
                p_encode_and_deinterleave_v.expect("non-null function pointer")(
                    tiledp.offset(j as isize) as *mut core::ffi::c_void,
                    bj as *mut core::ffi::c_void,
                    rh,
                    (cas_col == 0i32) as core::ffi::c_int,
                    w,
                    NB_ELTS_V8,
                );
                j += NB_ELTS_V8;
            }
            if j < rw {
                p_encode_and_deinterleave_v.expect("non-null function pointer")(
                    tiledp.offset(j as isize) as *mut core::ffi::c_void,
                    bj as *mut core::ffi::c_void,
                    rh,
                    (cas_col == 0i32) as core::ffi::c_int,
                    w,
                    rw.wrapping_sub(j),
                );
            }
            /* Perform horizontal pass */
            j = 0 as OPJ_UINT32; /* this can overflow */
            while j < rh {
                let mut aj = tiledp.offset(j.wrapping_mul(w) as isize);
                p_encode_and_deinterleave_h_one_row.expect("non-null function pointer")(
                    aj as *mut core::ffi::c_void,
                    bj as *mut core::ffi::c_void,
                    rw,
                    if cas_row == 0i32 { 1i32 } else { 0i32 },
                );
                j += 1;
            }
            l_cur_res = l_last_res;
            l_last_res = l_last_res.offset(-1)
        }
        drop(_bj_buf);
        1i32
    }
}

/* Forward 5-3 wavelet transform in 2-D. */
/* </summary>                           */

pub(crate) fn opj_dwt_encode(mut tilec: *mut opj_tcd_tilecomp_t) -> OPJ_BOOL {
    opj_dwt_encode_procedure(
        tilec,
        Some(
            opj_dwt_encode_and_deinterleave_v
                as unsafe extern "C" fn(
                    _: *mut core::ffi::c_void,
                    _: *mut core::ffi::c_void,
                    _: OPJ_UINT32,
                    _: OPJ_BOOL,
                    _: OPJ_UINT32,
                    _: OPJ_UINT32,
                ) -> (),
        ),
        Some(
            opj_dwt_encode_and_deinterleave_h_one_row
                as unsafe extern "C" fn(
                    _: *mut core::ffi::c_void,
                    _: *mut core::ffi::c_void,
                    _: OPJ_UINT32,
                    _: OPJ_BOOL,
                ) -> (),
        ),
    )
}

pub(crate) fn opj_dwt_decode(
    p_tcd: &opj_tcd,
    mut tilec: *mut opj_tcd_tilecomp_t,
    mut numres: OPJ_UINT32,
) -> OPJ_BOOL {
    if p_tcd.whole_tile_decoding != 0 {
        opj_dwt_decode_tile(tilec, numres)
    } else {
        opj_dwt_decode_partial_tile(tilec, numres)
    }
}

/* <summary>                */
/* Get norm of 5-3 wavelet. */
/* </summary>               */

pub(crate) fn opj_dwt_encode_real(mut tilec: *mut opj_tcd_tilecomp_t) -> OPJ_BOOL {
    opj_dwt_encode_procedure(
        tilec,
        Some(
            opj_dwt_encode_and_deinterleave_v_real
                as unsafe extern "C" fn(
                    _: *mut core::ffi::c_void,
                    _: *mut core::ffi::c_void,
                    _: OPJ_UINT32,
                    _: OPJ_BOOL,
                    _: OPJ_UINT32,
                    _: OPJ_UINT32,
                ) -> (),
        ),
        Some(
            opj_dwt_encode_and_deinterleave_h_one_row_real
                as unsafe extern "C" fn(
                    _: *mut core::ffi::c_void,
                    _: *mut core::ffi::c_void,
                    _: OPJ_UINT32,
                    _: OPJ_BOOL,
                ) -> (),
        ),
    )
}

/* <summary>                */
/* Get norm of 9-7 wavelet. */
/* </summary>               */


/* </summary>                            */

/* <summary>                            */
/* Inverse wavelet transform in 2-D.    */
/* </summary>                           */
pub(super) fn opj_dwt_decode_tile(mut tilec: *mut opj_tcd_tilecomp_t, mut numres: OPJ_UINT32) -> OPJ_BOOL {
    unsafe {
        let mut tr = (*tilec).resolutions;
        let mut rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
        let mut rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;
        let mut w = ((*(*tilec)
            .resolutions
            .offset((*tilec).minimum_num_resolutions.wrapping_sub(1u32) as isize))
        .x1 - (*(*tilec)
            .resolutions
            .offset((*tilec).minimum_num_resolutions.wrapping_sub(1u32) as isize))
        .x0) as OPJ_UINT32;
        if numres == 1 || w == 0 {
            return 1i32;
        }
        let h_count = opj_dwt_max_resolution(tr, numres) as usize;
        if h_count > (usize::MAX / PARALLEL_COLS_53 / core::mem::size_of::<OPJ_INT32>()) {
            return 0i32;
        }
        let h_elems = h_count * PARALLEL_COLS_53;
        let mut _h_buf = match AlignedVec::<OPJ_INT32>::new(h_elems, 32) {
            Some(b) => b,
            None => return 0i32,
        };
        let buf = _h_buf.as_mut_slice();

        // Create tile data slice — boundary unsafe (tilec.data is from C allocation)
        let max_res = (*tilec)
            .resolutions
            .offset((*tilec).minimum_num_resolutions.wrapping_sub(1u32) as isize);
        let max_rh = ((*max_res).y1 - (*max_res).y0) as usize;
        let tile_data_len = w as usize * max_rh;
        let tile_data = std::slice::from_raw_parts_mut((*tilec).data, tile_data_len);
        let stride = w as usize;

        loop {
            numres = numres.wrapping_sub(1);
            if numres == 0 {
                break;
            }
            tr = tr.offset(1);
            let h_sn = rw as OPJ_INT32;
            let v_sn = rh as OPJ_INT32;
            rw = ((*tr).x1 - (*tr).x0) as OPJ_UINT32;
            rh = ((*tr).y1 - (*tr).y0) as OPJ_UINT32;
            let h_dn = rw as OPJ_INT32 - h_sn;
            let h_cas = (*tr).x0 % 2i32;
            // Horizontal pass
            for j in 0..rh as usize {
                let row_start = j * stride;
                let row_end = row_start + rw as usize;
                idwt53_h_safe(buf, h_sn, h_dn, h_cas, &mut tile_data[row_start..row_end]);
            }
            let v_dn = rh as OPJ_INT32 - v_sn;
            let v_cas = (*tr).y0 % 2i32;
            // Vertical pass
            let mut j = 0u32;
            while j.wrapping_add(PARALLEL_COLS_53 as u32) <= rw {
                idwt53_v_safe(buf, v_sn, v_dn, v_cas, tile_data, j as usize, stride, PARALLEL_COLS_53);
                j += PARALLEL_COLS_53 as u32;
            }
            if j < rw {
                idwt53_v_safe(buf, v_sn, v_dn, v_cas, tile_data, j as usize, stride, (rw - j) as usize);
            }
        }
        1i32
    }
}

pub(crate) fn opj_dwt_decode_real(
    p_tcd: &opj_tcd,
    mut tilec: *mut opj_tcd_tilecomp_t,
    mut numres: OPJ_UINT32,
) -> OPJ_BOOL {
    if p_tcd.whole_tile_decoding != 0 {
        opj_dwt_decode_tile_97(tilec, numres)
    } else {
        opj_dwt_decode_partial_97(tilec, numres)
    }
}

