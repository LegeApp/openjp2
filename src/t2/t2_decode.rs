use super::packet_len::*;
use super::t2_types::*;
use crate::coders::bio::*;
use crate::event::*;
use crate::foundation::math::*;
use crate::openjpeg::*;
use crate::pi::PacketCoord;
use crate::pi::PiIterators;
use crate::tcd::*;
use crate::coders::tgt::*;

use alloc::vec::Vec;

extern "C" {
    fn memset(_: *mut core::ffi::c_void, _: core::ffi::c_int, _: usize) -> *mut core::ffi::c_void;
}

pub(crate) fn opj_t2_decode_packets(
    mut tcd: &mut opj_tcd,
    mut p_t2: *mut opj_t2_t,
    mut p_tile_no: OPJ_UINT32,
    mut p_src: *mut OPJ_BYTE,
    mut p_data_read: *mut OPJ_UINT32,
    mut p_max_len: OPJ_UINT32,
    mut _p_cstr_index: *mut opj_codestream_index_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_current_data = p_src;
        let mut l_image = (*p_t2).image;
        let mut l_cp = (*p_t2).cp;
        let mut l_tcp: *mut opj_tcp_t =
            &mut (&mut (*(*p_t2).cp).tcps)[p_tile_no as usize] as *mut opj_tcp_t;
        let mut l_nb_bytes_read: OPJ_UINT32 = 0;
        let mut l_pack_info = std::ptr::null_mut::<opj_packet_info_t>();
        let mut l_img_comp = std::ptr::null_mut::<opj_image_comp_t>();
        /* create a packet iterator */
        let mut pis = match PiIterators::create_decode(l_image, l_cp, p_tile_no, p_manager) {
            Some(p) => p,
            None => return 0i32,
        };
        for pino in 0..=(*l_tcp).numpocs {
            if !pis.progression_is_known(pino) {
                return 0i32;
            }
            let mut first_pass_failed_vec = vec![1i32; (*l_image).numcomps as usize];
            let first_pass_failed = first_pass_failed_vec.as_mut_ptr();
            while let Some(coord) = pis.next_packet(pino) {
                let mut skip_packet = 0i32;
                log::debug!(
          "packet offset=00000166 cmptno={:02} rlvlno={:02} prcno={:03} lyrno={:02}",
          coord.compno,
          coord.resno,
          coord.precno,
          coord.layno,
        );
                if coord.layno >= (*l_tcp).num_layers_to_decode {
                    skip_packet = 1i32
                } else if coord.resno
                    >= (*tcd
                        .tcd_image
                        .tiles
                        .comps
                        .offset(coord.compno as isize))
                    .minimum_num_resolutions
                {
                    skip_packet = 1i32
                } else {
                    let mut bandno: OPJ_UINT32 = 0;
                    let mut tilec: *mut opj_tcd_tilecomp_t = &mut *tcd
                        .tcd_image
                        .tiles
                        .comps
                        .offset(coord.compno as isize)
                        as *mut opj_tcd_tilecomp_t;
                    let mut res: *mut opj_tcd_resolution_t =
                        &mut *(*tilec).resolutions.offset(coord.resno as isize)
                            as *mut opj_tcd_resolution_t;
                    skip_packet = 1i32;
                    bandno = 0 as OPJ_UINT32;
                    while bandno < (*res).numbands {
                        let mut band: *mut opj_tcd_band_t =
                            &mut *(*res).bands.as_mut_ptr().offset(bandno as isize)
                                as *mut opj_tcd_band_t;
                        let mut prec: *mut opj_tcd_precinct_t =
                            &mut *(*band).precincts.offset(coord.precno as isize)
                                as *mut opj_tcd_precinct_t;
                        if opj_tcd_is_subband_area_of_interest(
                            tcd,
                            coord.compno,
                            coord.resno,
                            (*band).bandno,
                            (*prec).x0 as OPJ_UINT32,
                            (*prec).y0 as OPJ_UINT32,
                            (*prec).x1 as OPJ_UINT32,
                            (*prec).y1 as OPJ_UINT32,
                        ) != 0
                        {
                            skip_packet = 0i32;
                            break;
                        } else {
                            bandno += 1;
                        }
                    }
                }
                if skip_packet == 0 {
                    l_nb_bytes_read = 0 as OPJ_UINT32;
                    *first_pass_failed.offset(coord.compno as isize) = 0i32;
                    if opj_t2_decode_packet(
                        p_t2,
                        &mut tcd.tcd_image.tiles,
                        l_tcp,
                        &coord,
                        l_current_data,
                        &mut l_nb_bytes_read,
                        p_max_len,
                        l_pack_info,
                        p_manager,
                    ) == 0
                    {
                        return 0i32;
                    }
                    l_img_comp = &mut *(*l_image).comps.offset(coord.compno as isize)
                        as *mut opj_image_comp_t;
                    (*l_img_comp).resno_decoded =
                        opj_uint_max(coord.resno, (*l_img_comp).resno_decoded)
                } else {
                    l_nb_bytes_read = 0 as OPJ_UINT32;
                    if opj_t2_skip_packet(
                        p_t2,
                        &mut tcd.tcd_image.tiles,
                        l_tcp,
                        &coord,
                        l_current_data,
                        &mut l_nb_bytes_read,
                        p_max_len,
                        l_pack_info,
                        p_manager,
                    ) == 0
                    {
                        return 0i32;
                    }
                }
                if *first_pass_failed.offset(coord.compno as isize) != 0 {
                    l_img_comp = &mut *(*l_image).comps.offset(coord.compno as isize)
                        as *mut opj_image_comp_t;
                    if (*l_img_comp).resno_decoded == 0u32 {
                        (*l_img_comp).resno_decoded = (*tcd
                            .tcd_image
                            .tiles
                            .comps
                            .offset(coord.compno as isize))
                        .minimum_num_resolutions
                        .wrapping_sub(1u32)
                    }
                }
                l_current_data = l_current_data.offset(l_nb_bytes_read as isize);
                p_max_len =
                    (p_max_len as core::ffi::c_uint).wrapping_sub(l_nb_bytes_read) as OPJ_UINT32
            }
        }
        // PiIterators dropped automatically via RAII
        *p_data_read = l_current_data.offset_from(p_src) as OPJ_UINT32;
        1i32
    }
}

