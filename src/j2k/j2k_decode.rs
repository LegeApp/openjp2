use super::*;

pub(super) fn opj_j2k_setup_header_reading(
    _p_j2k: &mut opj_j2k,
    list: &mut opj_j2k_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(opj_j2k_read_header_procedure);
    /* DEVELOPER CORNER, add your custom procedures */
    list.add(opj_j2k_copy_default_tcp_and_create_tcd);
    1i32
}

pub(super) fn opj_j2k_setup_decoding_validation(
    _p_j2k: &mut opj_j2k,
    list: &mut opj_j2k_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(opj_j2k_build_decoder);
    list.add(opj_j2k_decoding_validation);
    /* DEVELOPER CORNER, add your custom validation procedure */
    1i32
}

pub(super) fn opj_j2k_mct_validation(
    mut p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_is_valid = 1i32;
    if p_j2k.m_cp.rsiz as core::ffi::c_int & 0x8200i32 == 0x8200i32 {
        let l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw) as usize;
        let l_numcomps = p_j2k.private_image().numcomps;
        for i in 0..l_nb_tiles {
            if p_j2k.m_cp.tcps[i].mct == 2u32 {
                l_is_valid &=
                    (!p_j2k.m_cp.tcps[i].m_mct_coding_matrix.is_empty()) as core::ffi::c_int;
                for j in 0..l_numcomps as usize {
                    l_is_valid &=
                        (p_j2k.m_cp.tcps[i].tccps[j].qmfbid & 1u32 == 0) as core::ffi::c_int;
                }
            }
        }
    }
    l_is_valid
}

pub(super) fn opj_j2k_decoding_validation(
    mut p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_is_valid = 1i32;
    /* preconditions*/

    /* STATE checking */
    /* make sure the state is at 0 */
    l_is_valid &= (p_j2k.decoder().m_state == J2KState::NONE) as core::ffi::c_int;
    /* PARAMETER VALIDATION */
    l_is_valid
}

