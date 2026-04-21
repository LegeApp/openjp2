//! Encoder tile pipeline (DC shift → MCT → DWT → T1 → rate alloc → T2).

use crate::dwt::*;
use crate::event::*;
use crate::mct::*;
use crate::openjpeg::*;
use crate::pi::FINAL_PASS;
use crate::t2::*;
use crate::tier1::*;

use super::rate_alloc::{opj_tcd_rateallocate, opj_tcd_rateallocate_fixed};

pub(crate) fn opj_tcd_encode_tile(
    mut p_tcd: &mut opj_tcd,
    mut p_tile_no: OPJ_UINT32,
    mut p_dest: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut p_max_length: OPJ_UINT32,
    mut p_cstr_info: *mut opj_codestream_info_t,
    mut p_marker_info: *mut opj_tcd_marker_info_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        if p_tcd.cur_tp_num == 0u32 {
            p_tcd.tcd_tileno = p_tile_no;
            p_tcd.tcp = &mut (&mut (*p_tcd.cp).tcps)[p_tile_no as usize] as *mut opj_tcp_t;
            /* FIXME _ProfStop(PGROUP_RATE); */
            if !p_cstr_info.is_null() {
                let mut l_num_packs = 0 as OPJ_UINT32;
                let mut i: OPJ_UINT32 = 0;
                /* INDEX >> "Precinct_nb_X et Precinct_nb_Y" */
                let mut l_tilec_idx: *mut opj_tcd_tilecomp_t =
                    &mut *p_tcd.tcd_image.tiles.comps.offset(0) as *mut opj_tcd_tilecomp_t; /* based on component 0 */
                let mut l_tccp = (*p_tcd.tcp).tccps.as_mut_ptr(); /* based on component 0 */
                i = 0 as OPJ_UINT32;
                while i < (*l_tilec_idx).numresolutions {
                    let mut l_res_idx: *mut opj_tcd_resolution_t =
                        &mut *(*l_tilec_idx).resolutions.offset(i as isize)
                            as *mut opj_tcd_resolution_t;
                    (*(*p_cstr_info).tile.offset(p_tile_no as isize)).pw[i as usize] =
                        (*l_res_idx).pw as core::ffi::c_int;
                    (*(*p_cstr_info).tile.offset(p_tile_no as isize)).ph[i as usize] =
                        (*l_res_idx).ph as core::ffi::c_int;
                    l_num_packs = (l_num_packs as core::ffi::c_uint)
                        .wrapping_add((*l_res_idx).pw.wrapping_mul((*l_res_idx).ph))
                        as OPJ_UINT32;
                    (*(*p_cstr_info).tile.offset(p_tile_no as isize)).pdx[i as usize] =
                        (*l_tccp).prcw[i as usize] as core::ffi::c_int;
                    (*(*p_cstr_info).tile.offset(p_tile_no as isize)).pdy[i as usize] =
                        (*l_tccp).prch[i as usize] as core::ffi::c_int;
                    i += 1;
                }
                let fresh0 = &mut (*(*p_cstr_info).tile.offset(p_tile_no as isize)).packet;
                let n_packets = ((*p_cstr_info).numcomps as usize)
                    .wrapping_mul((*p_cstr_info).numlayers as usize)
                    .wrapping_mul(l_num_packs as usize);
                if n_packets == 0 {
                    *fresh0 = core::ptr::null_mut();
                } else {
                    let mut packets = alloc::vec::Vec::<opj_packet_info_t>::new();
                    if packets.try_reserve_exact(n_packets).is_err() {
                        return 0i32;
                    }
                    let z = core::mem::zeroed::<opj_packet_info_t>();
                    packets.resize(n_packets, z);
                    let p = packets.as_mut_ptr();
                    core::mem::forget(packets);
                    *fresh0 = p;
                }
                if (*(*p_cstr_info).tile.offset(p_tile_no as isize))
                    .packet
                    .is_null()
                {
                    /* FIXME event manager error callback */
                    return 0i32;
                }
            }
            if opj_tcd_dc_level_shift_encode(p_tcd) == 0 {
                return 0i32;
            }
            if opj_tcd_mct_encode(p_tcd) == 0 {
                return 0i32;
            }
            if opj_tcd_dwt_encode(p_tcd) == 0 {
                return 0i32;
            }
            if opj_tcd_t1_encode(p_tcd) == 0 {
                return 0i32;
            }
            if opj_tcd_rate_allocate_encode(p_tcd, p_dest, p_max_length, p_cstr_info, p_manager)
                == 0
            {
                return 0i32;
            }
        }
        /* << INDEX */
        /* FIXME _ProfStart(PGROUP_DC_SHIFT); */
        /*---------------TILE-------------------*/
        /* FIXME _ProfStop(PGROUP_DC_SHIFT); */
        /* FIXME _ProfStart(PGROUP_MCT); */
        /* FIXME _ProfStop(PGROUP_MCT); */
        /* FIXME _ProfStart(PGROUP_DWT); */
        /* FIXME  _ProfStop(PGROUP_DWT); */
        /* FIXME  _ProfStart(PGROUP_T1); */
        /* FIXME _ProfStop(PGROUP_T1); */
        /* FIXME _ProfStart(PGROUP_RATE); */
        /*--------------TIER2------------------*/
        /* INDEX */
        if !p_cstr_info.is_null() {
            (*p_cstr_info).index_write = 1i32
        }
        /* FIXME _ProfStart(PGROUP_T2); */
        if opj_tcd_t2_encode(
            p_tcd,
            p_dest,
            p_data_written,
            p_max_length,
            p_cstr_info,
            p_marker_info,
            p_manager,
        ) == 0
        {
            return 0i32;
        }
        /* FIXME _ProfStop(PGROUP_T2); */
        /*---------------CLEAN-------------------*/
        1i32
    }
}
pub(crate) fn opj_tcd_get_encoder_input_buffer_size(mut p_tcd: &mut opj_tcd) -> OPJ_SIZE_T {
    let mut l_data_size = 0 as OPJ_SIZE_T;
    let mut l_size_comp: OPJ_UINT32 = 0;
    let mut l_remaining: OPJ_UINT32 = 0;
    let (l_tilec, l_img_comp) = unsafe {
        let numcomps = (*p_tcd.image).numcomps as usize;
        let mut l_tilec = std::slice::from_raw_parts(p_tcd.tcd_image.tiles.comps, numcomps);
        let mut l_img_comp = std::slice::from_raw_parts((*p_tcd.image).comps, numcomps);
        (l_tilec, l_img_comp)
    };
    for (l_tilec, l_img_comp) in l_tilec.iter().zip(l_img_comp.iter()) {
        l_size_comp = l_img_comp.prec >> 3i32;
        l_remaining = l_img_comp.prec & 7u32;
        if l_remaining != 0 {
            l_size_comp += 1;
        }
        if l_size_comp == 3u32 {
            l_size_comp = 4 as OPJ_UINT32
        }
        l_data_size = (l_data_size as usize).wrapping_add(
            (l_size_comp as usize).wrapping_mul(
                ((l_tilec.x1 - l_tilec.x0) as OPJ_SIZE_T)
                    .wrapping_mul((l_tilec.y1 - l_tilec.y0) as OPJ_SIZE_T),
            ),
        ) as OPJ_SIZE_T as OPJ_SIZE_T;
    }
    l_data_size
}