fn opj_t2_decode_packet(
    mut p_t2: *mut opj_t2_t,
    mut p_tile: *mut opj_tcd_tile_t,
    mut p_tcp: *mut opj_tcp_t,
    coord: &PacketCoord,
    mut p_src: *mut OPJ_BYTE,
    mut p_data_read: *mut OPJ_UINT32,
    mut p_max_length: OPJ_UINT32,
    mut p_pack_info: *mut opj_packet_info_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_read_data: OPJ_BOOL = 0;
        let mut l_nb_bytes_read = 0 as OPJ_UINT32;
        let mut l_nb_total_bytes_read = 0 as OPJ_UINT32;
        *p_data_read = 0 as OPJ_UINT32;
        if opj_t2_read_packet_header(
            p_t2,
            p_tile,
            p_tcp,
            coord,
            &mut l_read_data,
            p_src,
            &mut l_nb_bytes_read,
            p_max_length,
            p_pack_info,
            p_manager,
        ) == 0
        {
            return 0i32;
        }
        p_src = p_src.offset(l_nb_bytes_read as isize);
        l_nb_total_bytes_read = (l_nb_total_bytes_read as core::ffi::c_uint)
            .wrapping_add(l_nb_bytes_read) as OPJ_UINT32;
        p_max_length =
            (p_max_length as core::ffi::c_uint).wrapping_sub(l_nb_bytes_read) as OPJ_UINT32;
        if l_read_data != 0 {
            l_nb_bytes_read = 0 as OPJ_UINT32;
            if opj_t2_read_packet_data(
                p_t2,
                p_tile,
                coord,
                p_src,
                &mut l_nb_bytes_read,
                p_max_length,
                p_pack_info,
                p_manager,
            ) == 0
            {
                return 0i32;
            }
            l_nb_total_bytes_read = (l_nb_total_bytes_read as core::ffi::c_uint)
                .wrapping_add(l_nb_bytes_read) as OPJ_UINT32
        }
        *p_data_read = l_nb_total_bytes_read;
        1i32
    }
}

fn opj_t2_skip_packet(
    mut p_t2: *mut opj_t2_t,
    mut p_tile: *mut opj_tcd_tile_t,
    mut p_tcp: *mut opj_tcp_t,
    coord: &PacketCoord,
    mut p_src: *mut OPJ_BYTE,
    mut p_data_read: *mut OPJ_UINT32,
    mut p_max_length: OPJ_UINT32,
    mut p_pack_info: *mut opj_packet_info_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_read_data: OPJ_BOOL = 0;
        let mut l_nb_bytes_read = 0 as OPJ_UINT32;
        let mut l_nb_total_bytes_read = 0 as OPJ_UINT32;
        *p_data_read = 0 as OPJ_UINT32;
        if opj_t2_read_packet_header(
            p_t2,
            p_tile,
            p_tcp,
            coord,
            &mut l_read_data,
            p_src,
            &mut l_nb_bytes_read,
            p_max_length,
            p_pack_info,
            p_manager,
        ) == 0
        {
            return 0i32;
        }
        p_src = p_src.offset(l_nb_bytes_read as isize);
        l_nb_total_bytes_read = (l_nb_total_bytes_read as core::ffi::c_uint)
            .wrapping_add(l_nb_bytes_read) as OPJ_UINT32;
        p_max_length =
            (p_max_length as core::ffi::c_uint).wrapping_sub(l_nb_bytes_read) as OPJ_UINT32;
        if l_read_data != 0 {
            l_nb_bytes_read = 0 as OPJ_UINT32;
            if opj_t2_skip_packet_data(
                p_t2,
                p_tile,
                coord,
                &mut l_nb_bytes_read,
                p_max_length,
                p_pack_info,
                p_manager,
            ) == 0
            {
                return 0i32;
            }
            l_nb_total_bytes_read = (l_nb_total_bytes_read as core::ffi::c_uint)
                .wrapping_add(l_nb_bytes_read) as OPJ_UINT32
        }
        *p_data_read = l_nb_total_bytes_read;
        1i32
    }
}