pub(super) fn opj_j2k_read_header_procedure(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_marker_size: OPJ_UINT32 = 0;
        let mut l_has_siz = 0i32;
        let mut l_has_cod = 0i32;
        let mut l_has_qcd = 0i32;
        /* preconditions */

        /*  We enter in the main header */
        p_j2k.decoder().m_state = J2KState::MHSOC;
        /* Try to read the SOC marker, the codestream must begin with SOC marker */
        if opj_j2k_read_soc(p_j2k, p_stream, p_manager) == 0 {
            event_msg!(p_manager, EVT_ERROR, "Expected a SOC marker \n",);
            return 0i32;
        }
        /* Try to read 2 bytes (the next marker ID) from stream and copy them into the buffer */
        if opj_stream_read_data(
            p_stream,
            p_j2k.decoder().m_header_data.as_mut_ptr(),
            2 as OPJ_SIZE_T,
            p_manager,
        ) != 2
        {
            event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
            return 0i32;
        }
        /* Read 2 bytes as the new marker ID */
        let mut l_current_marker = J2KMarker::from_buffer(p_j2k.decoder().m_header_data.as_ptr());
        /* Try to read until the SOT is detected */
        while l_current_marker != J2KMarker::SOT {
            /* Check if the current marker ID is valid */
            if l_current_marker.is_invalid() {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "A marker ID was expected (0xff--) instead of %.8x\n",
                    l_current_marker.as_u32(),
                );
                return 0i32;
            }
            /* Get the marker handler from the marker ID */
            let mut l_marker_handler = l_current_marker;
            /* Manage case where marker is unknown */
            if l_marker_handler.is_unknown() {
                if opj_j2k_read_unk(p_j2k, p_stream, &mut l_current_marker, p_manager) == 0 {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Unknown marker has been detected and generated error.\n",
                    );
                    return 0i32;
                }
                if l_current_marker == J2KMarker::SOT {
                    break;
                }
                l_marker_handler = l_current_marker;
            }
            if l_marker_handler == J2KMarker::SIZ {
                /* Mark required SIZ marker as found */
                l_has_siz = 1i32
            }
            if l_marker_handler == J2KMarker::COD {
                /* Mark required COD marker as found */
                l_has_cod = 1i32
            }
            if l_marker_handler == J2KMarker::QCD {
                /* Mark required QCD marker as found */
                l_has_qcd = 1i32
            }
            /* Check if the marker is known and if it is the right place to find it */
            if p_j2k.decoder().m_state & l_marker_handler.states() == J2KState::NONE {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Marker is not compliant with its position\n",
                );
                return 0i32;
            }
            /* Try to read 2 bytes (the marker size) from stream and copy them into the buffer */
            if opj_stream_read_data(
                p_stream,
                p_j2k.decoder().m_header_data.as_mut_ptr(),
                2 as OPJ_SIZE_T,
                p_manager,
            ) != 2
            {
                event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                return 0i32;
            }
            /* read 2 bytes as the marker size */
            opj_read_bytes(
                p_j2k.decoder().m_header_data.as_ptr(),
                &mut l_marker_size,
                2 as OPJ_UINT32,
            ); /* Subtract the size of the marker ID already read */
            if l_marker_size < 2u32 {
                event_msg!(p_manager, EVT_ERROR, "Invalid marker size\n",);
                return 0i32;
            }
            l_marker_size = (l_marker_size as core::ffi::c_uint).wrapping_sub(2u32) as OPJ_UINT32;
            /* Check if the marker size is compatible with the header data size */
            if l_marker_size > p_j2k.decoder().m_header_data_size {
                let dec = p_j2k.decoder();
                dec.m_header_data.resize(l_marker_size as usize, 0);
                dec.m_header_data_size = l_marker_size;
                if dec.m_header_data.is_empty() && l_marker_size != 0 {
                    event_msg!(p_manager, EVT_ERROR, "Not enough memory to read header\n",);
                    return 0i32;
                }
            }
            /* Try to read the rest of the marker segment from stream and copy them into the buffer */
            if opj_stream_read_data(
                p_stream,
                p_j2k.decoder().m_header_data.as_mut_ptr(),
                l_marker_size as OPJ_SIZE_T,
                p_manager,
            ) != l_marker_size as usize
            {
                event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                return 0i32;
            }
            /* Read the marker segment with the correct marker handler */
            let header_data_ptr = {
                let d = p_j2k.decoder();
                d.m_header_data.as_mut_ptr()
            };
            if l_marker_handler.handler(p_j2k, header_data_ptr, l_marker_size, p_manager) == 0 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Marker handler function failed to read the marker segment\n",
                );
                return 0i32;
            }
            /* Add the marker to the codestream index*/
            if 0i32
                == opj_j2k_add_mhmarker(
                    p_j2k,
                    l_marker_handler,
                    (opj_stream_tell(p_stream) as OPJ_UINT32)
                        .wrapping_sub(l_marker_size)
                        .wrapping_sub(4u32) as OPJ_OFF_T,
                    l_marker_size.wrapping_add(4u32),
                )
            {
                event_msg!(p_manager, EVT_ERROR, "Not enough memory to add mh marker\n",);
                return 0i32;
            }
            /* Try to read 2 bytes (the next marker ID) from stream and copy them into the buffer */
            if opj_stream_read_data(
                p_stream,
                p_j2k.decoder().m_header_data.as_mut_ptr(),
                2 as OPJ_SIZE_T,
                p_manager,
            ) != 2
            {
                event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                return 0i32;
            }
            /* read 2 bytes as the new marker ID */
            l_current_marker = J2KMarker::from_buffer(p_j2k.decoder().m_header_data.as_ptr());
        }
        if l_has_siz == 0i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "required SIZ marker not found in main header\n",
            );
            return 0i32;
        }
        if l_has_cod == 0i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "required COD marker not found in main header\n",
            );
            return 0i32;
        }
        if l_has_qcd == 0i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "required QCD marker not found in main header\n",
            );
            return 0i32;
        }
        if opj_j2k_merge_ppm(&mut p_j2k.m_cp, p_manager) == 0 {
            event_msg!(p_manager, EVT_ERROR, "Failed to merge PPM data\n",);
            return 0i32;
        }
        event_msg!(
            p_manager,
            EVT_INFO,
            "Main header has been correctly decoded.\n",
        );
        /* Position of the last element if the main header */
        let cstr_index = p_j2k.cstr_index_ptr();
        assert!(!cstr_index.is_null());
        (*cstr_index).main_head_end =
            (opj_stream_tell(p_stream) as OPJ_UINT32).wrapping_sub(2u32) as OPJ_OFF_T;
        /* Next step: read a tile-part header */
        p_j2k.decoder().m_state = J2KState::TPHSOT;
        1i32
    }
}

