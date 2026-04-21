use super::int53::*;
use super::layout::*;
use super::partial::*;
use super::real97::*;
use super::types::*;
use crate::malloc::*;
use crate::openjpeg::*;

/// Core encode procedure using enum dispatch instead of function pointers
pub(super) fn dwt_encode_procedure(
    tile: DwtTileCompView<'_>,
    mut tilec: *mut opj_tcd_tilecomp_t,
    transform: DwtTransform,
) -> bool {
    unsafe {
        let w = (tile.x1 - tile.x0) as usize;
        let h = (tile.y1 - tile.y0) as usize;
        let l = tile.num_resolutions as isize - 1;
        let resolutions = tile.resolutions;
        let l_count = dwt_max_resolution_slice(resolutions) as usize;
        /* overflow check */
        if l_count
            > (usize::MAX).wrapping_div(NB_ELTS_V8 as usize * core::mem::size_of::<OPJ_INT32>())
        {
            /* FIXME event manager error callback */
            return false;
        }
        let l_elems = l_count * NB_ELTS_V8 as usize;
        match transform {
            DwtTransform::Integer53 => {
                let mut tile = tile_i32_view(tilec, tile.num_resolutions, w * h);
                let tiledp = tile.data.as_mut_ptr();
                let _bj_buf = AlignedVec::<OPJ_INT32>::new(l_elems, 32);
                let bj = _bj_buf
                    .as_ref()
                    .map_or(std::ptr::null_mut(), |b| b.as_mut_ptr());
                if l_elems != 0 && bj.is_null() {
                    return false;
                }

                let mut i = l;
                let mut l_cur_res = (*tilec).resolutions.offset(l);
                let mut l_last_res = l_cur_res.offset(-1);
                loop {
                    let fresh50 = i;
                    i -= 1;
                    if fresh50 == 0 {
                        break;
                    }
                    let rw = ((*l_cur_res).x1 - (*l_cur_res).x0) as usize;
                    let rh = ((*l_cur_res).y1 - (*l_cur_res).y0) as usize;
                    let cas_row = (*l_cur_res).x0 & 1i32;
                    let cas_col = (*l_cur_res).y0 & 1i32;

                    let tmp = std::slice::from_raw_parts_mut(bj, l_elems);

                    let mut j = 0usize;
                    while j < rw {
                        let cols = (rw - j).min(NB_ELTS_V8 as usize);
                        let array_len = (rh.saturating_sub(1))
                            .checked_mul(w)
                            .and_then(|base| base.checked_add(cols))
                            .expect("integer vertical encode slice length overflow");
                        let array = std::slice::from_raw_parts_mut(tiledp.add(j), array_len);
                        encode_and_deinterleave_v_i32_safe(array, tmp, rh, cas_col == 0, w, cols);
                        j += NB_ELTS_V8 as usize;
                    }

                    j = 0usize;
                    while j < rh {
                        let aj = tiledp.add(j * w);
                        let row = std::slice::from_raw_parts_mut(aj, rw);
                        encode_and_deinterleave_h_one_row_i32_safe(
                            row,
                            &mut tmp[..rw],
                            cas_row == 0,
                        );
                        j += 1;
                    }
                    l_cur_res = l_last_res;
                    l_last_res = l_last_res.offset(-1);
                }
            }
            DwtTransform::Real97 => {
                let mut tile = tile_f32_view(tilec, tile.num_resolutions, w * h);
                let tiledp = tile.data.as_mut_ptr() as *mut OPJ_INT32;
                let _bj_buf = AlignedVec::<OPJ_FLOAT32>::new(l_elems, 32);
                let bj = _bj_buf
                    .as_ref()
                    .map_or(std::ptr::null_mut(), |b| b.as_mut_ptr());
                if l_elems != 0 && bj.is_null() {
                    return false;
                }

                let mut i = l;
                let mut l_cur_res = (*tilec).resolutions.offset(l);
                let mut l_last_res = l_cur_res.offset(-1);
                loop {
                    let fresh50 = i;
                    i -= 1;
                    if fresh50 == 0 {
                        break;
                    }
                    let rw = ((*l_cur_res).x1 - (*l_cur_res).x0) as usize;
                    let rh = ((*l_cur_res).y1 - (*l_cur_res).y0) as usize;
                    let cas_row = (*l_cur_res).x0 & 1i32;
                    let cas_col = (*l_cur_res).y0 & 1i32;

                    let tmp = std::slice::from_raw_parts_mut(bj, l_elems);

                    let mut j = 0usize;
                    while j < rw {
                        let cols = (rw - j).min(NB_ELTS_V8 as usize);
                        let array_len = (rh.saturating_sub(1))
                            .checked_mul(w)
                            .and_then(|base| base.checked_add(cols))
                            .expect("real vertical encode slice length overflow");
                        let array = std::slice::from_raw_parts_mut(
                            (tiledp as *mut OPJ_FLOAT32).add(j),
                            array_len,
                        );
                        encode_and_deinterleave_v_real_safe(array, tmp, rh, cas_col == 0, w, cols);
                        j += NB_ELTS_V8 as usize;
                    }

                    j = 0usize;
                    while j < rh {
                        let aj = tiledp.add(j * w);
                        let row = std::slice::from_raw_parts_mut(aj as *mut OPJ_FLOAT32, rw);
                        encode_and_deinterleave_h_one_row_real_safe(
                            row,
                            &mut tmp[..rw],
                            rw,
                            cas_row == 0,
                        );
                        j += 1;
                    }
                    l_cur_res = l_last_res;
                    l_last_res = l_last_res.offset(-1);
                }
            }
        }
        true
    }
}