fn opj_t2_read_packet_header(
    mut p_t2: *mut opj_t2_t,
    mut p_tile: *mut opj_tcd_tile_t,
    mut p_tcp: *mut opj_tcp_t,
    coord: &PacketCoord,
    mut p_is_data_present: *mut OPJ_BOOL,
    mut p_src_data: *mut OPJ_BYTE,
    mut p_data_read: *mut OPJ_UINT32,
    mut p_max_length: OPJ_UINT32,
    mut p_pack_info: *mut opj_packet_info_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut bandno: OPJ_UINT32 = 0;
        let mut cblkno: OPJ_UINT32 = 0;
        let mut l_nb_code_blocks: OPJ_UINT32 = 0;
        let mut l_remaining_length: OPJ_UINT32 = 0;
        let mut l_header_length: OPJ_UINT32 = 0;
        let mut l_modified_length_ptr = std::ptr::null_mut::<OPJ_UINT32>();
        let mut l_current_data = p_src_data;
        let mut l_cp = (*p_t2).cp;
        let mut l_bio_storage = opj_bio_t::default();
        let mut l_band = std::ptr::null_mut::<opj_tcd_band_t>();
        let mut l_cblk = std::ptr::null_mut::<opj_tcd_cblk_dec_t>();
        let mut l_res: *mut opj_tcd_resolution_t =
            &mut *(*(*p_tile).comps.offset(coord.compno as isize))
                .resolutions
                .offset(coord.resno as isize) as *mut opj_tcd_resolution_t;
        let mut l_header_data = std::ptr::null_mut::<OPJ_BYTE>();
        let mut l_header_data_start = std::ptr::null_mut::<*mut OPJ_BYTE>();
        let mut l_present: OPJ_UINT32 = 0;
        if coord.layno == 0u32 {
            l_band = (*l_res).bands.as_mut_ptr();
            bandno = 0 as OPJ_UINT32;
            while bandno < (*l_res).numbands {
                if opj_tcd_is_band_empty(l_band) == 0 {
                    let mut l_prc: *mut opj_tcd_precinct_t =
                        &mut *(*l_band).precincts.offset(coord.precno as isize)
                            as *mut opj_tcd_precinct_t;
                    if (coord.precno as usize)
                        >= ((*l_band).precincts_data_size as usize)
                            .wrapping_div(core::mem::size_of::<opj_tcd_precinct_t>())
                    {
                        event_msg!(p_manager, EVT_ERROR, "Invalid precinct\n",);
                        return 0i32;
                    }
                    opj_tgt_reset((*l_prc).incltree);
                    opj_tgt_reset((*l_prc).imsbtree);
                    l_cblk = (*l_prc).cblks.dec;
                    l_nb_code_blocks = (*l_prc).cw.wrapping_mul((*l_prc).ch);
                    cblkno = 0 as OPJ_UINT32;
                    while cblkno < l_nb_code_blocks {
                        (*l_cblk).numsegs = 0 as OPJ_UINT32;
                        (*l_cblk).real_num_segs = 0 as OPJ_UINT32;
                        l_cblk = l_cblk.offset(1);
                        cblkno += 1;
                    }
                }
                l_band = l_band.offset(1);
                bandno += 1;
            }
        }

        /* SOP markers */
        if (*p_tcp).csty & 0x2u32 != 0 {
            if p_max_length < 6u32 {
                event_msg!(
                    p_manager,
                    EVT_WARNING,
                    "Not enough space for expected SOP marker\n",
                );
            } else if *l_current_data as core::ffi::c_int != 0xffi32
                || *l_current_data.offset(1) as core::ffi::c_int != 0x91i32
            {
                event_msg!(p_manager, EVT_WARNING, "Expected SOP marker\n",);
            } else {
                l_current_data = l_current_data.offset(6)
            }
        }

        if (*l_cp).ppm {
            l_header_data_start = &mut (*l_cp).ppm_data;
            l_header_data = *l_header_data_start;
            l_modified_length_ptr = &mut (*l_cp).ppm_len
        } else if (*p_tcp).ppt {
            l_header_data_start = &mut (*p_tcp).ppt_data;
            l_header_data = *l_header_data_start;
            l_modified_length_ptr = &mut (*p_tcp).ppt_len
        } else {
            l_header_data_start = &mut l_current_data;
            l_header_data = *l_header_data_start;
            l_remaining_length = p_src_data
                .offset(p_max_length as isize)
                .offset_from(l_header_data) as OPJ_UINT32;
            l_modified_length_ptr = &mut l_remaining_length
        }

        l_bio_storage.init_dec(l_header_data, *l_modified_length_ptr);

        l_present = l_bio_storage.read(1);
        log::debug!("present={}", l_present);
        if l_present == 0 {
            l_bio_storage.inalign();
            l_header_data = l_header_data.offset(l_bio_storage.numbytes());
            /* EPH markers */
            if (*p_tcp).csty & 0x4u32 != 0 {
                if (*l_modified_length_ptr)
                    .wrapping_sub(l_header_data.offset_from(*l_header_data_start) as OPJ_UINT32)
                    < 2u32
                {
                    event_msg!(
                        p_manager,
                        EVT_WARNING,
                        "Not enough space for expected EPH marker\n",
                    );
                } else if *l_header_data as core::ffi::c_int != 0xffi32
                    || *l_header_data.offset(1) as core::ffi::c_int != 0x92i32
                {
                    event_msg!(p_manager, EVT_WARNING, "Expected EPH marker\n",);
                } else {
                    l_header_data = l_header_data.offset(2)
                }
            }
            l_header_length = l_header_data.offset_from(*l_header_data_start) as OPJ_UINT32;
            *l_modified_length_ptr = (*l_modified_length_ptr as core::ffi::c_uint)
                .wrapping_sub(l_header_length) as OPJ_UINT32;
            *l_header_data_start = (*l_header_data_start).offset(l_header_length as isize);
            if !p_pack_info.is_null() {
                (*p_pack_info).end_ph_pos = l_current_data.offset_from(p_src_data) as OPJ_OFF_T
            }
            *p_is_data_present = 0i32;
            *p_data_read = l_current_data.offset_from(p_src_data) as OPJ_UINT32;
            return 1i32;
        }

        l_band = (*l_res).bands.as_mut_ptr();
        bandno = 0 as OPJ_UINT32;
        while bandno < (*l_res).numbands {
            let mut l_prc_0: *mut opj_tcd_precinct_t =
                &mut *(*l_band).precincts.offset(coord.precno as isize)
                    as *mut opj_tcd_precinct_t;
            if opj_tcd_is_band_empty(l_band) == 0 {
                l_nb_code_blocks = (*l_prc_0).cw.wrapping_mul((*l_prc_0).ch);
                l_cblk = (*l_prc_0).cblks.dec;
                cblkno = 0 as OPJ_UINT32;
                while cblkno < l_nb_code_blocks {
                    let mut l_included: OPJ_UINT32 = 0;
                    let mut l_increment: OPJ_UINT32 = 0;
                    let mut l_segno: OPJ_UINT32 = 0;
                    let mut n: OPJ_INT32 = 0;

                    if (*l_cblk).numsegs == 0 {
                        l_included = opj_tgt_decode(
                            &mut l_bio_storage,
                            (*l_prc_0).incltree,
                            cblkno,
                            coord.layno.wrapping_add(1u32) as OPJ_INT32,
                        )
                    } else {
                        l_included = l_bio_storage.read(1)
                    }

                    if l_included == 0 {
                        (*l_cblk).numnewpasses = 0 as OPJ_UINT32;
                        l_cblk = l_cblk.offset(1);
                        log::debug!("included={}", l_included);
                    } else {
                        if (*l_cblk).numsegs == 0 {
                            let mut i = 0 as OPJ_UINT32;
                            while opj_tgt_decode(
                                &mut l_bio_storage,
                                (*l_prc_0).imsbtree,
                                cblkno,
                                i as OPJ_INT32,
                            ) == 0
                            {
                                i += 1;
                            }
                            (*l_cblk).Mb = (*l_band).numbps as OPJ_UINT32;
                            if (*l_band).numbps as u32 + 1 < i {
                                (*l_cblk).numbps = ((*l_band).numbps + 1 - i as i32) as u32;
                            } else {
                                (*l_cblk).numbps = (*l_band).numbps as u32 + 1 - i;
                            }
                            (*l_cblk).numlenbits = 3 as OPJ_UINT32
                        }
                        (*l_cblk).numnewpasses = opj_t2_getnumpasses(&mut l_bio_storage);
                        l_increment = opj_t2_getcommacode(&mut l_bio_storage);
                        (*l_cblk).numlenbits = ((*l_cblk).numlenbits as core::ffi::c_uint)
                            .wrapping_add(l_increment)
                            as OPJ_UINT32;
                        l_segno = 0 as OPJ_UINT32;
                        if (*l_cblk).numsegs == 0 {
                            if opj_t2_init_seg(
                                l_cblk,
                                l_segno,
                                (&(*p_tcp).tccps)[coord.compno as usize].cblksty,
                                1 as OPJ_UINT32,
                            ) == 0
                            {
                                return 0i32;
                            }
                        } else {
                            l_segno = (*l_cblk).numsegs.wrapping_sub(1u32);
                            if (*(*l_cblk).segs.offset(l_segno as isize)).numpasses
                                == (*(*l_cblk).segs.offset(l_segno as isize)).maxpasses
                            {
                                l_segno = l_segno.wrapping_add(1);
                                if opj_t2_init_seg(
                                    l_cblk,
                                    l_segno,
                                    (&(*p_tcp).tccps)[coord.compno as usize].cblksty,
                                    0 as OPJ_UINT32,
                                ) == 0
                                {
                                    return 0i32;
                                }
                            }
                        }
                        n = (*l_cblk).numnewpasses as OPJ_INT32;
                        if (&(*p_tcp).tccps)[coord.compno as usize].cblksty & 0x40u32 != 0u32 {
                            loop {
                                let mut bit_number: OPJ_UINT32 = 0;
                                (*(*l_cblk).segs.offset(l_segno as isize)).numnewpasses =
                                    if l_segno == 0u32 {
                                        1u32
                                    } else {
                                        n as OPJ_UINT32
                                    };
                                bit_number = (*l_cblk).numlenbits.wrapping_add(opj_uint_floorlog2(
                                    (*(*l_cblk).segs.offset(l_segno as isize)).numnewpasses,
                                ));
                                if bit_number > 32u32 {
                                    event_msg!(
                                        p_manager,
                                        EVT_ERROR,
                                        "Invalid bit number %d in opj_t2_read_packet_header()\n",
                                        bit_number,
                                    );
                                    return 0i32;
                                }
                                (*(*l_cblk).segs.offset(l_segno as isize)).newlen =
                                    l_bio_storage.read(bit_number);
                                log::debug!(
                                    "included={} numnewpasses={} increment={} len={}",
                                    l_included,
                                    (*(*l_cblk).segs.offset(l_segno as isize)).numnewpasses,
                                    l_increment,
                                    (*(*l_cblk).segs.offset(l_segno as isize)).newlen,
                                );
                                n -= (*(*l_cblk).segs.offset(l_segno as isize)).numnewpasses
                                    as OPJ_INT32;
                                if n > 0i32 {
                                    l_segno = l_segno.wrapping_add(1);
                                    if opj_t2_init_seg(
                                        l_cblk,
                                        l_segno,
                                        (&(*p_tcp).tccps)[coord.compno as usize].cblksty,
                                        0 as OPJ_UINT32,
                                    ) == 0
                                    {
                                        return 0i32;
                                    }
                                }
                                if n <= 0i32 {
                                    break;
                                }
                            }
                        } else {
                            loop {
                                let mut bit_number_0: OPJ_UINT32 = 0;
                                (*(*l_cblk).segs.offset(l_segno as isize)).numnewpasses =
                                    opj_int_min(
                                        (*(*l_cblk).segs.offset(l_segno as isize))
                                            .maxpasses
                                            .wrapping_sub(
                                                (*(*l_cblk).segs.offset(l_segno as isize))
                                                    .numpasses,
                                            ) as OPJ_INT32,
                                        n,
                                    ) as OPJ_UINT32;
                                bit_number_0 =
                                    (*l_cblk).numlenbits.wrapping_add(opj_uint_floorlog2(
                                        (*(*l_cblk).segs.offset(l_segno as isize)).numnewpasses,
                                    ));
                                if bit_number_0 > 32u32 {
                                    event_msg!(
                                        p_manager,
                                        EVT_ERROR,
                                        "Invalid bit number %d in opj_t2_read_packet_header()\n",
                                        bit_number_0,
                                    );
                                    return 0i32;
                                }
                                (*(*l_cblk).segs.offset(l_segno as isize)).newlen =
                                    l_bio_storage.read(bit_number_0);
                                log::debug!(
                                    "included={} numnewpasses={} increment={} len={}",
                                    l_included,
                                    (*(*l_cblk).segs.offset(l_segno as isize)).numnewpasses,
                                    l_increment,
                                    (*(*l_cblk).segs.offset(l_segno as isize)).newlen,
                                );
                                n -= (*(*l_cblk).segs.offset(l_segno as isize)).numnewpasses
                                    as OPJ_INT32;
                                if n > 0i32 {
                                    l_segno = l_segno.wrapping_add(1);
                                    if opj_t2_init_seg(
                                        l_cblk,
                                        l_segno,
                                        (&(*p_tcp).tccps)[coord.compno as usize].cblksty,
                                        0 as OPJ_UINT32,
                                    ) == 0
                                    {
                                        return 0i32;
                                    }
                                }
                                if n <= 0i32 {
                                    break;
                                }
                            }
                        }
                        l_cblk = l_cblk.offset(1)
                    }
                    cblkno += 1;
                }
            }
            bandno = bandno.wrapping_add(1);
            l_band = l_band.offset(1)
        }
        if !l_bio_storage.inalign() {
            return 0i32;
        }
        l_header_data = l_header_data.offset(l_bio_storage.numbytes());
        /* EPH markers */
        if (*p_tcp).csty & 0x4u32 != 0 {
            if (*l_modified_length_ptr)
                .wrapping_sub(l_header_data.offset_from(*l_header_data_start) as OPJ_UINT32)
                < 2u32
            {
                event_msg!(
                    p_manager,
                    EVT_WARNING,
                    "Not enough space for expected EPH marker\n",
                );
            } else if *l_header_data as core::ffi::c_int != 0xffi32
                || *l_header_data.offset(1) as core::ffi::c_int != 0x92i32
            {
                event_msg!(p_manager, EVT_WARNING, "Expected EPH marker\n",);
            } else {
                l_header_data = l_header_data.offset(2)
            }
        }
        l_header_length = l_header_data.offset_from(*l_header_data_start) as OPJ_UINT32;
        log::debug!("hdrlen={}", l_header_length);
        log::debug!("packet body");
        *l_modified_length_ptr = (*l_modified_length_ptr as core::ffi::c_uint)
            .wrapping_sub(l_header_length) as OPJ_UINT32;
        *l_header_data_start = (*l_header_data_start).offset(l_header_length as isize);
        if !p_pack_info.is_null() {
            (*p_pack_info).end_ph_pos = l_current_data.offset_from(p_src_data) as OPJ_OFF_T
        }
        *p_is_data_present = 1i32;
        *p_data_read = l_current_data.offset_from(p_src_data) as OPJ_UINT32;
        1i32
    }
}