pub(super) fn opj_j2k_need_nb_tile_parts_correction(
    mut p_stream: &mut Stream,
    mut tile_no: OPJ_UINT32,
    mut p_correction_needed: *mut OPJ_BOOL,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_header_data: [OPJ_BYTE; 10] = [0; 10];
        let mut l_stream_pos_backup: OPJ_OFF_T = 0;
        let mut l_current_marker = J2KMarker::UNK(0);
        let mut l_marker_size: OPJ_UINT32 = 0;
        let mut l_tile_no: OPJ_UINT32 = 0;
        let mut l_tot_len: OPJ_UINT32 = 0;
        let mut l_current_part: OPJ_UINT32 = 0;
        let mut l_num_parts: OPJ_UINT32 = 0;
        /* initialize to no correction needed */
        *p_correction_needed = 0i32;
        if opj_stream_has_seek(p_stream) == 0 {
            /* We can't do much in this case, seek is needed */
            return 1i32;
        }
        l_stream_pos_backup = opj_stream_tell(p_stream);
        if l_stream_pos_backup == -(1i32) as i64 {
            /* let's do nothing */
            return 1i32;
        }
        loop {
            /* Try to read 2 bytes (the next marker ID) from stream and copy them into the buffer */
            if opj_stream_read_data(
                p_stream,
                l_header_data.as_mut_ptr(),
                2 as OPJ_SIZE_T,
                p_manager,
            ) != 2
            {
                /* assume all is OK */
                if opj_stream_seek(p_stream, l_stream_pos_backup, p_manager) == 0 {
                    return 0i32;
                }
                return 1i32;
            }
            /* Read 2 bytes from buffer as the new marker ID */
            l_current_marker = J2KMarker::from_buffer(l_header_data.as_mut_ptr());
            if l_current_marker != J2KMarker::SOT {
                /* assume all is OK */
                if opj_stream_seek(p_stream, l_stream_pos_backup, p_manager) == 0 {
                    return 0i32;
                }
                return 1i32;
            }
            /* Try to read 2 bytes (the marker size) from stream and copy them into the buffer */
            if opj_stream_read_data(
                p_stream,
                l_header_data.as_mut_ptr(),
                2 as OPJ_SIZE_T,
                p_manager,
            ) != 2
            {
                event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                return 0i32;
            }
            /* Read 2 bytes from the buffer as the marker size */
            opj_read_bytes(
                l_header_data.as_mut_ptr(),
                &mut l_marker_size,
                2 as OPJ_UINT32,
            );
            /* Check marker size for SOT Marker */
            if l_marker_size != 10u32 {
                event_msg!(p_manager, EVT_ERROR, "Inconsistent marker size\n",);
                return 0i32;
            }
            l_marker_size = (l_marker_size as core::ffi::c_uint).wrapping_sub(2u32) as OPJ_UINT32;
            if opj_stream_read_data(
                p_stream,
                l_header_data.as_mut_ptr(),
                l_marker_size as OPJ_SIZE_T,
                p_manager,
            ) != l_marker_size as usize
            {
                event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                return 0i32;
            }
            if opj_j2k_get_sot_values(
                l_header_data.as_mut_ptr(),
                l_marker_size,
                &mut l_tile_no,
                &mut l_tot_len,
                &mut l_current_part,
                &mut l_num_parts,
                p_manager,
            ) == 0
            {
                return 0i32;
            }
            if l_tile_no == tile_no {
                break;
            }
            if l_tot_len < 14u32 {
                /* last SOT until EOC or invalid Psot value */
                /* assume all is OK */
                if opj_stream_seek(p_stream, l_stream_pos_backup, p_manager) == 0 {
                    return 0i32;
                }
                return 1i32;
            }
            l_tot_len = (l_tot_len as core::ffi::c_uint).wrapping_sub(12u32) as OPJ_UINT32;
            /* look for next SOT marker */
            if opj_stream_skip(p_stream, l_tot_len as OPJ_OFF_T, p_manager)
                != l_tot_len as OPJ_OFF_T
            {
                /* assume all is OK */
                if opj_stream_seek(p_stream, l_stream_pos_backup, p_manager) == 0 {
                    return 0i32;
                }
                return 1i32;
            }
        }
        /* check for correction */
        if l_current_part == l_num_parts {
            *p_correction_needed = 1i32
        }
        if opj_stream_seek(p_stream, l_stream_pos_backup, p_manager) == 0 {
            return 0i32;
        }
        1i32
    }
}