fn opj_tcd_dc_level_shift_encode(mut p_tcd: &mut opj_tcd) -> OPJ_BOOL {
    unsafe {
        let mut compno: OPJ_UINT32 = 0;
        let mut l_tile_comp = std::ptr::null_mut::<opj_tcd_tilecomp_t>();
        let mut l_tccp = std::ptr::null_mut::<opj_tccp_t>();
        let mut l_img_comp = std::ptr::null_mut::<opj_image_comp_t>();
        let mut l_nb_elem: OPJ_SIZE_T = 0;
        let mut i: OPJ_SIZE_T = 0;
        let mut l_current_ptr = std::ptr::null_mut::<OPJ_INT32>();
        l_tile_comp = p_tcd.tcd_image.tiles.comps;
        l_tccp = (*p_tcd.tcp).tccps.as_mut_ptr();
        l_img_comp = (*p_tcd.image).comps;
        compno = 0 as OPJ_UINT32;
        while compno < p_tcd.tcd_image.tiles.numcomps {
            l_current_ptr = (*l_tile_comp).data;
            l_nb_elem = (((*l_tile_comp).x1 - (*l_tile_comp).x0) as OPJ_SIZE_T)
                .wrapping_mul(((*l_tile_comp).y1 - (*l_tile_comp).y0) as OPJ_SIZE_T);
            if (*l_tccp).qmfbid == 1u32 {
                i = 0 as OPJ_SIZE_T;
                while i < l_nb_elem {
                    *l_current_ptr -= (*l_tccp).m_dc_level_shift;
                    l_current_ptr = l_current_ptr.offset(1);
                    i += 1;
                }
            } else {
                i = 0 as OPJ_SIZE_T;
                while i < l_nb_elem {
                    *(l_current_ptr as *mut OPJ_FLOAT32) =
                        (*l_current_ptr - (*l_tccp).m_dc_level_shift) as OPJ_FLOAT32;
                    l_current_ptr = l_current_ptr.offset(1);
                    i += 1;
                }
            }
            l_img_comp = l_img_comp.offset(1);
            l_tccp = l_tccp.offset(1);
            l_tile_comp = l_tile_comp.offset(1);
            compno += 1;
        }
        1i32
    }
}
fn opj_tcd_mct_encode(mut p_tcd: &mut opj_tcd) -> OPJ_BOOL {
    unsafe {
        let mut l_tile_comp = p_tcd.tcd_image.tiles.comps;
        let mut samples = (((*l_tile_comp).x1 - (*l_tile_comp).x0) as OPJ_SIZE_T)
            .wrapping_mul(((*l_tile_comp).y1 - (*l_tile_comp).y0) as OPJ_SIZE_T);
        let mut i: OPJ_UINT32 = 0;
        let mut l_data = std::ptr::null_mut::<*mut OPJ_BYTE>();
        let mut l_tcp = p_tcd.tcp;
        if (*p_tcd.tcp).mct == 0 {
            return 1i32;
        }
        if (*p_tcd.tcp).mct == 2u32 {
            if (*p_tcd.tcp).m_mct_coding_matrix.is_empty() {
                return 1i32;
            }
            let mut l_data_vec: Vec<*mut OPJ_BYTE> =
                vec![std::ptr::null_mut(); p_tcd.tcd_image.tiles.numcomps as usize];
            l_data = l_data_vec.as_mut_ptr();
            i = 0 as OPJ_UINT32;
            while i < p_tcd.tcd_image.tiles.numcomps {
                let fresh9 = &mut (*l_data.offset(i as isize));
                *fresh9 = (*l_tile_comp).data as *mut OPJ_BYTE;
                l_tile_comp = l_tile_comp.offset(1);
                i += 1;
            }
            if opj_mct_encode_custom(
                (*p_tcd.tcp).m_mct_coding_matrix.as_mut_ptr() as *mut OPJ_BYTE,
                samples,
                l_data,
                p_tcd.tcd_image.tiles.numcomps,
                (*(*p_tcd.image).comps).sgnd,
            ) == 0
            {
                return 0i32;
            }
        } else if (&(*l_tcp).tccps)[0].qmfbid == 0u32 {
            opj_mct_encode_real(
                (*p_tcd.tcd_image.tiles.comps.offset(0)).data as *mut OPJ_FLOAT32,
                (*p_tcd.tcd_image.tiles.comps.offset(1)).data as *mut OPJ_FLOAT32,
                (*p_tcd.tcd_image.tiles.comps.offset(2)).data as *mut OPJ_FLOAT32,
                samples,
            );
        } else {
            opj_mct_encode(
                (*p_tcd.tcd_image.tiles.comps.offset(0)).data,
                (*p_tcd.tcd_image.tiles.comps.offset(1)).data,
                (*p_tcd.tcd_image.tiles.comps.offset(2)).data,
                samples,
            );
        }
        1i32
    }
}
fn opj_tcd_dwt_encode(mut p_tcd: &mut opj_tcd) -> OPJ_BOOL {
    unsafe {
        let mut l_tile_comp = p_tcd.tcd_image.tiles.comps;
        let mut l_tccp = (*p_tcd.tcp).tccps.as_mut_ptr();
        let mut compno: OPJ_UINT32 = 0;
        compno = 0 as OPJ_UINT32;
        while compno < p_tcd.tcd_image.tiles.numcomps {
            if (*l_tccp).qmfbid == 1u32 {
                let tile_view = make_dwt_encode_i32_view(l_tile_comp);
                if !dwt_encode(tile_view, l_tile_comp) {
                    return 0i32;
                }
            } else if (*l_tccp).qmfbid == 0u32 {
                let tile_view = make_dwt_encode_f32_view(l_tile_comp);
                if !dwt_encode_real(tile_view, l_tile_comp) {
                    return 0i32;
                }
            }
            l_tile_comp = l_tile_comp.offset(1);
            l_tccp = l_tccp.offset(1);
            compno += 1;
        }
        1i32
    }
}
fn opj_tcd_t1_encode(mut p_tcd: &mut opj_tcd) -> OPJ_BOOL {
    unsafe {
        let mut l_mct_norms = std::ptr::null::<OPJ_FLOAT64>();
        let mut l_mct_numcomps = 0u32;
        let mut l_tcp = p_tcd.tcp;
        if (*l_tcp).mct == 1u32 {
            l_mct_numcomps = 3u32;
            /* irreversible encoding */
            if (&(*l_tcp).tccps)[0].qmfbid == 0u32 {
                l_mct_norms = opj_mct_get_mct_norms_real()
            } else {
                l_mct_norms = opj_mct_get_mct_norms()
            }
        } else if (*l_tcp).mct == 2u32 {
            l_mct_numcomps = (*p_tcd.image).numcomps;
            l_mct_norms = if (*l_tcp).mct_norms.is_empty() {
                std::ptr::null()
            } else {
                (*l_tcp).mct_norms.as_ptr()
            };
        } else {
            /* No MCT: do not apply any weighting. */
            l_mct_numcomps = 0u32;
            l_mct_norms = std::ptr::null();
        }
        opj_t1_encode_cblks(
            &mut p_tcd.tcd_image.tiles,
            l_tcp,
            l_mct_norms,
            l_mct_numcomps,
        )
    }
}
fn opj_tcd_t2_encode(
    mut p_tcd: &mut opj_tcd,
    mut p_dest_data: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut p_max_dest_size: OPJ_UINT32,
    mut p_cstr_info: *mut opj_codestream_info_t,
    mut p_marker_info: *mut opj_tcd_marker_info_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_t2 = std::ptr::null_mut::<opj_t2_t>();
        l_t2 = opj_t2_create(p_tcd.image, p_tcd.cp);
        if l_t2.is_null() {
            return 0i32;
        }
        if opj_t2_encode_packets(
            l_t2,
            p_tcd.tcd_tileno,
            &mut p_tcd.tcd_image.tiles,
            (*p_tcd.tcp).numlayers,
            p_dest_data,
            p_data_written,
            p_max_dest_size,
            p_cstr_info,
            p_marker_info,
            p_tcd.tp_num,
            p_tcd.tp_pos,
            p_tcd.cur_pino,
            FINAL_PASS,
            p_manager,
        ) == 0
        {
            opj_t2_destroy(l_t2);
            return 0i32;
        }
        opj_t2_destroy(l_t2);
        /*---------------CLEAN-------------------*/
        1i32
    }
}
fn opj_tcd_rate_allocate_encode(
    mut p_tcd: &mut opj_tcd,
    mut p_dest_data: *mut OPJ_BYTE,
    mut p_max_dest_size: OPJ_UINT32,
    mut p_cstr_info: *mut opj_codestream_info_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_cp = p_tcd.cp;
        let mut l_nb_written = 0 as OPJ_UINT32;
        if !p_cstr_info.is_null() {
            (*p_cstr_info).index_write = 0i32
        }

        if (*l_cp)
            .m_specific_param
            .enc()
            .m_quality_layer_alloc_strategy
            == J2K_QUALITY_LAYER_ALLOCATION_STRATEGY::RATE_DISTORTION_RATIO
            || (*l_cp)
                .m_specific_param
                .enc()
                .m_quality_layer_alloc_strategy
                == J2K_QUALITY_LAYER_ALLOCATION_STRATEGY::FIXED_DISTORTION_RATIO
        {
            if opj_tcd_rateallocate(
                p_tcd,
                p_dest_data,
                &mut l_nb_written,
                p_max_dest_size,
                p_cstr_info,
                p_manager,
            ) == 0
            {
                return 0i32;
            }
        } else {
            /* Fixed layer allocation */
            opj_tcd_rateallocate_fixed(p_tcd); /*(/ 8)*/
        } /* (%8) */
        1i32
    }
}

