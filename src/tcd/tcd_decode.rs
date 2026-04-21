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
        let mut l_tcp = p_tcd.tcp;
        let mut l_tile_comp = p_tcd.tcd_image.tiles.comps;
        let mut l_samples: OPJ_SIZE_T = 0;
        let mut i: OPJ_UINT32 = 0;
        if (*l_tcp).mct == 0u32 || !p_tcd.used_component.is_null() {
            return 1i32;
        }
        if p_tcd.whole_tile_decoding != 0 {
            let mut res_comp0 = (*p_tcd.tcd_image.tiles.comps.offset(0))
                .resolutions
                .offset((*l_tile_comp).minimum_num_resolutions as isize)
                .offset(-1);
            /* A bit inefficient: we process more data than needed if */
            /* resno_decoded < l_tile_comp->minimum_num_resolutions-1, */
            /* but we would need to take into account a stride then */
            l_samples = (((*res_comp0).x1 - (*res_comp0).x0) as OPJ_SIZE_T)
                .wrapping_mul(((*res_comp0).y1 - (*res_comp0).y0) as OPJ_SIZE_T);
            if p_tcd.tcd_image.tiles.numcomps >= 3u32
                && ((*l_tile_comp).minimum_num_resolutions
                    != (*p_tcd.tcd_image.tiles.comps.offset(1)).minimum_num_resolutions
                    || (*l_tile_comp).minimum_num_resolutions
                        != (*p_tcd.tcd_image.tiles.comps.offset(2)).minimum_num_resolutions)
            {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Tiles don\'t all have the same dimension. Skip the MCT step.\n",
                );
                return 0i32;
            }
            if p_tcd.tcd_image.tiles.numcomps >= 3u32 {
                let mut res_comp1 = (*p_tcd.tcd_image.tiles.comps.offset(1))
                    .resolutions
                    .offset((*l_tile_comp).minimum_num_resolutions as isize)
                    .offset(-1);
                let mut res_comp2 = (*p_tcd.tcd_image.tiles.comps.offset(2))
                    .resolutions
                    .offset((*l_tile_comp).minimum_num_resolutions as isize)
                    .offset(-1);
                /* testcase 1336.pdf.asan.47.376 */
                if (*(*p_tcd.image).comps.offset(0)).resno_decoded
                    != (*(*p_tcd.image).comps.offset(1)).resno_decoded
                    || (*(*p_tcd.image).comps.offset(0)).resno_decoded
                        != (*(*p_tcd.image).comps.offset(2)).resno_decoded
                    || (((*res_comp1).x1 - (*res_comp1).x0) as OPJ_SIZE_T)
                        .wrapping_mul(((*res_comp1).y1 - (*res_comp1).y0) as OPJ_SIZE_T)
                        != l_samples
                    || (((*res_comp2).x1 - (*res_comp2).x0) as OPJ_SIZE_T)
                        .wrapping_mul(((*res_comp2).y1 - (*res_comp2).y0) as OPJ_SIZE_T)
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
            let mut res_comp0_0 = (*p_tcd.tcd_image.tiles.comps.offset(0))
                .resolutions
                .offset((*(*p_tcd.image).comps.offset(0)).resno_decoded as isize);
            l_samples = ((*res_comp0_0).win_x1.wrapping_sub((*res_comp0_0).win_x0) as OPJ_SIZE_T)
                .wrapping_mul(
                    (*res_comp0_0).win_y1.wrapping_sub((*res_comp0_0).win_y0) as OPJ_SIZE_T
                );
            if p_tcd.tcd_image.tiles.numcomps >= 3u32 {
                let mut res_comp1_0 = (*p_tcd.tcd_image.tiles.comps.offset(1))
                    .resolutions
                    .offset((*(*p_tcd.image).comps.offset(1)).resno_decoded as isize);
                let mut res_comp2_0 = (*p_tcd.tcd_image.tiles.comps.offset(2))
                    .resolutions
                    .offset((*(*p_tcd.image).comps.offset(2)).resno_decoded as isize);
                /* testcase 1336.pdf.asan.47.376 */
                if (*(*p_tcd.image).comps.offset(0)).resno_decoded
                    != (*(*p_tcd.image).comps.offset(1)).resno_decoded
                    || (*(*p_tcd.image).comps.offset(0)).resno_decoded
                        != (*(*p_tcd.image).comps.offset(2)).resno_decoded
                    || ((*res_comp1_0).win_x1.wrapping_sub((*res_comp1_0).win_x0) as OPJ_SIZE_T)
                        .wrapping_mul(
                            (*res_comp1_0).win_y1.wrapping_sub((*res_comp1_0).win_y0) as OPJ_SIZE_T
                        )
                        != l_samples
                    || ((*res_comp2_0).win_x1.wrapping_sub((*res_comp2_0).win_x0) as OPJ_SIZE_T)
                        .wrapping_mul(
                            (*res_comp2_0).win_y1.wrapping_sub((*res_comp2_0).win_y0) as OPJ_SIZE_T
                        )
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
                let l_data = l_data_vec.as_mut_ptr();
                i = 0 as OPJ_UINT32;
                while i < p_tcd.tcd_image.tiles.numcomps {
                    if p_tcd.whole_tile_decoding != 0 {
                        let fresh7 = &mut (*l_data.offset(i as isize));
                        *fresh7 = (*l_tile_comp).data as *mut OPJ_BYTE
                    } else {
                        let fresh8 = &mut (*l_data.offset(i as isize));
                        *fresh8 = (*l_tile_comp).data_win as *mut OPJ_BYTE
                    }
                    l_tile_comp = l_tile_comp.offset(1);
                    i += 1;
                }
                let mct_result;
                {
                    #[cfg(feature = "profiler")]
                    let _span = Span::new(Section::Mct);
                    mct_result = opj_mct_decode_custom(
                        (*l_tcp).m_mct_decoding_matrix.as_mut_ptr() as *mut OPJ_BYTE,
                        l_samples,
                        l_data,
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
                        (*p_tcd.tcd_image.tiles.comps.offset(0)).data,
                        (*p_tcd.tcd_image.tiles.comps.offset(1)).data,
                        (*p_tcd.tcd_image.tiles.comps.offset(2)).data,
                        l_samples,
                    );
                } else {
                    opj_mct_decode(
                        (*p_tcd.tcd_image.tiles.comps.offset(0)).data_win,
                        (*p_tcd.tcd_image.tiles.comps.offset(1)).data_win,
                        (*p_tcd.tcd_image.tiles.comps.offset(2)).data_win,
                        l_samples,
                    );
                }
            } else {
                #[cfg(feature = "profiler")]
                let _span = Span::new(Section::Mct);
                if p_tcd.whole_tile_decoding != 0 {
                    opj_mct_decode_real(
                        (*p_tcd.tcd_image.tiles.comps.offset(0)).data as *mut OPJ_FLOAT32,
                        (*p_tcd.tcd_image.tiles.comps.offset(1)).data as *mut OPJ_FLOAT32,
                        (*p_tcd.tcd_image.tiles.comps.offset(2)).data as *mut OPJ_FLOAT32,
                        l_samples,
                    );
                } else {
                    opj_mct_decode_real(
                        (*p_tcd.tcd_image.tiles.comps.offset(0)).data_win as *mut OPJ_FLOAT32,
                        (*p_tcd.tcd_image.tiles.comps.offset(1)).data_win as *mut OPJ_FLOAT32,
                        (*p_tcd.tcd_image.tiles.comps.offset(2)).data_win as *mut OPJ_FLOAT32,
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
        let mut compno: OPJ_UINT32 = 0;
        let mut l_tile_comp = std::ptr::null_mut::<opj_tcd_tilecomp_t>();
        let mut l_tccp = std::ptr::null_mut::<opj_tccp_t>();
        let mut l_img_comp = std::ptr::null_mut::<opj_image_comp_t>();
        let mut l_res = std::ptr::null_mut::<opj_tcd_resolution_t>();
        let mut l_width: OPJ_UINT32 = 0;
        let mut l_height: OPJ_UINT32 = 0;
        let mut i: OPJ_UINT32 = 0;
        let mut j: OPJ_UINT32 = 0;
        let mut l_current_ptr = std::ptr::null_mut::<OPJ_INT32>();
        let mut l_min: OPJ_INT32 = 0;
        let mut l_max: OPJ_INT32 = 0;
        let mut l_stride: OPJ_UINT32 = 0;
        l_tile_comp = p_tcd.tcd_image.tiles.comps;
        l_tccp = (*p_tcd.tcp).tccps.as_mut_ptr();
        l_img_comp = (*p_tcd.image).comps;
        compno = 0 as OPJ_UINT32;
        while compno < p_tcd.tcd_image.tiles.numcomps {
            if !(!p_tcd.used_component.is_null()
                && *p_tcd.used_component.offset(compno as isize) == 0)
            {
                l_res = (*l_tile_comp)
                    .resolutions
                    .offset((*l_img_comp).resno_decoded as isize);
                if p_tcd.whole_tile_decoding == 0 {
                    l_width = (*l_res).win_x1.wrapping_sub((*l_res).win_x0);
                    l_height = (*l_res).win_y1.wrapping_sub((*l_res).win_y0);
                    l_stride = 0 as OPJ_UINT32;
                    l_current_ptr = (*l_tile_comp).data_win
                } else {
                    l_width = ((*l_res).x1 - (*l_res).x0) as OPJ_UINT32;
                    l_height = ((*l_res).y1 - (*l_res).y0) as OPJ_UINT32;
                    l_stride = (((*(*l_tile_comp)
                        .resolutions
                        .offset((*l_tile_comp).minimum_num_resolutions.wrapping_sub(1u32) as isize))
                    .x1
                        - (*(*l_tile_comp).resolutions.offset(
                            (*l_tile_comp).minimum_num_resolutions.wrapping_sub(1u32) as isize,
                        ))
                        .x0) as OPJ_UINT32)
                        .wrapping_sub(l_width);
                    l_current_ptr = (*l_tile_comp).data;
                    assert!(
                        l_height == 0u32
                            || l_width.wrapping_add(l_stride) as usize
                                <= (*l_tile_comp).data_size.wrapping_div(l_height as usize)
                    );
                    /*MUPDF*/
                }

                if l_width != 0 && l_height != 0 {
                    if (*l_img_comp).sgnd != 0 {
                        l_min = -((1i32) << (*l_img_comp).prec.wrapping_sub(1u32));
                        l_max = ((1i32) << (*l_img_comp).prec.wrapping_sub(1u32)) - 1i32
                    } else {
                        l_min = 0i32;
                        l_max = ((1u32) << (*l_img_comp).prec).wrapping_sub(1u32) as OPJ_INT32
                    }

                    if (*l_tccp).qmfbid == 1u32 {
                        j = 0 as OPJ_UINT32;
                        while j < l_height {
                            i = 0 as OPJ_UINT32;
                            while i < l_width {
                                /* TODO: do addition on int64 ? */
                                *l_current_ptr = opj_int_clamp(
                                    *l_current_ptr + (*l_tccp).m_dc_level_shift,
                                    l_min,
                                    l_max,
                                );
                                l_current_ptr = l_current_ptr.offset(1);
                                i += 1;
                            }
                            l_current_ptr = l_current_ptr.offset(l_stride as isize);
                            j += 1;
                        }
                    } else {
                        j = 0 as OPJ_UINT32;
                        while j < l_height {
                            i = 0 as OPJ_UINT32;
                            while i < l_width {
                                let mut l_value = *(l_current_ptr as *mut OPJ_FLOAT32);
                                if l_value > 2147483647 as core::ffi::c_float {
                                    *l_current_ptr = l_max
                                } else if l_value < (-(2147483647i32) - 1i32) as core::ffi::c_float
                                {
                                    *l_current_ptr = l_min
                                } else {
                                    /* Do addition on int64 to avoid overflows */
                                    let mut l_value_int = opj_lrintf(l_value);
                                    *l_current_ptr = opj_int64_clamp(
                                        l_value_int + (*l_tccp).m_dc_level_shift as i64,
                                        l_min as OPJ_INT64,
                                        l_max as OPJ_INT64,
                                    )
                                        as OPJ_INT32
                                }
                                l_current_ptr = l_current_ptr.offset(1);
                                i += 1;
                            }
                            l_current_ptr = l_current_ptr.offset(l_stride as isize);
                            j += 1;
                        }
                    }
                }
            }
            compno = compno.wrapping_add(1);
            l_img_comp = l_img_comp.offset(1);
            l_tccp = l_tccp.offset(1);
            l_tile_comp = l_tile_comp.offset(1)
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
            compno = 0 as OPJ_UINT32;
            while compno < (*p_tcd.image).numcomps {
                let mut tilec: *mut opj_tcd_tilecomp_t =
                    &mut *p_tcd.tcd_image.tiles.comps.offset(compno as isize)
                        as *mut opj_tcd_tilecomp_t;
                let mut l_res: *mut opj_tcd_resolution_t = &mut *(*tilec)
                    .resolutions
                    .offset((*tilec).minimum_num_resolutions.wrapping_sub(1u32) as isize)
                    as *mut opj_tcd_resolution_t;
                let mut l_data_size: OPJ_SIZE_T = 0;
                /* compute l_data_size with overflow check */
                let mut res_w = ((*l_res).x1 - (*l_res).x0) as OPJ_SIZE_T;
                let mut res_h = ((*l_res).y1 - (*l_res).y0) as OPJ_SIZE_T;
                if !(!p_tcd.used_component.is_null()
                    && *p_tcd.used_component.offset(compno as isize) == 0)
                {
                    /* issue 733, l_data_size == 0U, probably something wrong should be checked before getting here */
                    if res_h > 0 && res_w > (usize::MAX).wrapping_div(res_h) {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "Size of tile data exceeds system limits\n",
                        );
                        return 0i32;
                    }
                    l_data_size = res_w.wrapping_mul(res_h);
                    if (usize::MAX).wrapping_div(core::mem::size_of::<OPJ_UINT32>()) < l_data_size {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "Size of tile data exceeds system limits\n",
                        );
                        return 0i32;
                    }
                    l_data_size = (l_data_size as usize)
                        .wrapping_mul(core::mem::size_of::<OPJ_UINT32>())
                        as OPJ_SIZE_T as OPJ_SIZE_T;
                    (*tilec).data_size_needed = l_data_size;
                    if opj_alloc_tile_component_data(tilec) == 0 {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "Size of tile data exceeds system limits\n",
                        );
                        return 0i32;
                    }
                }
                compno += 1;
            }
        } else {
            /* Compute restricted tile-component and tile-resolution coordinates */
            /* of the window of interest, but defer the memory allocation until */
            /* we know the resno_decoded */
            compno = 0 as OPJ_UINT32;
            while compno < (*p_tcd.image).numcomps {
                let mut resno: OPJ_UINT32 = 0;
                let mut tilec_0: *mut opj_tcd_tilecomp_t =
                    &mut *p_tcd.tcd_image.tiles.comps.offset(compno as isize)
                        as *mut opj_tcd_tilecomp_t;
                let mut image_comp: *mut opj_image_comp_t =
                    &mut *(*p_tcd.image).comps.offset(compno as isize) as *mut opj_image_comp_t;
                if !(!p_tcd.used_component.is_null()
                    && *p_tcd.used_component.offset(compno as isize) == 0)
                {
                    /* Compute the intersection of the area of interest, expressed in tile coordinates */
                    /* with the tile coordinates */
                    (*tilec_0).win_x0 = opj_uint_max(
                        (*tilec_0).x0 as OPJ_UINT32,
                        opj_uint_ceildiv(p_tcd.win_x0, (*image_comp).dx),
                    );
                    (*tilec_0).win_y0 = opj_uint_max(
                        (*tilec_0).y0 as OPJ_UINT32,
                        opj_uint_ceildiv(p_tcd.win_y0, (*image_comp).dy),
                    );
                    (*tilec_0).win_x1 = opj_uint_min(
                        (*tilec_0).x1 as OPJ_UINT32,
                        opj_uint_ceildiv(p_tcd.win_x1, (*image_comp).dx),
                    );
                    (*tilec_0).win_y1 = opj_uint_min(
                        (*tilec_0).y1 as OPJ_UINT32,
                        opj_uint_ceildiv(p_tcd.win_y1, (*image_comp).dy),
                    );
                    if (*tilec_0).win_x1 < (*tilec_0).win_x0
                        || (*tilec_0).win_y1 < (*tilec_0).win_y0
                    {
                        /* We should not normally go there. The circumstance is when */
                        /* the tile coordinates do not intersect the area of interest */
                        /* Upper level logic should not even try to decode that tile */
                        event_msg!(p_manager, EVT_ERROR, "Invalid tilec->win_xxx values\n",);
                        return 0i32;
                    }
                    resno = 0 as OPJ_UINT32;
                    while resno < (*tilec_0).numresolutions {
                        let mut res = (*tilec_0).resolutions.offset(resno as isize);
                        (*res).win_x0 = opj_uint_ceildivpow2(
                            (*tilec_0).win_x0,
                            (*tilec_0)
                                .numresolutions
                                .wrapping_sub(1u32)
                                .wrapping_sub(resno),
                        );
                        (*res).win_y0 = opj_uint_ceildivpow2(
                            (*tilec_0).win_y0,
                            (*tilec_0)
                                .numresolutions
                                .wrapping_sub(1u32)
                                .wrapping_sub(resno),
                        );
                        (*res).win_x1 = opj_uint_ceildivpow2(
                            (*tilec_0).win_x1,
                            (*tilec_0)
                                .numresolutions
                                .wrapping_sub(1u32)
                                .wrapping_sub(resno),
                        );
                        (*res).win_y1 = opj_uint_ceildivpow2(
                            (*tilec_0).win_y1,
                            (*tilec_0)
                                .numresolutions
                                .wrapping_sub(1u32)
                                .wrapping_sub(resno),
                        );
                        resno += 1;
                    }
                }
                compno += 1;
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
            compno = 0 as OPJ_UINT32;
            while compno < (*p_tcd.image).numcomps {
                let mut tilec_1: *mut opj_tcd_tilecomp_t =
                    &mut *p_tcd.tcd_image.tiles.comps.offset(compno as isize)
                        as *mut opj_tcd_tilecomp_t;
                let mut image_comp_0: *mut opj_image_comp_t =
                    &mut *(*p_tcd.image).comps.offset(compno as isize) as *mut opj_image_comp_t;
                let mut res_0 = (*tilec_1)
                    .resolutions
                    .offset((*image_comp_0).resno_decoded as isize);
                let mut w = (*res_0).win_x1.wrapping_sub((*res_0).win_x0) as OPJ_SIZE_T;
                let mut h = (*res_0).win_y1.wrapping_sub((*res_0).win_y0) as OPJ_SIZE_T;
                let mut l_data_size_0: OPJ_SIZE_T = 0;
                opj_image_data_free((*tilec_1).data_win as *mut core::ffi::c_void);
                (*tilec_1).data_win = std::ptr::null_mut::<OPJ_INT32>();
                if !(!p_tcd.used_component.is_null()
                    && *p_tcd.used_component.offset(compno as isize) == 0)
                    && w > 0
                    && h > 0
                {
                    if w > (usize::MAX).wrapping_div(h) {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "Size of tile data exceeds system limits\n",
                        );
                        return 0i32;
                    }
                    l_data_size_0 = w.wrapping_mul(h);
                    if l_data_size_0 > (usize::MAX).wrapping_div(core::mem::size_of::<OPJ_INT32>())
                    {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "Size of tile data exceeds system limits\n",
                        );
                        return 0i32;
                    }
                    l_data_size_0 = (l_data_size_0 as usize)
                        .wrapping_mul(core::mem::size_of::<OPJ_INT32>())
                        as OPJ_SIZE_T as OPJ_SIZE_T;
                    (*tilec_1).data_win = opj_image_data_alloc(l_data_size_0) as *mut OPJ_INT32;
                    if (*tilec_1).data_win.is_null() {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "Size of tile data exceeds system limits\n",
                        );
                        return 0i32;
                    }
                }
                compno += 1;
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
            let l_res = l_tilec
                .resolutions
                .offset(l_img_comp.resno_decoded as isize);
            let mut l_src_data = if p_tcd.whole_tile_decoding != 0 {
                l_width = ((*l_res).x1 - (*l_res).x0) as usize;
                l_height = ((*l_res).y1 - (*l_res).y0) as usize;
                l_stride = (((*l_tilec
                    .resolutions
                    .offset((*l_tilec).minimum_num_resolutions.wrapping_sub(1u32) as isize))
                .x1 - (*l_tilec
                    .resolutions
                    .offset((*l_tilec).minimum_num_resolutions.wrapping_sub(1u32) as isize))
                .x0) as usize)
                    .wrapping_sub(l_width);
                l_tilec.data
            } else {
                l_width = (*l_res).win_x1.wrapping_sub((*l_res).win_x0) as usize;
                l_height = (*l_res).win_y1.wrapping_sub((*l_res).win_y0) as usize;
                l_stride = 0 as usize;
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