pub(super) fn opj_j2k_update_image_data(
    mut p_tcd: &mut opj_tcd,
    mut p_output_image: &mut opj_image,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut j: OPJ_UINT32 = 0;
        let mut l_width_src: OPJ_UINT32 = 0;
        let mut l_height_src: OPJ_UINT32 = 0;
        let mut l_width_dest: OPJ_UINT32 = 0;
        let mut l_height_dest: OPJ_UINT32 = 0;
        let mut l_offset_x0_src: OPJ_INT32 = 0;
        let mut l_offset_y0_src: OPJ_INT32 = 0;
        let mut l_offset_x1_src: OPJ_INT32 = 0;
        let mut l_offset_y1_src: OPJ_INT32 = 0;
        let mut l_start_offset_src: OPJ_SIZE_T = 0;
        let mut l_start_x_dest: OPJ_UINT32 = 0;
        let mut l_start_y_dest: OPJ_UINT32 = 0;
        let mut l_x0_dest: OPJ_UINT32 = 0;
        let mut l_y0_dest: OPJ_UINT32 = 0;
        let mut l_x1_dest: OPJ_UINT32 = 0;
        let mut l_y1_dest: OPJ_UINT32 = 0;
        let mut l_start_offset_dest: OPJ_SIZE_T = 0;
        let mut l_img_comp_src = std::ptr::null_mut::<opj_image_comp_t>();
        let mut l_img_comp_dest = std::ptr::null_mut::<opj_image_comp_t>();
        let mut l_tilec = std::ptr::null_mut::<opj_tcd_tilecomp_t>();
        let mut l_image_src = std::ptr::null_mut::<opj_image_t>();
        let mut l_dest_ptr = std::ptr::null_mut::<OPJ_INT32>();
        l_tilec = p_tcd.tcd_image.tiles.comps;
        l_image_src = (*p_tcd).image;
        l_img_comp_src = (*l_image_src).comps;
        l_img_comp_dest = (*p_output_image).comps;
        i = 0 as OPJ_UINT32;
        while i < (*l_image_src).numcomps {
            let mut res_x0: OPJ_INT32 = 0;
            let mut res_x1: OPJ_INT32 = 0;
            let mut res_y0: OPJ_INT32 = 0;
            let mut res_y1: OPJ_INT32 = 0;
            let mut src_data_stride: OPJ_UINT32 = 0;
            let mut p_src_data = std::ptr::null::<OPJ_INT32>();
            /* Copy info from decoded comp image to output image */
            (*l_img_comp_dest).resno_decoded = (*l_img_comp_src).resno_decoded;
            if (*p_tcd).whole_tile_decoding != 0 {
                let mut l_res = (*l_tilec)
                    .resolutions
                    .offset((*l_img_comp_src).resno_decoded as isize);
                res_x0 = (*l_res).x0;
                res_y0 = (*l_res).y0;
                res_x1 = (*l_res).x1;
                res_y1 = (*l_res).y1;
                src_data_stride = ((*(*l_tilec)
                    .resolutions
                    .offset((*l_tilec).minimum_num_resolutions.wrapping_sub(1u32) as isize))
                .x1 - (*(*l_tilec)
                    .resolutions
                    .offset((*l_tilec).minimum_num_resolutions.wrapping_sub(1u32) as isize))
                .x0) as OPJ_UINT32;
                p_src_data = (*l_tilec).data
            } else {
                let mut l_res_0 = (*l_tilec)
                    .resolutions
                    .offset((*l_img_comp_src).resno_decoded as isize);
                res_x0 = (*l_res_0).win_x0 as OPJ_INT32;
                res_y0 = (*l_res_0).win_y0 as OPJ_INT32;
                res_x1 = (*l_res_0).win_x1 as OPJ_INT32;
                res_y1 = (*l_res_0).win_y1 as OPJ_INT32;
                src_data_stride = (*l_res_0).win_x1.wrapping_sub((*l_res_0).win_x0);
                p_src_data = (*l_tilec).data_win
            }
            if !p_src_data.is_null() {
                l_width_src = (res_x1 - res_x0) as OPJ_UINT32;
                l_height_src = (res_y1 - res_y0) as OPJ_UINT32;
                /* Current tile component size*/
                /*if (i == 0) {
                fprintf!(stdout, "SRC: l_res_x0=%d, l_res_x1=%d, l_res_y0=%d, l_res_y1=%d\n",
                                res_x0, res_x1, res_y0, res_y1);
                }*/
                /* Border of the current output component*/
                l_x0_dest = opj_uint_ceildivpow2((*l_img_comp_dest).x0, (*l_img_comp_dest).factor); /* can't overflow given that image->x1 is uint32 */
                l_y0_dest = opj_uint_ceildivpow2((*l_img_comp_dest).y0, (*l_img_comp_dest).factor);
                l_x1_dest = l_x0_dest.wrapping_add((*l_img_comp_dest).w);
                l_y1_dest = l_y0_dest.wrapping_add((*l_img_comp_dest).h);
                /*if (i == 0) {
                fprintf!(stdout, "DEST: l_x0_dest=%d, l_x1_dest=%d, l_y0_dest=%d, l_y1_dest=%d (%d)\n",
                                l_x0_dest, l_x1_dest, l_y0_dest, l_y1_dest, l_img_comp_dest->factor );
                }*/
                /*-----*/
                /* Compute the area (l_offset_x0_src, l_offset_y0_src, l_offset_x1_src, l_offset_y1_src)
                 * of the input buffer (decoded tile component) which will be move
                 * in the output buffer. Compute the area of the output buffer (l_start_x_dest,
                 * l_start_y_dest, l_width_dest, l_height_dest)  which will be modified
                 * by this input area.
                 * */

                assert!(res_x0 >= 0i32);
                assert!(res_x1 >= 0i32);
                if l_x0_dest < res_x0 as OPJ_UINT32 {
                    l_start_x_dest = (res_x0 as OPJ_UINT32).wrapping_sub(l_x0_dest);
                    l_offset_x0_src = 0i32;
                    if l_x1_dest >= res_x1 as OPJ_UINT32 {
                        l_width_dest = l_width_src;
                        l_offset_x1_src = 0i32
                    } else {
                        l_width_dest = l_x1_dest.wrapping_sub(res_x0 as OPJ_UINT32);
                        l_offset_x1_src = l_width_src.wrapping_sub(l_width_dest) as OPJ_INT32
                    }
                } else {
                    l_start_x_dest = 0u32;
                    l_offset_x0_src = l_x0_dest as OPJ_INT32 - res_x0;
                    if l_x1_dest >= res_x1 as OPJ_UINT32 {
                        l_width_dest = l_width_src.wrapping_sub(l_offset_x0_src as OPJ_UINT32);
                        l_offset_x1_src = 0i32
                    } else {
                        l_width_dest = (*l_img_comp_dest).w;
                        l_offset_x1_src = res_x1 - l_x1_dest as OPJ_INT32
                    }
                }
                if l_y0_dest < res_y0 as OPJ_UINT32 {
                    l_start_y_dest = (res_y0 as OPJ_UINT32).wrapping_sub(l_y0_dest);
                    l_offset_y0_src = 0i32;
                    if l_y1_dest >= res_y1 as OPJ_UINT32 {
                        l_height_dest = l_height_src;
                        l_offset_y1_src = 0i32
                    } else {
                        l_height_dest = l_y1_dest.wrapping_sub(res_y0 as OPJ_UINT32);
                        l_offset_y1_src = l_height_src.wrapping_sub(l_height_dest) as OPJ_INT32
                    }
                } else {
                    l_start_y_dest = 0u32;
                    l_offset_y0_src = l_y0_dest as OPJ_INT32 - res_y0;
                    if l_y1_dest >= res_y1 as OPJ_UINT32 {
                        l_height_dest = l_height_src.wrapping_sub(l_offset_y0_src as OPJ_UINT32);
                        l_offset_y1_src = 0i32
                    } else {
                        l_height_dest = (*l_img_comp_dest).h;
                        l_offset_y1_src = res_y1 - l_y1_dest as OPJ_INT32
                    }
                }
                if l_offset_x0_src < 0i32
                    || l_offset_y0_src < 0i32
                    || l_offset_x1_src < 0i32
                    || l_offset_y1_src < 0i32
                {
                    return 0i32;
                }
                /* testcase 2977.pdf.asan.67.2198 */
                if (l_width_dest as OPJ_INT32) < 0i32 || (l_height_dest as OPJ_INT32) < 0i32 {
                    return 0i32;
                }
                /*-----*/
                /* Compute the input buffer offset */
                l_start_offset_src = (l_offset_x0_src as OPJ_SIZE_T).wrapping_add(
                    (l_offset_y0_src as OPJ_SIZE_T).wrapping_mul(src_data_stride as OPJ_SIZE_T),
                );
                /* Compute the output buffer offset */
                l_start_offset_dest = (l_start_x_dest as OPJ_SIZE_T).wrapping_add(
                    (l_start_y_dest as OPJ_SIZE_T).wrapping_mul((*l_img_comp_dest).w as OPJ_SIZE_T),
                );
                /* Allocate output component buffer if necessary */
                if !(*l_img_comp_dest).has_data()
                    && l_start_offset_src == 0
                    && l_start_offset_dest == 0
                    && src_data_stride == (*l_img_comp_dest).w
                    && l_width_dest == (*l_img_comp_dest).w
                    && l_height_dest == (*l_img_comp_dest).h
                {
                    /* If the final image matches the tile buffer, then borrow it */
                    /* directly to save a copy */
                    if (*p_tcd).whole_tile_decoding != 0 {
                        (*l_img_comp_dest).set_data_ptr((*l_tilec).data);
                        (*l_tilec).data = std::ptr::null_mut::<OPJ_INT32>();
                    } else {
                        (*l_img_comp_dest).set_data_ptr((*l_tilec).data_win);
                        (*l_tilec).data_win = std::ptr::null_mut::<OPJ_INT32>();
                    }
                } else {
                    if !(*l_img_comp_dest).has_data() {
                        let mut l_width = (*l_img_comp_dest).w as OPJ_SIZE_T;
                        let mut l_height = (*l_img_comp_dest).h as OPJ_SIZE_T;
                        if l_height == 0
                            || l_width > (usize::MAX).wrapping_div(l_height)
                            || l_width.wrapping_mul(l_height)
                                > (usize::MAX).wrapping_div(core::mem::size_of::<OPJ_INT32>())
                        {
                            /* would overflow */
                            return 0i32;
                        }
                        if !(*l_img_comp_dest).alloc_data() {
                            return 0i32;
                        }
                    }
                    /* Move the output buffer to the first place where we will write*/
                    l_dest_ptr = (*l_img_comp_dest).data_mut_ptr().add(l_start_offset_dest);
                    let mut l_src_ptr = p_src_data;
                    l_src_ptr = l_src_ptr.add(l_start_offset_src);
                    j = 0 as OPJ_UINT32;
                    while j < l_height_dest {
                        memcpy(
                            l_dest_ptr as *mut core::ffi::c_void,
                            l_src_ptr as *const core::ffi::c_void,
                            (l_width_dest as usize).wrapping_mul(core::mem::size_of::<OPJ_INT32>()),
                        );
                        l_dest_ptr = l_dest_ptr.offset((*l_img_comp_dest).w as isize);
                        l_src_ptr = l_src_ptr.offset(src_data_stride as isize);
                        j += 1;
                    }
                }
            }
            /* Happens for partial component decoding */
            i = i.wrapping_add(1);
            l_img_comp_dest = l_img_comp_dest.offset(1);
            l_img_comp_src = l_img_comp_src.offset(1);
            l_tilec = l_tilec.offset(1)
        }
        1i32
    }
}