fn opj_t2_read_packet_data(
    mut p_t2: *mut opj_t2_t,
    mut p_tile: *mut opj_tcd_tile_t,
    coord: &PacketCoord,
    mut p_src_data: *mut OPJ_BYTE,
    mut p_data_read: *mut OPJ_UINT32,
    mut p_max_length: OPJ_UINT32,
    mut _pack_info: *mut opj_packet_info_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut bandno: OPJ_UINT32 = 0;
        let mut cblkno: OPJ_UINT32 = 0;
        let mut l_nb_code_blocks: OPJ_UINT32 = 0;
        let mut l_current_data = p_src_data;
        let mut l_band = std::ptr::null_mut::<opj_tcd_band_t>();
        let mut l_cblk = std::ptr::null_mut::<opj_tcd_cblk_dec_t>();
        let mut l_res: *mut opj_tcd_resolution_t =
            &mut *(*(*p_tile).comps.offset(coord.compno as isize))
                .resolutions
                .offset(coord.resno as isize) as *mut opj_tcd_resolution_t;
        let mut partial_buffer = 0i32;
        l_band = (*l_res).bands.as_mut_ptr();
        bandno = 0 as OPJ_UINT32;
        while bandno < (*l_res).numbands {
            let mut l_prc: *mut opj_tcd_precinct_t =
                &mut *(*l_band).precincts.offset(coord.precno as isize)
                    as *mut opj_tcd_precinct_t;
            if (*l_band).x1 - (*l_band).x0 == 0i32 || (*l_band).y1 - (*l_band).y0 == 0i32 {
                l_band = l_band.offset(1)
            } else {
                l_nb_code_blocks = (*l_prc).cw.wrapping_mul((*l_prc).ch);
                l_cblk = (*l_prc).cblks.dec;
                cblkno = 0 as OPJ_UINT32;
                while cblkno < l_nb_code_blocks {
                    let mut l_seg = std::ptr::null_mut::<opj_tcd_seg_t>();
                    if partial_buffer != 0 {
                        (*l_cblk).numchunks = 0 as OPJ_UINT32
                    }
                    if (*l_cblk).numnewpasses == 0 {
                        l_cblk = l_cblk.offset(1)
                    } else {
                        if (*l_cblk).numsegs == 0 {
                            l_seg = (*l_cblk).segs;
                            (*l_cblk).numsegs = (*l_cblk).numsegs.wrapping_add(1)
                        } else {
                            l_seg = &mut *(*l_cblk)
                                .segs
                                .offset((*l_cblk).numsegs.wrapping_sub(1u32) as isize)
                                as *mut opj_tcd_seg_t;
                            if (*l_seg).numpasses == (*l_seg).maxpasses {
                                l_seg = l_seg.offset(1);
                                (*l_cblk).numsegs = (*l_cblk).numsegs.wrapping_add(1)
                            }
                        }
                        loop {
                            if (l_current_data as OPJ_SIZE_T)
                                .wrapping_add((*l_seg).newlen as OPJ_SIZE_T)
                                < l_current_data as OPJ_SIZE_T
                                || l_current_data.offset((*l_seg).newlen as isize)
                                    > p_src_data.offset(p_max_length as isize)
                                || partial_buffer != 0
                            {
                                if (*(*p_t2).cp).strict != 0 {
                                    event_msg!(p_manager, EVT_ERROR,
                                                "read: segment too long (%d) with max (%d) for codeblock %d (p=%d, b=%d, r=%d, c=%d)\n",
                                                (*l_seg).newlen, p_max_length,
                                                cblkno, coord.precno, bandno,
                                                coord.resno, coord.compno);
                                    return 0i32;
                                } else {
                                    event_msg!(p_manager, EVT_WARNING,
                                                "read: segment too long (%d) with max (%d) for codeblock %d (p=%d, b=%d, r=%d, c=%d)\n",
                                                (*l_seg).newlen, p_max_length,
                                                cblkno, coord.precno, bandno,
                                                coord.resno, coord.compno);
                                    partial_buffer = 1i32;
                                    (*l_cblk).numchunks = 0 as OPJ_UINT32;
                                    (*l_seg).numpasses = ((*l_seg).numpasses as core::ffi::c_uint)
                                        .wrapping_add((*l_seg).numnewpasses)
                                        as OPJ_UINT32;
                                    (*l_cblk).numnewpasses = ((*l_cblk).numnewpasses
                                        as core::ffi::c_uint)
                                        .wrapping_sub((*l_seg).numnewpasses)
                                        as OPJ_UINT32;
                                    if (*l_cblk).numnewpasses > 0u32 {
                                        l_seg = l_seg.offset(1);
                                        (*l_cblk).numsegs = (*l_cblk).numsegs.wrapping_add(1);
                                        break;
                                    }
                                }
                            } else {
                                if (*l_cblk).numchunks == (*l_cblk).numchunksalloc {
                                    let new_cap = (*l_cblk)
                                        .numchunksalloc
                                        .wrapping_mul(2u32)
                                        .wrapping_add(1u32) as usize;
                                    let mut v = if (*l_cblk).chunks.is_null() {
                                        (0..new_cap)
                                            .map(|_| {
                                                core::mem::zeroed::<opj_tcd_seg_data_chunk_t>()
                                            })
                                            .collect::<Vec<_>>()
                                    } else {
                                        let old_cap = (*l_cblk).numchunksalloc as usize;
                                        let mut v = Vec::from_raw_parts(
                                            (*l_cblk).chunks,
                                            old_cap,
                                            old_cap,
                                        );
                                        v.resize(new_cap, core::mem::zeroed());
                                        v
                                    };
                                    v.shrink_to_fit();
                                    let n = v.len();
                                    debug_assert_eq!(n, v.capacity());
                                    let ptr = v.as_mut_ptr();
                                    core::mem::forget(v);
                                    (*l_cblk).chunks = ptr;
                                    (*l_cblk).numchunksalloc = n as u32;
                                }
                                let fresh0 =
                                    &mut (*(*l_cblk).chunks.offset((*l_cblk).numchunks as isize))
                                        .data;
                                *fresh0 = l_current_data;
                                (*(*l_cblk).chunks.offset((*l_cblk).numchunks as isize)).len =
                                    (*l_seg).newlen;
                                (*l_cblk).numchunks = (*l_cblk).numchunks.wrapping_add(1);
                                l_current_data = l_current_data.offset((*l_seg).newlen as isize);
                                (*l_seg).len = ((*l_seg).len as core::ffi::c_uint)
                                    .wrapping_add((*l_seg).newlen)
                                    as OPJ_UINT32;
                                (*l_seg).numpasses = ((*l_seg).numpasses as core::ffi::c_uint)
                                    .wrapping_add((*l_seg).numnewpasses)
                                    as OPJ_UINT32;
                                (*l_cblk).numnewpasses = ((*l_cblk).numnewpasses
                                    as core::ffi::c_uint)
                                    .wrapping_sub((*l_seg).numnewpasses)
                                    as OPJ_UINT32;
                                (*l_seg).real_num_passes = (*l_seg).numpasses;
                                if (*l_cblk).numnewpasses > 0u32 {
                                    l_seg = l_seg.offset(1);
                                    (*l_cblk).numsegs = (*l_cblk).numsegs.wrapping_add(1)
                                }
                            }
                            if (*l_cblk).numnewpasses <= 0u32 {
                                break;
                            }
                        }
                        (*l_cblk).real_num_segs = (*l_cblk).numsegs;
                        l_cblk = l_cblk.offset(1)
                    }
                    cblkno += 1;
                }
                l_band = l_band.offset(1)
            }
            bandno += 1;
        }
        if partial_buffer != 0 {
            *p_data_read = p_max_length
        } else {
            *p_data_read = l_current_data.offset_from(p_src_data) as OPJ_UINT32
        }
        1i32
    }
}