pub(crate) fn opj_tcd_copy_tile_data(p_tcd: &mut opj_tcd, mut p_src: &[u8]) -> OPJ_BOOL {
    unsafe {
        let mut l_data_size = 0 as OPJ_SIZE_T;
        let mut l_size_comp: OPJ_UINT32 = 0;
        let mut l_remaining: OPJ_UINT32 = 0;
        let mut l_nb_elem: OPJ_SIZE_T = 0;
        l_data_size = opj_tcd_get_encoder_input_buffer_size(p_tcd);
        if l_data_size != p_src.len() {
            return 0i32;
        }
        let numcomps = (*p_tcd.image).numcomps as usize;
        let mut l_tilec = std::slice::from_raw_parts(p_tcd.tcd_image.tiles.comps, numcomps);
        let mut l_img_comp = std::slice::from_raw_parts((*p_tcd.image).comps, numcomps);
        for (l_tilec, l_img_comp) in l_tilec.iter().zip(l_img_comp.iter()) {
            l_size_comp = l_img_comp.prec >> 3i32;
            l_remaining = l_img_comp.prec & 7u32;
            l_nb_elem = ((l_tilec.x1 - l_tilec.x0) as OPJ_SIZE_T)
                .wrapping_mul((l_tilec.y1 - l_tilec.y0) as OPJ_SIZE_T);
            if l_remaining != 0 {
                l_size_comp += 1;
            }
            if l_size_comp == 3u32 {
                l_size_comp = 4 as OPJ_UINT32
            }
            let l_dest = std::slice::from_raw_parts_mut(l_tilec.data, l_nb_elem as usize);
            match l_size_comp {
                1 => {
                    let (src, remain) = p_src.split_at(l_nb_elem);
                    if l_img_comp.sgnd != 0 {
                        for (src, dest) in src.iter().zip(l_dest.iter_mut()) {
                            *dest = *src as OPJ_INT32;
                        }
                    } else {
                        for (src, dest) in src.iter().zip(l_dest.iter_mut()) {
                            *dest = (*src as core::ffi::c_int) & 0xffi32;
                        }
                    }
                    p_src = remain;
                }
                2 => {
                    let (src, remain) = p_src.split_at(l_nb_elem * 2);
                    if l_img_comp.sgnd != 0 {
                        for (src, dest) in src.chunks_exact(2).zip(l_dest.iter_mut()) {
                            *dest = u16::from_ne_bytes([src[0], src[1]]) as OPJ_INT32;
                        }
                    } else {
                        for (src, dest) in src.chunks_exact(2).zip(l_dest.iter_mut()) {
                            *dest = u16::from_ne_bytes([src[0], src[1]]) as i32 & 0xffffi32;
                        }
                    }
                    p_src = remain;
                }
                4 => {
                    let (src, remain) = p_src.split_at(l_nb_elem * 4);
                    for (src, dest) in src.chunks_exact(4).zip(l_dest.iter_mut()) {
                        *dest = u32::from_ne_bytes([src[0], src[1], src[2], src[3]]) as OPJ_INT32;
                    }
                    p_src = remain;
                }
                _ => (),
            }
        }
        1i32
    }
}