pub(super) fn opj_j2k_update_image_dimensions(
    mut p_image: &mut opj_image,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut it_comp: OPJ_UINT32 = 0;
        let mut l_comp_x1: OPJ_INT32 = 0;
        let mut l_comp_y1: OPJ_INT32 = 0;
        let mut l_img_comp = std::ptr::null_mut::<opj_image_comp_t>();
        l_img_comp = p_image.comps;
        it_comp = 0 as OPJ_UINT32;
        while it_comp < p_image.numcomps {
            let mut l_h: OPJ_INT32 = 0;
            let mut l_w: OPJ_INT32 = 0;
            if p_image.x0 > 2147483647 as OPJ_UINT32
                || p_image.y0 > 2147483647 as OPJ_UINT32
                || p_image.x1 > 2147483647 as OPJ_UINT32
                || p_image.y1 > 2147483647 as OPJ_UINT32
            {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Image coordinates above INT_MAX are not supported\n",
                );
                return 0i32;
            }

            (*l_img_comp).x0 = opj_uint_ceildiv(p_image.x0, (*l_img_comp).dx);
            (*l_img_comp).y0 = opj_uint_ceildiv(p_image.y0, (*l_img_comp).dy);
            l_comp_x1 = opj_int_ceildiv(p_image.x1 as OPJ_INT32, (*l_img_comp).dx as OPJ_INT32);
            l_comp_y1 = opj_int_ceildiv(p_image.y1 as OPJ_INT32, (*l_img_comp).dy as OPJ_INT32);

            l_w = opj_int_ceildivpow2(l_comp_x1, (*l_img_comp).factor as OPJ_INT32)
                - opj_int_ceildivpow2(
                    (*l_img_comp).x0 as OPJ_INT32,
                    (*l_img_comp).factor as OPJ_INT32,
                );
            if l_w < 0i32 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Size x of the decoded component image is incorrect (comp[%d].w=%d).\n",
                    it_comp,
                    l_w,
                );
                return 0i32;
            }
            (*l_img_comp).w = l_w as OPJ_UINT32;
            l_h = opj_int_ceildivpow2(l_comp_y1, (*l_img_comp).factor as OPJ_INT32)
                - opj_int_ceildivpow2(
                    (*l_img_comp).y0 as OPJ_INT32,
                    (*l_img_comp).factor as OPJ_INT32,
                );
            if l_h < 0i32 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Size y of the decoded component image is incorrect (comp[%d].h=%d).\n",
                    it_comp,
                    l_h,
                );
                return 0i32;
            }
            (*l_img_comp).h = l_h as OPJ_UINT32;
            l_img_comp = l_img_comp.offset(1);
            it_comp += 1;
        }
        1i32
    }
}