fn opj_t2_skip_packet_data(
    mut p_t2: *mut opj_t2_t,
    mut p_tile: *mut opj_tcd_tile_t,
    coord: &PacketCoord,
    mut p_data_read: *mut OPJ_UINT32,
    mut p_max_length: OPJ_UINT32,
    mut _pack_info: *mut opj_packet_info_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut bandno: OPJ_UINT32 = 0;
        let mut cblkno: OPJ_UINT32 = 0;
        let mut l_nb_code_blocks: OPJ_UINT32 = 0;
        let mut l_band = std::ptr::null_mut::<opj_tcd_band_t>();
        let mut l_cblk = std::ptr::null_mut::<opj_tcd_cblk_dec_t>();
        let mut l_res: *mut opj_tcd_resolution_t =
            &mut *(*(*p_tile).comps.offset(coord.compno as isize))
                .resolutions
                .offset(coord.resno as isize) as *mut opj_tcd_resolution_t;
        *p_data_read = 0 as OPJ_UINT32;
        l_band = (*l_res).bands.as_mut_ptr();
        bandno = 0 as OPJ_UINT32;
        while bandno < (*l_res).numbands {
            let mut l_prc: *mut opj_tcd_precinct_t =
                &mut *(*l_band).precincts.offset(coord.precno as isize)
                    as *mut opj_tcd_precinct_t;
            if (*l_band).x1 - (*l_band).x0 == 0i32 || (*l_band).y1 - (*l_band).y0 == 0i32 {
                l_band = l_band.offset(1)
            } else {
                l_nb_code_blocks = (*l_prc).cw.wrapping_mul((*l_prc).ch);
                l_cblk = (*l_prc).cblks.dec;
                cblkno = 0 as OPJ_UINT32;
                while cblkno < l_nb_code_blocks {
                    let mut l_seg = std::ptr::null_mut::<opj_tcd_seg_t>();
                    if (*l_cblk).numnewpasses == 0 {
                        l_cblk = l_cblk.offset(1)
                    } else {
                        if (*l_cblk).numsegs == 0 {
                            l_seg = (*l_cblk).segs;
                            (*l_cblk).numsegs = (*l_cblk).numsegs.wrapping_add(1)
                        } else {
                            l_seg = &mut *(*l_cblk)
                                .segs
                                .offset((*l_cblk).numsegs.wrapping_sub(1u32) as isize)
                                as *mut opj_tcd_seg_t;
                            if (*l_seg).numpasses == (*l_seg).maxpasses {
                                l_seg = l_seg.offset(1);
                                (*l_cblk).numsegs = (*l_cblk).numsegs.wrapping_add(1)
                            }
                        }
                        loop {
                            if (*p_data_read).wrapping_add((*l_seg).newlen) < *p_data_read
                                || (*p_data_read).wrapping_add((*l_seg).newlen) > p_max_length
                            {
                                if (*(*p_t2).cp).strict != 0 {
                                    event_msg!(p_manager, EVT_ERROR,
                                                "skip: segment too long (%d) with max (%d) for codeblock %d (p=%d, b=%d, r=%d, c=%d)\n",
                                                (*l_seg).newlen, p_max_length,
                                                cblkno, coord.precno, bandno,
                                                coord.resno, coord.compno);
                                    return 0i32;
                                } else {
                                    event_msg!(p_manager, EVT_WARNING,
                                                "skip: segment too long (%d) with max (%d) for codeblock %d (p=%d, b=%d, r=%d, c=%d)\n",
                                                (*l_seg).newlen, p_max_length,
                                                cblkno, coord.precno, bandno,
                                                coord.resno, coord.compno);
                                    return 1i32;
                                }
                            }
                            log::debug!(
                                "p_data_read ({}) newlen ({})",
                                *p_data_read,
                                (*l_seg).newlen
                            );
                            *p_data_read = (*p_data_read as core::ffi::c_uint)
                                .wrapping_add((*l_seg).newlen)
                                as OPJ_UINT32;
                            (*l_seg).numpasses = ((*l_seg).numpasses as core::ffi::c_uint)
                                .wrapping_add((*l_seg).numnewpasses)
                                as OPJ_UINT32
                                as OPJ_UINT32;
                            (*l_cblk).numnewpasses = ((*l_cblk).numnewpasses as core::ffi::c_uint)
                                .wrapping_sub((*l_seg).numnewpasses)
                                as OPJ_UINT32;
                            if (*l_cblk).numnewpasses > 0u32 {
                                l_seg = l_seg.offset(1);
                                (*l_cblk).numsegs = (*l_cblk).numsegs.wrapping_add(1)
                            }
                            if (*l_cblk).numnewpasses <= 0u32 {
                                break;
                            }
                        }
                        l_cblk = l_cblk.offset(1)
                    }
                    cblkno += 1;
                }
                l_band = l_band.offset(1)
            }
            bandno += 1;
        }
        1i32
    }
}

