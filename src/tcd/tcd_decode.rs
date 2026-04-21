//! Decoder tile pipeline (T2 → T1 → DWT → MCT → DC shift) and output packing.

use crate::dwt::*;
use crate::event::*;
use crate::foundation::consts::*;
use crate::foundation::math::*;
use crate::mct::*;
use crate::openjpeg::*;
use crate::t2::*;
use crate::tier1::*;

#[cfg(feature = "profiler")]
use crate::foundation::profiler::*;

use super::cblk::opj_tcd_get_decoded_tile_size;
use super::query::opj_tcd_is_whole_tilecomp_decoding;
use super::tile_init::opj_alloc_tile_component_data;

fn opj_tcd_t2_decode(
    mut p_tcd: &mut opj_tcd,
    mut p_src_data: *mut OPJ_BYTE,
    mut p_data_read: *mut OPJ_UINT32,
    mut p_max_src_size: OPJ_UINT32,
    mut p_cstr_index: *mut opj_codestream_index_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_t2 = std::ptr::null_mut::<opj_t2_t>();
    l_t2 = opj_t2_create(p_tcd.image, p_tcd.cp);
    if l_t2.is_null() {
        return 0i32;
    }
    let t2_result;
    {
        #[cfg(feature = "profiler")]
        let _span = Span::new(Section::T2Decode);
        t2_result = opj_t2_decode_packets(
            p_tcd,
            l_t2,
            p_tcd.tcd_tileno,
            p_src_data,
            p_data_read,
            p_max_src_size,
            p_cstr_index,
            p_manager,
        );
    }
    if t2_result == 0 {
        opj_t2_destroy(l_t2);
        return 0i32;
    }
    opj_t2_destroy(l_t2);
    /*---------------CLEAN-------------------*/
    1i32
}
fn opj_tcd_t1_decode(mut p_tcd: &mut opj_tcd, mut p_manager: &mut opj_event_mgr) -> OPJ_BOOL {
    unsafe {
        let mut ret = 1i32;
        let mut check_pterm = 0i32;
        let numcomps = p_tcd.tcd_image.tiles.numcomps as usize;
        let tile_comps = std::slice::from_raw_parts_mut(p_tcd.tcd_image.tiles.comps, numcomps);
        let tccps = std::slice::from_raw_parts_mut((*p_tcd.tcp).tccps.as_mut_ptr(), numcomps);
        /* Only enable PTERM check if we decode all layers */
        if (*p_tcd.tcp).num_layers_to_decode == (*p_tcd.tcp).numlayers
            && tccps.first().is_some_and(|tccp| tccp.cblksty & 0x10u32 != 0u32)
        {
            check_pterm = 1i32
        }
        for (compno, (tile_comp, tccp)) in tile_comps.iter_mut().zip(tccps.iter_mut()).enumerate() {
            if !(!p_tcd.used_component.is_null() && *p_tcd.used_component.add(compno) == 0)
            {
                opj_t1_decode_cblks(
                    p_tcd,
                    &mut ret,
                    tile_comp as *mut opj_tcd_tilecomp_t,
                    tccp as *mut opj_tccp_t,
                    p_manager,
                    check_pterm,
                );
                if ret == 0 {
                    break;
                }
            }
        }
        ret
    }
}
fn opj_tcd_dwt_decode(mut p_tcd: &mut opj_tcd) -> OPJ_BOOL {
    unsafe {
        let numcomps = p_tcd.tcd_image.tiles.numcomps as usize;
        let tile_comps = std::slice::from_raw_parts_mut(p_tcd.tcd_image.tiles.comps, numcomps);
        let tccps = std::slice::from_raw_parts_mut((*p_tcd.tcp).tccps.as_mut_ptr(), numcomps);
        let img_comps = std::slice::from_raw_parts_mut((*p_tcd.image).comps, numcomps);

        for (compno, ((tile_comp, tccp), img_comp)) in tile_comps
            .iter_mut()
            .zip(tccps.iter_mut())
            .zip(img_comps.iter_mut())
            .enumerate()
        {
            if !(!p_tcd.used_component.is_null() && *p_tcd.used_component.add(compno) == 0) {
                if tccp.qmfbid == 1u32 {
                    let dwt_result;
                    {
                        #[cfg(feature = "profiler")]
                        let _span = Span::new(Section::Dwt);
                        let tile_view = make_dwt_decode_i32_view(
                            tile_comp,
                            img_comp.resno_decoded.wrapping_add(1u32),
                        );
                        dwt_result = dwt_decode(
                            p_tcd,
                            tile_view,
                            img_comp.resno_decoded.wrapping_add(1u32),
                        );
                    }
                    if !dwt_result {
                        return 0i32;
                    }
                } else {
                    let dwt_result;
                    {
                        #[cfg(feature = "profiler")]
                        let _span = Span::new(Section::Dwt);
                        let tile_view = make_dwt_decode_f32_view(
                            tile_comp,
                            img_comp.resno_decoded.wrapping_add(1u32),
                        );
                        dwt_result = dwt_decode_real(
                            p_tcd,
                            tile_view,
                            img_comp.resno_decoded.wrapping_add(1u32),
                        );
                    }
                    if !dwt_result {
                        return 0i32;
                    }
                }
            }
        }
        1i32
    }
}
fn opj_tcd_mct_decode(mut p_tcd: &mut opj_tcd, mut p_manager: &mut opj_event_mgr) -> OPJ_BOOL {
    unsafe {
        let l_tcp = p_tcd.tcp;
        let numcomps = p_tcd.tcd_image.tiles.numcomps as usize;
        let tile_comps = std::slice::from_raw_parts_mut(p_tcd.tcd_image.tiles.comps, numcomps);
        let image_comps = std::slice::from_raw_parts_mut((*p_tcd.image).comps, numcomps);
        if tile_comps.is_empty() || image_comps.is_empty() {
            return 1i32;
        }
        let first_tile_comp = &tile_comps[0];
        let mut l_samples: OPJ_SIZE_T = 0;
        if (*l_tcp).mct == 0u32 || !p_tcd.used_component.is_null() {
            return 1i32;
        }
        if p_tcd.whole_tile_decoding != 0 {
            let min_res_idx =
                first_tile_comp.minimum_num_resolutions.wrapping_sub(1) as usize;
            /* A bit inefficient: we process more data than needed if */
            /* resno_decoded < l_tile_comp->minimum_num_resolutions-1, */
            /* but we would need to take into account a stride then */
            let res_comp0 = tile_comps[0].resolutions_slice()[min_res_idx];
            l_samples = (res_comp0.x1 - res_comp0.x0) as OPJ_SIZE_T
                * (res_comp0.y1 - res_comp0.y0) as OPJ_SIZE_T;
            if p_tcd.tcd_image.tiles.numcomps >= 3u32
                && (first_tile_comp.minimum_num_resolutions
                    != tile_comps[1].minimum_num_resolutions
                    || first_tile_comp.minimum_num_resolutions
                        != tile_comps[2].minimum_num_resolutions)
            {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Tiles don\'t all have the same dimension. Skip the MCT step.\n",
                );
                return 0i32;
            }
            if p_tcd.tcd_image.tiles.numcomps >= 3u32 {
                /* testcase 1336.pdf.asan.47.376 */
                let res_comp1 = tile_comps[1].resolutions_slice()[min_res_idx];
                let res_comp2 = tile_comps[2].resolutions_slice()[min_res_idx];
                if image_comps[0].resno_decoded != image_comps[1].resno_decoded
                    || image_comps[0].resno_decoded != image_comps[2].resno_decoded
                    || (res_comp1.x1 - res_comp1.x0) as OPJ_SIZE_T
                        * (res_comp1.y1 - res_comp1.y0) as OPJ_SIZE_T
                        != l_samples
                    || (res_comp2.x1 - res_comp2.x0) as OPJ_SIZE_T
                        * (res_comp2.y1 - res_comp2.y0) as OPJ_SIZE_T
                        != l_samples
                {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Tiles don\'t all have the same dimension. Skip the MCT step.\n",
                    );
                    return 0i32;
                }
            }
        } else {
            let res_comp0 =
                tile_comps[0].resolutions_slice()[image_comps[0].resno_decoded as usize];
            l_samples = res_comp0.win_x1.wrapping_sub(res_comp0.win_x0) as OPJ_SIZE_T
                * res_comp0.win_y1.wrapping_sub(res_comp0.win_y0) as OPJ_SIZE_T;
            if p_tcd.tcd_image.tiles.numcomps >= 3u32 {
                /* testcase 1336.pdf.asan.47.376 */
                let res_comp1 =
                    tile_comps[1].resolutions_slice()[image_comps[1].resno_decoded as usize];
                let res_comp2 =
                    tile_comps[2].resolutions_slice()[image_comps[2].resno_decoded as usize];
                if image_comps[0].resno_decoded != image_comps[1].resno_decoded
                    || image_comps[0].resno_decoded != image_comps[2].resno_decoded
                    || res_comp1.win_x1.wrapping_sub(res_comp1.win_x0) as OPJ_SIZE_T
                        * res_comp1.win_y1.wrapping_sub(res_comp1.win_y0) as OPJ_SIZE_T
                        != l_samples
                    || res_comp2.win_x1.wrapping_sub(res_comp2.win_x0) as OPJ_SIZE_T
                        * res_comp2.win_y1.wrapping_sub(res_comp2.win_y0) as OPJ_SIZE_T
                        != l_samples
                {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Tiles don\'t all have the same dimension. Skip the MCT step.\n",
                    );
                    return 0i32;
                }
            }
        }
        if p_tcd.tcd_image.tiles.numcomps >= 3u32 {
            if (*l_tcp).mct == 2u32 {
                let mut l_data_vec: Vec<*mut OPJ_BYTE> = Vec::new();
                if (*l_tcp).m_mct_decoding_matrix.is_empty() {
                    return 1i32;
                }
                l_data_vec = vec![std::ptr::null_mut(); p_tcd.tcd_image.tiles.numcomps as usize];
                for (dst, tile_comp) in l_data_vec.iter_mut().zip(tile_comps.iter()) {
                    if p_tcd.whole_tile_decoding != 0 {
                        *dst = tile_comp.data as *mut OPJ_BYTE;
                    } else {
                        *dst = tile_comp.data_win as *mut OPJ_BYTE;
                    }
                }
                let mct_result;
                {
                    #[cfg(feature = "profiler")]
                    let _span = Span::new(Section::Mct);
                    mct_result = opj_mct_decode_custom(
                        (*l_tcp).m_mct_decoding_matrix.as_mut_ptr() as *mut OPJ_BYTE,
                        l_samples,
                        l_data_vec.as_mut_ptr(),
                        p_tcd.tcd_image.tiles.numcomps,
                        (*(*p_tcd.image).comps).sgnd,
                    );
                }
                if mct_result == 0 {
                    return 0i32;
                }
            } else if (&(*l_tcp).tccps)[0].qmfbid == 1u32 {
                #[cfg(feature = "profiler")]
                let _span = Span::new(Section::Mct);
                if p_tcd.whole_tile_decoding != 0 {
                    opj_mct_decode(
                        tile_comps[0].data,
                        tile_comps[1].data,
                        tile_comps[2].data,
                        l_samples,
                    );
                } else {
                    opj_mct_decode(
                        tile_comps[0].data_win,
                        tile_comps[1].data_win,
                        tile_comps[2].data_win,
                        l_samples,
                    );
                }
            } else {
                #[cfg(feature = "profiler")]
                let _span = Span::new(Section::Mct);
                if p_tcd.whole_tile_decoding != 0 {
                    opj_mct_decode_real(
                        tile_comps[0].data as *mut OPJ_FLOAT32,
                        tile_comps[1].data as *mut OPJ_FLOAT32,
                        tile_comps[2].data as *mut OPJ_FLOAT32,
                        l_samples,
                    );
                } else {
                    opj_mct_decode_real(
                        tile_comps[0].data_win as *mut OPJ_FLOAT32,
                        tile_comps[1].data_win as *mut OPJ_FLOAT32,
                        tile_comps[2].data_win as *mut OPJ_FLOAT32,
                        l_samples,
                    );
                }
            }
        } else {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Number of components (%d) is inconsistent with a MCT. Skip the MCT step.\n",
                p_tcd.tcd_image.tiles.numcomps,
            );
        }
        1i32
    }
}
fn opj_tcd_dc_level_shift_decode(mut p_tcd: &mut opj_tcd) -> OPJ_BOOL {
    unsafe {
        let numcomps = p_tcd.tcd_image.tiles.numcomps as usize;
        let tile_comps = std::slice::from_raw_parts_mut(p_tcd.tcd_image.tiles.comps, numcomps);
        let tccps = std::slice::from_raw_parts_mut((*p_tcd.tcp).tccps.as_mut_ptr(), numcomps);
        let img_comps = std::slice::from_raw_parts_mut((*p_tcd.image).comps, numcomps);

        for (compno, ((tile_comp, tccp), img_comp)) in tile_comps
            .iter_mut()
            .zip(tccps.iter_mut())
            .zip(img_comps.iter_mut())
            .enumerate()
        {
            if !p_tcd.used_component.is_null() && *p_tcd.used_component.add(compno) == 0 {
                continue;
            }
            let resolutions = tile_comp.resolutions_slice();
            let l_res = &resolutions[img_comp.resno_decoded as usize];
            let (l_width, l_height, l_stride, mut l_current_ptr) = if p_tcd.whole_tile_decoding == 0 {
                (
                    l_res.win_x1.wrapping_sub(l_res.win_x0),
                    l_res.win_y1.wrapping_sub(l_res.win_y0),
                    0u32,
                    tile_comp.data_win,
                )
            } else {
                let w = (l_res.x1 - l_res.x0) as u32;
                let h = (l_res.y1 - l_res.y0) as u32;
                let min_res =
                    &resolutions[tile_comp.minimum_num_resolutions.wrapping_sub(1) as usize];
                let stride = (min_res.x1 - min_res.x0) as u32 - w;
                assert!(
                    h == 0
                        || (w + stride) as usize <= tile_comp.data_size.wrapping_div(h as usize)
                );
                (w, h, stride, tile_comp.data)
            };

            if l_width == 0 || l_height == 0 {
                continue;
            }
            let (l_min, l_max) = if img_comp.sgnd != 0 {
                (
                    -((1i32) << img_comp.prec.wrapping_sub(1)),
                    ((1i32) << img_comp.prec.wrapping_sub(1)) - 1,
                )
            } else {
                (0i32, ((1u32) << img_comp.prec).wrapping_sub(1) as OPJ_INT32)
            };

            if tccp.qmfbid == 1u32 {
                for _ in 0..l_height {
                    for _ in 0..l_width {
                        *l_current_ptr = opj_int_clamp(
                            *l_current_ptr + tccp.m_dc_level_shift,
                            l_min,
                            l_max,
                        );
                        l_current_ptr = l_current_ptr.offset(1);
                    }
                    l_current_ptr = l_current_ptr.offset(l_stride as isize);
                }
            } else {
                for _ in 0..l_height {
                    for _ in 0..l_width {
                        let l_value = *(l_current_ptr as *mut OPJ_FLOAT32);
                        if l_value > 2147483647 as core::ffi::c_float {
                            *l_current_ptr = l_max;
                        } else if l_value < (-(2147483647i32) - 1i32) as core::ffi::c_float {
                            *l_current_ptr = l_min;
                        } else {
                            let l_value_int = opj_lrintf(l_value);
                            *l_current_ptr = opj_int64_clamp(
                                l_value_int + tccp.m_dc_level_shift as i64,
                                l_min as OPJ_INT64,
                                l_max as OPJ_INT64,
                            ) as OPJ_INT32;
                        }
                        l_current_ptr = l_current_ptr.offset(1);
                    }
                    l_current_ptr = l_current_ptr.offset(l_stride as isize);
                }
            }
        }
        1i32
    }
}
pub(crate) fn opj_tcd_decode_tile(
    mut p_tcd: &mut opj_tcd,
    mut win_x0: OPJ_UINT32,
    mut win_y0: OPJ_UINT32,
    mut win_x1: OPJ_UINT32,
    mut win_y1: OPJ_UINT32,
    mut numcomps_to_decode: OPJ_UINT32,
    mut comps_indices: *const OPJ_UINT32,
    mut p_src: *mut OPJ_BYTE,
    mut p_max_length: OPJ_UINT32,
    mut p_tile_no: OPJ_UINT32,
    mut p_cstr_index: *mut opj_codestream_index_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    #[cfg(feature = "profiler")]
    let _span = Span::new(Section::TcdDecode);
    unsafe {
        let mut l_data_read: OPJ_UINT32 = 0;
        let mut compno: OPJ_UINT32 = 0;
        p_tcd.tcd_tileno = p_tile_no;
        p_tcd.tcp = &mut (&mut (*p_tcd.cp).tcps)[p_tile_no as usize] as *mut opj_tcp_t;
        p_tcd.win_x0 = win_x0;
        p_tcd.win_y0 = win_y0;
        p_tcd.win_x1 = win_x1;
        p_tcd.win_y1 = win_y1;
        p_tcd.whole_tile_decoding = 1i32;
        p_tcd.used_component_owned = None;
        p_tcd.used_component = std::ptr::null_mut::<OPJ_BOOL>();
        if numcomps_to_decode != 0 {
            let n = (*p_tcd.image).numcomps as usize;
            let mut used_vec = vec![0 as OPJ_BOOL; n];
            compno = 0 as OPJ_UINT32;
            while compno < numcomps_to_decode {
                used_vec[*comps_indices.offset(compno as isize) as usize] = 1i32;
                compno += 1;
            }
            p_tcd.used_component = used_vec.as_mut_ptr();
            p_tcd.used_component_owned = Some(used_vec);
        }
        compno = 0 as OPJ_UINT32;
        while compno < (*p_tcd.image).numcomps {
            if !(!p_tcd.used_component.is_null()
                && *p_tcd.used_component.offset(compno as isize) == 0)
                && opj_tcd_is_whole_tilecomp_decoding(p_tcd, compno) == 0
            {
                p_tcd.whole_tile_decoding = 0i32;
                break;
            }
            compno += 1;
        }
        if p_tcd.whole_tile_decoding != 0 {
            let numcomps = (*p_tcd.image).numcomps as usize;
            let tile_comps_wt =
                std::slice::from_raw_parts_mut(p_tcd.tcd_image.tiles.comps, numcomps);
            for (compno, tilec) in tile_comps_wt.iter_mut().enumerate() {
                if !p_tcd.used_component.is_null()
                    && *p_tcd.used_component.add(compno) == 0
                {
                    continue;
                }
                let l_res =
                    tilec.resolutions_slice()[tilec.minimum_num_resolutions.wrapping_sub(1) as usize];
                /* compute l_data_size with overflow check */
                /* issue 733, l_data_size == 0U, probably something wrong should be checked before getting here */
                let res_w = (l_res.x1 - l_res.x0) as usize;
                let res_h = (l_res.y1 - l_res.y0) as usize;
                if res_h > 0 && res_w > usize::MAX / res_h {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Size of tile data exceeds system limits\n",
                    );
                    return 0i32;
                }
                let l_data_size = res_w.wrapping_mul(res_h);
                if usize::MAX / core::mem::size_of::<OPJ_UINT32>() < l_data_size {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Size of tile data exceeds system limits\n",
                    );
                    return 0i32;
                }
                tilec.data_size_needed =
                    l_data_size.wrapping_mul(core::mem::size_of::<OPJ_UINT32>());
                if opj_alloc_tile_component_data(tilec as *mut opj_tcd_tilecomp_t) == 0 {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Size of tile data exceeds system limits\n",
                    );
                    return 0i32;
                }
            }
        } else {
            /* Compute restricted tile-component and tile-resolution coordinates */
            /* of the window of interest, but defer the memory allocation until */
            /* we know the resno_decoded */
            let numcomps = (*p_tcd.image).numcomps as usize;
            let tile_comps_pd =
                std::slice::from_raw_parts_mut(p_tcd.tcd_image.tiles.comps, numcomps);
            let img_comps_pd =
                std::slice::from_raw_parts_mut((*p_tcd.image).comps, numcomps);
            for (compno, (tilec, image_comp)) in
                tile_comps_pd.iter_mut().zip(img_comps_pd.iter_mut()).enumerate()
            {
                if !p_tcd.used_component.is_null()
                    && *p_tcd.used_component.add(compno) == 0
                {
                    continue;
                }
                /* Compute the intersection of the area of interest, expressed in tile coordinates */
                /* with the tile coordinates */
                tilec.win_x0 = opj_uint_max(
                    tilec.x0 as OPJ_UINT32,
                    opj_uint_ceildiv(p_tcd.win_x0, image_comp.dx),
                );
                tilec.win_y0 = opj_uint_max(
                    tilec.y0 as OPJ_UINT32,
                    opj_uint_ceildiv(p_tcd.win_y0, image_comp.dy),
                );
                tilec.win_x1 = opj_uint_min(
                    tilec.x1 as OPJ_UINT32,
                    opj_uint_ceildiv(p_tcd.win_x1, image_comp.dx),
                );
                tilec.win_y1 = opj_uint_min(
                    tilec.y1 as OPJ_UINT32,
                    opj_uint_ceildiv(p_tcd.win_y1, image_comp.dy),
                );
                if tilec.win_x1 < tilec.win_x0 || tilec.win_y1 < tilec.win_y0 {
                    /* We should not normally go there. The circumstance is when */
                    /* the tile coordinates do not intersect the area of interest */
                    /* Upper level logic should not even try to decode that tile */
                    event_msg!(p_manager, EVT_ERROR, "Invalid tilec->win_xxx values\n",);
                    return 0i32;
                }
                let numresolutions = tilec.numresolutions;
                let win_x0 = tilec.win_x0;
                let win_y0 = tilec.win_y0;
                let win_x1 = tilec.win_x1;
                let win_y1 = tilec.win_y1;
                for (resno, res) in tilec.resolutions_slice_mut().iter_mut().enumerate() {
                    let shift = numresolutions.wrapping_sub(1).wrapping_sub(resno as u32);
                    res.win_x0 = opj_uint_ceildivpow2(win_x0, shift);
                    res.win_y0 = opj_uint_ceildivpow2(win_y0, shift);
                    res.win_x1 = opj_uint_ceildivpow2(win_x1, shift);
                    res.win_y1 = opj_uint_ceildivpow2(win_y1, shift);
                }
            }
        }
        /* FIXME */
        /*--------------TIER2------------------*/
        /* FIXME _ProfStart(PGROUP_T2); */
        l_data_read = 0 as OPJ_UINT32;
        if opj_tcd_t2_decode(
            p_tcd,
            p_src,
            &mut l_data_read,
            p_max_length,
            p_cstr_index,
            p_manager,
        ) == 0
        {
            return 0i32;
        }
        /* FIXME _ProfStop(PGROUP_T2); */
        /*------------------TIER1-----------------*/
        /* FIXME _ProfStart(PGROUP_T1); */
        if opj_tcd_t1_decode(p_tcd, p_manager) == 0 {
            return 0i32;
        }
        /* FIXME _ProfStop(PGROUP_T1); */
        /* For subtile decoding, now we know the resno_decoded, we can allocate */
        /* the tile data buffer */
        if p_tcd.whole_tile_decoding == 0 {
            let numcomps2 = (*p_tcd.image).numcomps as usize;
            let tile_comps_dw =
                std::slice::from_raw_parts_mut(p_tcd.tcd_image.tiles.comps, numcomps2);
            let img_comps_dw =
                std::slice::from_raw_parts_mut((*p_tcd.image).comps, numcomps2);
            for (compno, (tilec, img_comp)) in
                tile_comps_dw.iter_mut().zip(img_comps_dw.iter_mut()).enumerate()
            {
                let (w, h) = {
                    let res = tilec.resolutions_slice()[img_comp.resno_decoded as usize];
                    (
                        res.win_x1.wrapping_sub(res.win_x0) as usize,
                        res.win_y1.wrapping_sub(res.win_y0) as usize,
                    )
                };
                opj_image_data_free(tilec.data_win as *mut core::ffi::c_void);
                tilec.data_win = std::ptr::null_mut::<OPJ_INT32>();
                let skipped =
                    !p_tcd.used_component.is_null() && *p_tcd.used_component.add(compno) == 0;
                if !skipped && w > 0 && h > 0 {
                    if w > usize::MAX / h {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "Size of tile data exceeds system limits\n",
                        );
                        return 0i32;
                    }
                    let l_data_size = w.wrapping_mul(h);
                    if l_data_size > usize::MAX / core::mem::size_of::<OPJ_INT32>() {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "Size of tile data exceeds system limits\n",
                        );
                        return 0i32;
                    }
                    tilec.data_win = opj_image_data_alloc(
                        l_data_size.wrapping_mul(core::mem::size_of::<OPJ_INT32>()),
                    ) as *mut OPJ_INT32;
                    if tilec.data_win.is_null() {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "Size of tile data exceeds system limits\n",
                        );
                        return 0i32;
                    }
                }
            }
        }
        /*----------------DWT---------------------*/
        /* FIXME _ProfStart(PGROUP_DWT); */
        if opj_tcd_dwt_decode(p_tcd) == 0 {
            return 0i32;
        }
        /* FIXME _ProfStop(PGROUP_DWT); */
        /*----------------MCT-------------------*/
        /* FIXME _ProfStart(PGROUP_MCT); */
        if opj_tcd_mct_decode(p_tcd, p_manager) == 0 {
            return 0i32;
        }
        /* FIXME _ProfStop(PGROUP_MCT); */
        /* FIXME _ProfStart(PGROUP_DC_SHIFT); */
        if opj_tcd_dc_level_shift_decode(p_tcd) == 0 {
            return 0i32;
        }
        /* FIXME _ProfStop(PGROUP_DC_SHIFT); */
        /*---------------TILE-------------------*/
        1i32 /*(/ 8)*/
    }
}