pub(super) fn opj_j2k_are_all_used_components_decoded(
    mut p_j2k: &mut opj_j2k,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut compno: OPJ_UINT32 = 0;
        let mut decoded_all_used_components = 1i32;
        if p_j2k.decoder().m_numcomps_to_decode != 0 {
            compno = 0 as OPJ_UINT32;
            while compno < p_j2k.decoder().m_numcomps_to_decode {
                let mut dec_compno = p_j2k.decoder().m_comps_indices_to_decode[compno as usize];
                if !(*p_j2k.output_image().comps.offset(dec_compno as isize)).has_data() {
                    event_msg!(
                        p_manager,
                        EVT_WARNING,
                        "Failed to decode component %d\n",
                        dec_compno,
                    );
                    decoded_all_used_components = 0i32
                }
                compno += 1;
            }
        } else {
            compno = 0 as OPJ_UINT32;
            while compno < p_j2k.output_image().numcomps {
                if !(*p_j2k.output_image().comps.offset(compno as isize)).has_data() {
                    event_msg!(
                        p_manager,
                        EVT_WARNING,
                        "Failed to decode component %d\n",
                        compno,
                    );
                    decoded_all_used_components = 0i32
                }
                compno += 1;
            }
        }
        if decoded_all_used_components == 0i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Failed to decode all used components\n",
            );
            return 0i32;
        }
        1i32
    }
}