fn opj_t2_init_seg(
    mut cblk: *mut opj_tcd_cblk_dec_t,
    mut index: OPJ_UINT32,
    mut cblksty: OPJ_UINT32,
    mut first: OPJ_UINT32,
) -> OPJ_BOOL {
    unsafe {
        let mut seg = std::ptr::null_mut::<opj_tcd_seg_t>();
        let mut l_nb_segs = index.wrapping_add(1u32);
        if l_nb_segs > (*cblk).m_current_max_segs {
            let new_max = (*cblk).m_current_max_segs.wrapping_add(10u32);
            let new_cap = new_max as usize;
            let old_cap = (*cblk).m_current_max_segs as usize;
            let mut v = if (*cblk).segs.is_null() || old_cap == 0 {
                (0..new_cap)
                    .map(|_| core::mem::zeroed::<opj_tcd_seg_t>())
                    .collect::<Vec<_>>()
            } else {
                let mut v = Vec::from_raw_parts((*cblk).segs, old_cap, old_cap);
                v.resize(new_cap, core::mem::zeroed());
                v
            };
            v.shrink_to_fit();
            let n = v.len();
            debug_assert_eq!(n, v.capacity());
            let ptr = v.as_mut_ptr();
            core::mem::forget(v);
            (*cblk).segs = ptr;
            (*cblk).m_current_max_segs = n as u32;
        }
        seg = &mut *(*cblk).segs.offset(index as isize) as *mut opj_tcd_seg_t;
        opj_tcd_reinit_segment(seg);
        if cblksty & 0x4u32 != 0 {
            (*seg).maxpasses = 1 as OPJ_UINT32
        } else if cblksty & 0x1u32 != 0 {
            if first != 0 {
                (*seg).maxpasses = 10 as OPJ_UINT32
            } else {
                (*seg).maxpasses =
                    if (*seg.offset(-1)).maxpasses == 1u32 || (*seg.offset(-1)).maxpasses == 10u32 {
                        2i32
                    } else {
                        1i32
                    } as OPJ_UINT32
            }
        } else {
            (*seg).maxpasses = 109 as OPJ_UINT32
        }
        1i32
    }
}
