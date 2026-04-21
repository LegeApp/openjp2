use super::int53::*;
use super::layout::*;
use super::partial::*;
use super::real97::*;
use super::types::*;
use crate::malloc::*;
use crate::openjpeg::*;

fn dwt_encode_i32(mut tile: DwtTileCompI32View<'_>) -> bool {
    let w = (tile.tile.x1 - tile.tile.x0) as usize;
    let l_count = dwt_max_resolution_slice(tile.tile.resolutions) as usize;
    if l_count > usize::MAX.wrapping_div(NB_ELTS_V8 as usize * core::mem::size_of::<i32>()) {
        return false;
    }
    let l_elems = l_count * NB_ELTS_V8 as usize;
    let mut scratch = match AlignedVec::<i32>::new(l_elems, 32) {
        Some(buf) => buf,
        None => return false,
    };
    let tmp = scratch.as_mut_slice();

    for resolution in tile.tile.resolutions[1..].iter().rev() {
        let rw = (resolution.x1 - resolution.x0) as usize;
        let rh = (resolution.y1 - resolution.y0) as usize;
        let cas_row = resolution.x0 & 1;
        let cas_col = resolution.y0 & 1;

        let mut j = 0usize;
        while j < rw {
            let cols = (rw - j).min(NB_ELTS_V8 as usize);
            let array_len = (rh.saturating_sub(1))
                .checked_mul(w)
                .and_then(|base| base.checked_add(cols))
                .expect("integer vertical encode slice length overflow");
            let array = &mut tile.data[j..j + array_len];
            encode_and_deinterleave_v_i32_safe(array, tmp, rh, cas_col == 0, w, cols);
            j += NB_ELTS_V8 as usize;
        }

        j = 0usize;
        while j < rh {
            let row_start = j * w;
            let row = &mut tile.data[row_start..row_start + rw];
            encode_and_deinterleave_h_one_row_i32_safe(row, &mut tmp[..rw], cas_row == 0);
            j += 1;
        }
    }

    true
}

fn dwt_encode_f32(mut tile: DwtTileCompF32View<'_>) -> bool {
    let w = (tile.tile.x1 - tile.tile.x0) as usize;
    let l_count = dwt_max_resolution_slice(tile.tile.resolutions) as usize;
    if l_count > usize::MAX.wrapping_div(NB_ELTS_V8 as usize * core::mem::size_of::<f32>()) {
        return false;
    }
    let l_elems = l_count * NB_ELTS_V8 as usize;
    let mut scratch = match AlignedVec::<f32>::new(l_elems, 32) {
        Some(buf) => buf,
        None => return false,
    };
    let tmp = scratch.as_mut_slice();

    for resolution in tile.tile.resolutions[1..].iter().rev() {
        let rw = (resolution.x1 - resolution.x0) as usize;
        let rh = (resolution.y1 - resolution.y0) as usize;
        let cas_row = resolution.x0 & 1;
        let cas_col = resolution.y0 & 1;

        let mut j = 0usize;
        while j < rw {
            let cols = (rw - j).min(NB_ELTS_V8 as usize);
            let array_len = (rh.saturating_sub(1))
                .checked_mul(w)
                .and_then(|base| base.checked_add(cols))
                .expect("real vertical encode slice length overflow");
            let array = &mut tile.data[j..j + array_len];
            encode_and_deinterleave_v_real_safe(array, tmp, rh, cas_col == 0, w, cols);
            j += NB_ELTS_V8 as usize;
        }

        j = 0usize;
        while j < rh {
            let row_start = j * w;
            let row = &mut tile.data[row_start..row_start + rw];
            encode_and_deinterleave_h_one_row_real_safe(row, &mut tmp[..rw], rw, cas_row == 0);
            j += 1;
        }
    }

    true
}

pub(crate) fn dwt_encode(tile: DwtTileCompI32View<'_>) -> bool {
    dwt_encode_i32(tile)
}

pub(crate) fn dwt_decode(p_tcd: &opj_tcd, tile: DwtDecodeI32View<'_>, numres: u32) -> bool {
    if p_tcd.whole_tile_decoding != 0 {
        dwt_decode_tile(tile, numres)
    } else {
        dwt_decode_partial_tile(tile, numres)
    }
}

pub(crate) fn dwt_encode_real(tile: DwtTileCompF32View<'_>) -> bool {
    dwt_encode_f32(tile)
}

pub(super) fn dwt_decode_tile(mut tile: DwtDecodeI32View<'_>, numres: u32) -> bool {
    let resolutions = tile.tile.resolutions;
    let (mut rw, mut rh) = resolution_span(&resolutions[0]);
    let (stride, _max_rh) = resolution_span(tile.tile.max_resolution());
    if numres == 1 || stride == 0 {
        return true;
    }
    let h_count = dwt_max_resolution_slice(resolutions) as usize;
    if h_count > (usize::MAX / PARALLEL_COLS_53 / core::mem::size_of::<i32>()) {
        return false;
    }
    let h_elems = h_count * PARALLEL_COLS_53;
    let mut _h_buf = match AlignedVec::<i32>::new(h_elems, 32) {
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
        opj_dwt_decode_tile_97(tile, numres)
    } else {
        opj_dwt_decode_partial_97(tile, numres)
    }
}