pub(super) fn opj_j2k_decode_tiles(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut tile_info = TileInfo::default();
        let mut nr_tiles = 0 as OPJ_UINT32;
        /* Particular case for whole single tile decoding */
        /* We can avoid allocating intermediate tile buffers */
        if p_j2k.m_cp.tw == 1u32
            && p_j2k.m_cp.th == 1u32
            && p_j2k.m_cp.tx0 == 0u32
            && p_j2k.m_cp.ty0 == 0u32
            && p_j2k.output_image().x0 == 0u32
            && p_j2k.output_image().y0 == 0u32
            && p_j2k.output_image().x1 == p_j2k.m_cp.tdx
            && p_j2k.output_image().y1 == p_j2k.m_cp.tdy
        {
            let mut i: OPJ_UINT32 = 0;
            if !opj_j2k_read_tile_header(p_j2k, p_stream, &mut tile_info, p_manager) {
                return 0i32;
            }
            if opj_j2k_decode_tile(p_j2k, tile_info.index, None, p_stream, p_manager) == 0 {
                event_msg!(p_manager, EVT_ERROR, "Failed to decode tile 1/1\n",);
                return 0i32;
            }
            /* Transfer TCD data to output image data */
            i = 0 as OPJ_UINT32;
            while i < p_j2k.output_image().numcomps {
                (*p_j2k.output_image().comps.offset(i as isize))
                    .set_data_ptr((*p_j2k.m_tcd.tcd_image.tiles.comps.offset(i as isize)).data);
                (*p_j2k.output_image().comps.offset(i as isize)).resno_decoded =
                    (*(*p_j2k.m_tcd.image).comps.offset(i as isize)).resno_decoded;
                (*p_j2k.m_tcd.tcd_image.tiles.comps.offset(i as isize)).data =
                    std::ptr::null_mut::<OPJ_INT32>();
                i += 1;
            }
            return 1i32;
        }
        loop {
            if p_j2k.m_cp.tw == 1u32
                && p_j2k.m_cp.th == 1u32
                && !p_j2k.m_cp.tcps[0].m_data.is_empty()
            {
                tile_info.index = 0 as OPJ_UINT32;
                p_j2k.m_current_tile_number = 0 as OPJ_UINT32;
                p_j2k.decoder().m_state |= J2KState::DATA
            } else {
                if !opj_j2k_read_tile_header(p_j2k, p_stream, &mut tile_info, p_manager) {
                    return 0i32;
                }
                if !tile_info.go_on {
                    break;
                }
            }
            if opj_j2k_decode_tile(p_j2k, tile_info.index, None, p_stream, p_manager) == 0 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Failed to decode tile %d/%d\n",
                    tile_info.index.wrapping_add(1u32),
                    p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw),
                );
                return 0i32;
            }
            event_msg!(
                p_manager,
                EVT_INFO,
                "Tile %d/%d has been decoded.\n",
                tile_info.index.wrapping_add(1u32),
                p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw),
            );
            // SAFETY: disjoint borrow — m_tcd and m_output_image are independent fields of p_j2k.
            let output_img = p_j2k.m_output_image.as_deref_mut().unwrap() as *mut opj_image;
            if opj_j2k_update_image_data(&mut p_j2k.m_tcd, &mut *output_img) == 0 {
                return 0i32;
            }
            if !(p_j2k.m_cp.tw == 1u32
                && p_j2k.m_cp.th == 1u32
                && !(p_j2k.output_image().x0 == p_j2k.private_image().x0
                    && p_j2k.output_image().y0 == p_j2k.private_image().y0
                    && p_j2k.output_image().x1 == p_j2k.private_image().x1
                    && p_j2k.output_image().y1 == p_j2k.private_image().y1))
            {
                let tcp = &mut p_j2k.m_cp.tcps[tile_info.index as usize];
                tcp.m_data.clear();
                tcp.m_data_size = 0 as OPJ_UINT32;
            }
            event_msg!(
                p_manager,
                EVT_INFO,
                "Image data has been updated with tile %d.\n\n",
                tile_info.index.wrapping_add(1u32),
            );
            if opj_stream_get_number_byte_left(p_stream) == 0i64
                && p_j2k.decoder().m_state == J2KState::NEOC
            {
                break;
            }
            nr_tiles = nr_tiles.wrapping_add(1);
            if nr_tiles == p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw) {
                break;
            }
        }
        if opj_j2k_are_all_used_components_decoded(p_j2k, p_manager) == 0 {
            return 0i32;
        }
        1i32
    }
}

pub(super) fn opj_j2k_setup_decoding(
    _p_j2k: &mut opj_j2k,
    list: &mut opj_j2k_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(opj_j2k_decode_tiles);
    /* DEVELOPER CORNER, add your custom procedures */
    1i32
}