pub(crate) fn opj_tcd_update_tile_data(p_tcd: &mut opj_tcd, mut p_dest: &mut [u8]) -> OPJ_BOOL {
    unsafe {
        let mut p_dest_length = p_dest.len() as u32;
        let mut l_data_size = 0 as OPJ_UINT32;
        let mut l_stride = 0usize;
        let mut l_width = 0usize;
        let mut l_height = 0usize;
        l_data_size = opj_tcd_get_decoded_tile_size(p_tcd, 1i32);
        if l_data_size == (2147483647u32).wrapping_mul(2u32).wrapping_add(1u32)
            || l_data_size > p_dest_length
        {
            return 0i32;
        }
        let numcomps = (*p_tcd.image).numcomps as usize;
        let mut l_tilec = std::slice::from_raw_parts(p_tcd.tcd_image.tiles.comps, numcomps);
        let mut l_img_comp = std::slice::from_raw_parts((*p_tcd.image).comps, numcomps);
        for (l_tilec, l_img_comp) in l_tilec.iter().zip(l_img_comp.iter()) {
            let mut l_size_comp = l_img_comp.prec >> 3i32;
            let l_remaining = l_img_comp.prec & 7u32;
            let l_res = l_tilec.resolutions_slice()[l_img_comp.resno_decoded as usize];
            let mut l_src_data = if p_tcd.whole_tile_decoding != 0 {
                l_width = (l_res.x1 - l_res.x0) as usize;
                l_height = (l_res.y1 - l_res.y0) as usize;
                let min_res = l_tilec.resolutions_slice()
                    [l_tilec.minimum_num_resolutions.wrapping_sub(1) as usize];
                l_stride = (min_res.x1 - min_res.x0) as usize - l_width;
                l_tilec.data
            } else {
                l_width = l_res.win_x1.wrapping_sub(l_res.win_x0) as usize;
                l_height = l_res.win_y1.wrapping_sub(l_res.win_y0) as usize;
                l_stride = 0;
                l_tilec.data_win
            };
            if l_remaining != 0 {
                l_size_comp += 1;
            }
            if l_size_comp == 3u32 {
                l_size_comp = 4 as OPJ_UINT32
            }
            let l_nb_elem = l_height * l_width;
            let mut l_src =
                std::slice::from_raw_parts(l_src_data, l_nb_elem + (l_height * l_stride));
            match l_size_comp {
                1 => {
                    let (dest, remain) = p_dest.split_at_mut(l_nb_elem);
                    p_dest = remain;
                    if l_img_comp.sgnd != 0 {
                        for (src, dest) in l_src
                            .chunks_exact(l_width + l_stride)
                            .zip(dest.chunks_exact_mut(l_width))
                        {
                            let src = &src[0..l_width];
                            for (src, dest) in src.iter().zip(dest.iter_mut()) {
                                *dest = *src as i8 as u8;
                            }
                        }
                    } else {
                        for (src, dest) in l_src
                            .chunks_exact(l_width + l_stride)
                            .zip(dest.chunks_exact_mut(l_width))
                        {
                            let src = &src[0..l_width];
                            for (src, dest) in src.iter().zip(dest.iter_mut()) {
                                *dest = (*src & 0xffi32) as u8;
                            }
                        }
                    }
                }
                2 => {
                    let (dest, remain) = p_dest.split_at_mut(l_nb_elem as usize * 2);
                    p_dest = remain;
                    if l_img_comp.sgnd != 0 {
                        for (src, dest) in l_src
                            .chunks_exact(l_width + l_stride)
                            .zip(dest.chunks_exact_mut(l_width * 2))
                        {
                            let src = &src[0..l_width];
                            for (src, dest) in src.iter().zip(dest.chunks_exact_mut(2)) {
                                let val = *src as i16;
                                dest.copy_from_slice(&val.to_ne_bytes());
                            }
                        }
                    } else {
                        for (src, dest) in l_src
                            .chunks_exact(l_width + l_stride)
                            .zip(dest.chunks_exact_mut(l_width * 2))
                        {
                            let src = &src[0..l_width];
                            for (src, dest) in src.iter().zip(dest.chunks_exact_mut(2)) {
                                let val = (*src & 0xffffi32) as i16;
                                dest.copy_from_slice(&val.to_ne_bytes());
                            }
                        }
                    }
                }
                4 => {
                    let (dest, remain) = p_dest.split_at_mut(l_nb_elem as usize * 4);
                    p_dest = remain;
                    for (src, dest) in l_src
                        .chunks_exact(l_width + l_stride)
                        .zip(dest.chunks_exact_mut(l_width * 4))
                    {
                        let src = &src[0..l_width];
                        for (src, dest) in src.iter().zip(dest.chunks_exact_mut(4)) {
                            dest.copy_from_slice(&src.to_ne_bytes());
                        }
                    }
                }
                _ => {}
            }
        }
        1i32
    }
}