/* Forward 5-3 wavelet transform in 2-D. */
/* </summary>                           */

pub(crate) fn dwt_encode(tile: DwtTileCompI32View<'_>, tilec: *mut opj_tcd_tilecomp_t) -> bool {
    dwt_encode_procedure(tile.tile, tilec, DwtTransform::Integer53)
}

pub(crate) fn dwt_decode(p_tcd: &opj_tcd, tile: DwtDecodeI32View<'_>, numres: u32) -> bool {
    if p_tcd.whole_tile_decoding != 0 {
        dwt_decode_tile(tile, numres)
    } else {
        dwt_decode_partial_tile(tile, numres)
    }
}

/* <summary>                */
/* Get norm of 5-3 wavelet. */
/* </summary>               */

pub(crate) fn dwt_encode_real(
    tile: DwtTileCompF32View<'_>,
    tilec: *mut opj_tcd_tilecomp_t,
) -> bool {
    dwt_encode_procedure(tile.tile, tilec, DwtTransform::Real97)
}

/* <summary>                */
/* Get norm of 9-7 wavelet. */
/* </summary>               */

/* </summary>                            */

/* <summary>                            */
/* Inverse wavelet transform in 2-D.    */
/* </summary>                           */
pub(super) fn dwt_decode_tile(mut tile: DwtDecodeI32View<'_>, numres: u32) -> bool {
    let resolutions = tile.tile.resolutions;
    let (mut rw, mut rh) = resolution_span(&resolutions[0]);
    let (stride, _max_rh) = resolution_span(tile.tile.max_resolution());
    if numres == 1 || stride == 0 {
        return true;
    }
    let h_count = dwt_max_resolution_slice(resolutions) as usize;
    if h_count > (usize::MAX / PARALLEL_COLS_53 / core::mem::size_of::<OPJ_INT32>()) {
        return false;
    }
    let h_elems = h_count * PARALLEL_COLS_53;
    let mut _h_buf = match AlignedVec::<OPJ_INT32>::new(h_elems, 32) {
        Some(b) => b,
        None => return false,
    };
    let buf = _h_buf.as_mut_slice();
    let tile_data = tile.data;

    for resolution in resolutions.iter().skip(1) {
        let h_sn = rw as i32;
        let v_sn = rh as i32;
        (rw, rh) = resolution_span(resolution);
        let h_dn = rw as i32 - h_sn;
        let h_cas = resolution.x0 % 2i32;
        for j in 0..rh {
            let row_start = j * stride;
            let row_end = row_start + rw;
            idwt53_h_safe(buf, h_sn, h_dn, h_cas, &mut tile_data[row_start..row_end]);
        }
        let v_dn = rh as i32 - v_sn;
        let v_cas = resolution.y0 % 2i32;
        let mut j = 0usize;
        while j + PARALLEL_COLS_53 <= rw {
            idwt53_v_safe(
                buf,
                v_sn,
                v_dn,
                v_cas,
                tile_data,
                j,
                stride,
                PARALLEL_COLS_53,
            );
            j += PARALLEL_COLS_53;
        }
        if j < rw {
            idwt53_v_safe(buf, v_sn, v_dn, v_cas, tile_data, j, stride, rw - j);
        }
    }
    true
}

pub(crate) fn dwt_decode_real(p_tcd: &opj_tcd, tile: DwtDecodeF32View<'_>, numres: u32) -> bool {
    if p_tcd.whole_tile_decoding != 0 {
        opj_dwt_decode_tile_97(tile.tilec, numres) != 0
    } else {
        opj_dwt_decode_partial_97(tile.tilec, numres) != 0
    }
}