pub(super) fn opj_j2k_decode_one_tile(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut tile_info = TileInfo::default();
        let mut l_nb_tiles: OPJ_UINT32 = 0;
        let mut i: OPJ_UINT32 = 0;
        let cstr_index = p_j2k.cstr_index_ptr();
        if cstr_index.is_null() {
            return 0i32;
        }
        /*Allocate and initialize some elements of codestrem index if not already done*/
        if (*cstr_index).tile_index.is_null()
            && opj_j2k_allocate_tile_element_cstr_index(p_j2k) == 0
        {
            return 0i32;
        }
        /* Move into the codestream to the first SOT used to decode the desired tile */
        let l_tile_no_to_dec = p_j2k.decoder().m_tile_ind_to_dec as OPJ_UINT32;
        if !(*cstr_index).tile_index.is_null() && !(*(*cstr_index).tile_index).tp_index.is_null() {
            if (*(*cstr_index).tile_index.offset(l_tile_no_to_dec as isize)).nb_tps == 0 {
                /* the index for this tile has not been built,
                 *  so move to the last SOT read */
                if opj_stream_seek(
                    p_stream,
                    p_j2k.decoder().m_last_sot_read_pos + 2i64,
                    p_manager,
                ) == 0
                {
                    event_msg!(p_manager, EVT_ERROR, "Problem with seek function\n",);
                    return 0i32;
                }
            } else if opj_stream_seek(
                p_stream,
                (*(*(*cstr_index).tile_index.offset(l_tile_no_to_dec as isize))
                    .tp_index
                    .offset(0))
                .start_pos
                    + 2i64,
                p_manager,
            ) == 0
            {
                event_msg!(p_manager, EVT_ERROR, "Problem with seek function\n",);
                return 0i32;
            }
            /* Special case if we have previously read the EOC marker (if the previous tile getted is the last ) */
            if p_j2k.decoder().m_state == J2KState::EOC {
                p_j2k.decoder().m_state = J2KState::TPHSOT
            }
        }
        /* Reset current tile part number for all tiles, and not only the one */
        /* of interest. */
        /* Not completely sure this is always correct but required for */
        /* ./build/bin/j2k_random_tile_access ./build/tests/tte1.j2k */
        l_nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th);
        i = 0 as OPJ_UINT32;
        while i < l_nb_tiles {
            p_j2k.m_cp.tcps[i as usize].m_current_tile_part_number = -(1i32);
            i += 1;
        }
        loop {
            if !opj_j2k_read_tile_header(p_j2k, p_stream, &mut tile_info, p_manager) {
                return 0i32;
            }
            if !tile_info.go_on {
                break;
            }
            if opj_j2k_decode_tile(p_j2k, tile_info.index, None, p_stream, p_manager) == 0 {
                return 0i32;
            }
            event_msg!(
                p_manager,
                EVT_INFO,
                "Tile %d/%d has been decoded.\n",
                tile_info.index.wrapping_add(1u32),
                p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw),
            );
            // SAFETY: disjoint borrow — m_tcd and m_output_image are independent fields of p_j2k.
            let output_img = p_j2k.m_output_image.as_deref_mut().unwrap() as *mut opj_image;
            if opj_j2k_update_image_data(&mut p_j2k.m_tcd, &mut *output_img) == 0 {
                return 0i32;
            }
            {
                let tcp = &mut p_j2k.m_cp.tcps[tile_info.index as usize];
                tcp.m_data.clear();
                tcp.m_data_size = 0 as OPJ_UINT32;
            }
            event_msg!(
                p_manager,
                EVT_INFO,
                "Image data has been updated with tile %d.\n\n",
                tile_info.index.wrapping_add(1u32),
            );
            if tile_info.index == l_tile_no_to_dec {
                /* move into the codestream to the first SOT (FIXME or not move?)*/
                if opj_stream_seek(p_stream, (*cstr_index).main_head_end + 2i64, p_manager) == 0 {
                    event_msg!(p_manager, EVT_ERROR, "Problem with seek function\n",);
                    return 0i32;
                }
                break;
            } else {
                event_msg!(
                    p_manager,
                    EVT_WARNING,
                    "Tile read, decoded and updated is not the desired one (%d vs %d).\n",
                    tile_info.index.wrapping_add(1u32),
                    l_tile_no_to_dec.wrapping_add(1u32),
                );
            }
        }
        if opj_j2k_are_all_used_components_decoded(p_j2k, p_manager) == 0 {
            return 0i32;
        }
        1i32
    }
}

pub(super) fn opj_j2k_setup_decoding_tile(
    _p_j2k: &mut opj_j2k,
    list: &mut opj_j2k_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(opj_j2k_decode_one_tile);
    /* DEVELOPER CORNER, add your custom procedures */
    1i32
}

pub(super) fn opj_j2k_move_data_from_codec_to_output_image(
    mut p_j2k: &mut opj_j2k,
    mut p_image: &mut opj_image,
) -> OPJ_BOOL {
    unsafe {
        let mut compno: OPJ_UINT32 = 0;
        /* Move data and copy one information from codec to output image*/
        if p_j2k.decoder().m_numcomps_to_decode > 0u32 {
            let mut newcomps: Box<[opj_image_comp_t]> =
                vec![opj_image_comp_t::default(); p_j2k.decoder().m_numcomps_to_decode as usize]
                    .into_boxed_slice();
            compno = 0 as OPJ_UINT32;
            while compno < p_image.numcomps {
                (*p_image.comps.offset(compno as isize)).clear_data();
                compno += 1;
            }
            compno = 0 as OPJ_UINT32;
            while compno < p_j2k.decoder().m_numcomps_to_decode {
                let mut src_compno = p_j2k.decoder().m_comps_indices_to_decode[compno as usize];
                newcomps[compno as usize]
                    .copy_props(&*p_j2k.output_image().comps.offset(src_compno as isize));
                newcomps[compno as usize].resno_decoded =
                    (*p_j2k.output_image().comps.offset(src_compno as isize)).resno_decoded;
                newcomps[compno as usize].set_data_vec(
                    (*p_j2k.output_image().comps.offset(src_compno as isize)).take_data(),
                );
                compno += 1;
            }
            compno = 0 as OPJ_UINT32;
            while compno < p_image.numcomps {
                (*p_j2k.output_image().comps.offset(compno as isize)).clear_data();
                compno += 1;
            }
            let old_numcomps = p_image.numcomps;
            let old_comps = p_image.comps;
            p_image.numcomps = p_j2k.decoder().m_numcomps_to_decode;
            p_image.comps = Box::into_raw(newcomps) as *mut opj_image_comp_t;

            if !old_comps.is_null() {
                let slice = std::ptr::slice_from_raw_parts_mut(
                    old_comps as *mut opj_image_comp_t,
                    old_numcomps as usize,
                );
                drop(Box::<[opj_image_comp_t]>::from_raw(slice));
            }
        } else {
            compno = 0 as OPJ_UINT32;
            while compno < p_image.numcomps {
                (*p_image.comps.offset(compno as isize)).resno_decoded =
                    (*p_j2k.output_image().comps.offset(compno as isize)).resno_decoded;
                let data = (*p_j2k.output_image().comps.offset(compno as isize)).take_data();
                (*p_image.comps.offset(compno as isize)).set_data_vec(data);
                compno += 1;
            }
        }
        1i32
    }
}
