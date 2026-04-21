use super::packet_len::*;
use super::t2_types::*;
use crate::coders::bio::BioWriter;
use crate::coders::tgt::*;
use crate::event::*;
use crate::foundation::math::*;
use crate::openjpeg::*;
use crate::pi::{
    opj_get_encoding_packet_count, PacketCoord, PiIterators, FINAL_PASS, J2K_T2_MODE, THRESH_CALC,
};
use crate::tcd::*;

extern "C" {
    fn memcpy(
        _: *mut core::ffi::c_void,
        _: *const core::ffi::c_void,
        _: usize,
    ) -> *mut core::ffi::c_void;
}

pub(crate) fn opj_t2_encode_packets(
    mut p_t2: *mut opj_t2_t,
    mut p_tile_no: OPJ_UINT32,
    mut p_tile: *mut opj_tcd_tile_t,
    mut p_maxlayers: OPJ_UINT32,
    mut p_dest: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut p_max_len: OPJ_UINT32,
    mut cstr_info: *mut opj_codestream_info_t,
    mut p_marker_info: *mut opj_tcd_marker_info_t,
    mut p_tp_num: OPJ_UINT32,
    mut p_tp_pos: OPJ_INT32,
    mut p_pino: OPJ_UINT32,
    mut p_t2_mode: J2K_T2_MODE,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_current_data = p_dest; /* t2_mode == FINAL_PASS  */
        let mut l_nb_bytes = 0 as OPJ_UINT32;
        let mut l_image = (*p_t2).image;
        let mut l_cp = (*p_t2).cp;
        let mut l_tcp: *mut opj_tcp_t =
            &mut (&mut (*l_cp).tcps)[p_tile_no as usize] as *mut opj_tcp_t;
        let pocno = if (*l_cp).rsiz as core::ffi::c_int == 0x4i32 {
            2u32
        } else {
            1u32
        };
        let l_max_comp = if (*l_cp).m_specific_param.enc().m_max_comp_size > 0u32 {
            (*l_image).numcomps
        } else {
            1u32
        };
        let mut pis =
            match PiIterators::initialise_encode(l_image, l_cp, p_tile_no, p_t2_mode, p_manager) {
                Some(p) => p,
                None => return 0i32,
            };
        *p_data_written = 0 as OPJ_UINT32;
        if p_t2_mode as core::ffi::c_uint == THRESH_CALC as core::ffi::c_uint {
            /* Calculating threshold */
            for compno in 0..l_max_comp {
                let mut l_comp_len = 0 as OPJ_UINT32;
                for poc in 0..pocno {
                    pis.setup_encode(l_cp, p_tile_no, poc, compno, p_tp_pos, p_t2_mode);
                    if !pis.progression_is_known(poc) {
                        return 0i32;
                    }
                    while let Some(coord) = pis.next_packet(poc) {
                        if coord.layno < p_maxlayers {
                            l_nb_bytes = 0 as OPJ_UINT32;
                            if opj_t2_encode_packet(
                                p_tile_no,
                                p_tile,
                                l_tcp,
                                &coord,
                                l_current_data,
                                &mut l_nb_bytes,
                                p_max_len,
                                cstr_info,
                                p_t2_mode,
                                p_manager,
                            ) == 0
                            {
                                return 0i32;
                            }
                            l_comp_len = l_comp_len.wrapping_add(l_nb_bytes);
                            l_current_data = l_current_data.offset(l_nb_bytes as isize);
                            p_max_len = p_max_len.wrapping_sub(l_nb_bytes);
                            *p_data_written = (*p_data_written).wrapping_add(l_nb_bytes);
                        }
                    }
                    if (*l_cp).m_specific_param.enc().m_max_comp_size != 0
                        && l_comp_len > (*l_cp).m_specific_param.enc().m_max_comp_size
                    {
                        return 0i32;
                    }
                }
            }
        } else {
            pis.setup_encode(l_cp, p_tile_no, p_pino, p_tp_num, p_tp_pos, p_t2_mode);
            if !pis.progression_is_known(p_pino) {
                return 0i32;
            }
            if !p_marker_info.is_null() && (*p_marker_info).need_PLT != 0 {
                assert!((*p_marker_info).packet_count == 0u32);
                assert!((*p_marker_info).packet_sizes.is_empty());
                let packet_count = opj_get_encoding_packet_count(l_image, l_cp, p_tile_no) as usize;
                (*p_marker_info).packet_sizes = vec![0; packet_count];
            }
            while let Some(coord) = pis.next_packet(p_pino) {
                if coord.layno < p_maxlayers {
                    l_nb_bytes = 0 as OPJ_UINT32;
                    if opj_t2_encode_packet(
                        p_tile_no,
                        p_tile,
                        l_tcp,
                        &coord,
                        l_current_data,
                        &mut l_nb_bytes,
                        p_max_len,
                        cstr_info,
                        p_t2_mode,
                        p_manager,
                    ) == 0
                    {
                        return 0i32;
                    }
                    l_current_data = l_current_data.offset(l_nb_bytes as isize);
                    p_max_len = p_max_len.wrapping_sub(l_nb_bytes);
                    *p_data_written = (*p_data_written).wrapping_add(l_nb_bytes);
                    if !p_marker_info.is_null() && (*p_marker_info).need_PLT != 0 {
                        let idx = (*p_marker_info).packet_count as usize;
                        (&mut (*p_marker_info).packet_sizes)[idx] = l_nb_bytes;
                        (*p_marker_info).packet_count =
                            (*p_marker_info).packet_count.wrapping_add(1)
                    }
                    /* INDEX >> */
                    if !cstr_info.is_null() {
                        if (*cstr_info).index_write != 0 {
                            let mut info_TL: *mut opj_tile_info_t =
                                &mut *(*cstr_info).tile.offset(p_tile_no as isize)
                                    as *mut opj_tile_info_t;
                            let mut info_PK: *mut opj_packet_info_t =
                                &mut *(*info_TL).packet.offset((*cstr_info).packno as isize)
                                    as *mut opj_packet_info_t;
                            if (*cstr_info).packno == 0 {
                                (*info_PK).start_pos = ((*info_TL).end_header + 1i32) as OPJ_OFF_T
                            } else {
                                (*info_PK).start_pos = if ((*l_cp).m_specific_param.enc().m_tp_on
                                    || (*l_tcp).POC)
                                    && (*info_PK).start_pos != 0
                                {
                                    (*info_PK).start_pos
                                } else {
                                    ((*(*info_TL)
                                        .packet
                                        .offset(((*cstr_info).packno - 1i32) as isize))
                                    .end_pos)
                                        + 1i64
                                }
                            }
                            (*info_PK).end_pos = (*info_PK).start_pos + l_nb_bytes as i64 - 1;
                            (*info_PK).end_ph_pos += (*info_PK).start_pos - 1i64
                        }
                        (*cstr_info).packno += 1
                    }
                    /* << INDEX */
                    (*p_tile).packno = (*p_tile).packno.wrapping_add(1)
                }
            }
        }
        // PiIterators dropped automatically via RAII
        1i32
    }
}

fn opj_t2_encode_packet(
    mut tileno: OPJ_UINT32,
    mut tile: *mut opj_tcd_tile_t,
    mut tcp: *mut opj_tcp_t,
    coord: &PacketCoord,
    mut dest: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut length: OPJ_UINT32,
    mut cstr_info: *mut opj_codestream_info_t,
    mut p_t2_mode: J2K_T2_MODE,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut bandno: OPJ_UINT32 = 0;
        let mut cblkno: OPJ_UINT32 = 0;
        let mut c = dest;
        let mut l_nb_bytes: OPJ_UINT32 = 0;
        let compno = coord.compno;
        let resno = coord.resno;
        let precno = coord.precno;
        let layno = coord.layno;
        let mut l_nb_blocks: OPJ_UINT32 = 0;
        let mut band = std::ptr::null_mut::<opj_tcd_band_t>();
        let mut cblk = std::ptr::null_mut::<opj_tcd_cblk_enc_t>();
        let mut pass = std::ptr::null_mut::<opj_tcd_pass_t>();
        let mut tilec: *mut opj_tcd_tilecomp_t =
            &mut *(*tile).comps.offset(compno as isize) as *mut opj_tcd_tilecomp_t;
        let mut res: *mut opj_tcd_resolution_t =
            &mut *(*tilec).resolutions.offset(resno as isize) as *mut opj_tcd_resolution_t;
        let header_slice = core::slice::from_raw_parts_mut(c as *mut u8, length as usize);
        let mut bio_storage = BioWriter::new(header_slice);
        let mut packet_empty = 0i32;
        /* <SOP 0xff91> */
        if (*tcp).csty & 0x2u32 != 0 {
            if length < 6u32 {
                if p_t2_mode as core::ffi::c_uint == FINAL_PASS as core::ffi::c_uint {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "opj_t2_encode_packet(): only %u bytes remaining in output buffer. %u needed.\n",
                        length,
                        6i32,
                    );
                }
                return 0i32;
            }
            *c.offset(0) = 255 as OPJ_BYTE;
            *c.offset(1) = 145 as OPJ_BYTE;
            *c.offset(2) = 0 as OPJ_BYTE;
            *c.offset(3) = 4 as OPJ_BYTE;
            *c.offset(4) = ((*tile).packno >> 8i32 & 0xffu32) as OPJ_BYTE;
            *c.offset(5) = ((*tile).packno & 0xffu32) as OPJ_BYTE;
            c = c.offset(6);
            length = (length as core::ffi::c_uint).wrapping_sub(6u32) as OPJ_UINT32 as OPJ_UINT32
        }
        /* </SOP> */
        if layno == 0 {
            band = (*res).bands.as_mut_ptr();
            bandno = 0 as OPJ_UINT32;
            while bandno < (*res).numbands {
                let mut prc = std::ptr::null_mut::<opj_tcd_precinct_t>();
                if opj_tcd_is_band_empty(band) == 0 {
                    if precno >= (*res).pw.wrapping_mul((*res).ph) {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "opj_t2_encode_packet(): accessing precno=%u >= %u\n",
                            precno,
                            (*res).pw.wrapping_mul((*res).ph),
                        );
                        return 0i32;
                    }
                    prc =
                        &mut *(*band).precincts.offset(precno as isize) as *mut opj_tcd_precinct_t;
                    opj_tgt_reset((*prc).incltree);
                    opj_tgt_reset((*prc).imsbtree);
                    l_nb_blocks = (*prc).cw.wrapping_mul((*prc).ch);
                    cblkno = 0 as OPJ_UINT32;
                    while cblkno < l_nb_blocks {
                        cblk = &mut *(*prc).cblks.enc.offset(cblkno as isize)
                            as *mut opj_tcd_cblk_enc_t;
                        (*cblk).numpasses = 0 as OPJ_UINT32;
                        opj_tgt_setvalue(
                            (*prc).imsbtree,
                            cblkno,
                            (*band).numbps - (*cblk).numbps as OPJ_INT32,
                        );
                        cblkno += 1;
                    }
                }
                bandno = bandno.wrapping_add(1);
                band = band.offset(1)
            }
        }
        // BioWriter is already initialized with new() above
        bio_storage.putbit(if packet_empty != 0 { 0 } else { 1 });

        /* Writing Packet header */
        band = (*res).bands.as_mut_ptr();
        bandno = 0 as OPJ_UINT32;
        while packet_empty == 0 && bandno < (*res).numbands {
            let mut prc_0 = std::ptr::null_mut::<opj_tcd_precinct_t>();
            if opj_tcd_is_band_empty(band) == 0 {
                if precno >= (*res).pw.wrapping_mul((*res).ph) {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "opj_t2_encode_packet(): accessing precno=%u >= %u\n",
                        precno,
                        (*res).pw.wrapping_mul((*res).ph),
                    );
                    return 0i32;
                }
                prc_0 = &mut *(*band).precincts.offset(precno as isize) as *mut opj_tcd_precinct_t;
                l_nb_blocks = (*prc_0).cw.wrapping_mul((*prc_0).ch);
                cblk = (*prc_0).cblks.enc;
                cblkno = 0 as OPJ_UINT32;
                while cblkno < l_nb_blocks {
                    let mut layer: *mut opj_tcd_layer_t =
                        &mut *(*cblk).layers.offset(layno as isize) as *mut opj_tcd_layer_t;
                    if (*cblk).numpasses == 0 && (*layer).numpasses != 0 {
                        opj_tgt_setvalue((*prc_0).incltree, cblkno, layno as OPJ_INT32);
                    }
                    cblk = cblk.offset(1);
                    cblkno += 1;
                }
                cblk = (*prc_0).cblks.enc;
                cblkno = 0 as OPJ_UINT32;
                while cblkno < l_nb_blocks {
                    let mut layer_0: *mut opj_tcd_layer_t =
                        &mut *(*cblk).layers.offset(layno as isize) as *mut opj_tcd_layer_t;
                    let mut increment = 0 as OPJ_UINT32;
                    let mut nump = 0 as OPJ_UINT32;
                    let mut len = 0 as OPJ_UINT32;
                    let mut passno: OPJ_UINT32 = 0;
                    let mut l_nb_passes: OPJ_UINT32 = 0;
                    /* cblk inclusion bits */
                    if (*cblk).numpasses == 0 {
                        opj_tgt_encode(
                            &mut bio_storage,
                            (*prc_0).incltree,
                            cblkno,
                            layno.wrapping_add(1u32) as OPJ_INT32,
                        );
                    } else {
                        bio_storage.putbit(((*layer_0).numpasses != 0u32) as u32);
                    }
                    if (*layer_0).numpasses == 0 {
                        cblk = cblk.offset(1)
                    } else {
                        if (*cblk).numpasses == 0 {
                            (*cblk).numlenbits = 3 as OPJ_UINT32;
                            opj_tgt_encode(&mut bio_storage, (*prc_0).imsbtree, cblkno, 999i32);
                        }
                        opj_t2_putnumpasses(&mut bio_storage, (*layer_0).numpasses);
                        l_nb_passes = (*cblk).numpasses.wrapping_add((*layer_0).numpasses);
                        pass = (*cblk).passes.offset((*cblk).numpasses as isize);
                        passno = (*cblk).numpasses;
                        while passno < l_nb_passes {
                            nump = nump.wrapping_add(1);
                            len =
                                (len as core::ffi::c_uint).wrapping_add((*pass).len) as OPJ_UINT32;
                            if (*pass).term
                                || passno
                                    == (*cblk)
                                        .numpasses
                                        .wrapping_add((*layer_0).numpasses)
                                        .wrapping_sub(1u32)
                            {
                                increment = opj_int_max(
                                    increment as OPJ_INT32,
                                    opj_int_floorlog2(len as OPJ_INT32) + 1i32
                                        - ((*cblk).numlenbits as OPJ_INT32
                                            + opj_int_floorlog2(nump as OPJ_INT32)),
                                ) as OPJ_UINT32;
                                len = 0 as OPJ_UINT32;
                                nump = 0 as OPJ_UINT32
                            }
                            pass = pass.offset(1);
                            passno += 1;
                        }
                        opj_t2_putcommacode(&mut bio_storage, increment as OPJ_INT32);
                        (*cblk).numlenbits = ((*cblk).numlenbits as core::ffi::c_uint)
                            .wrapping_add(increment)
                            as OPJ_UINT32;
                        pass = (*cblk).passes.offset((*cblk).numpasses as isize);
                        passno = (*cblk).numpasses;
                        while passno < l_nb_passes {
                            nump = nump.wrapping_add(1);
                            len =
                                (len as core::ffi::c_uint).wrapping_add((*pass).len) as OPJ_UINT32;
                            if (*pass).term
                                || passno
                                    == (*cblk)
                                        .numpasses
                                        .wrapping_add((*layer_0).numpasses)
                                        .wrapping_sub(1u32)
                            {
                                bio_storage.write(
                                    len,
                                    (*cblk)
                                        .numlenbits
                                        .wrapping_add(
                                            opj_int_floorlog2(nump as OPJ_INT32) as OPJ_UINT32
                                        ),
                                );
                                len = 0 as OPJ_UINT32;
                                nump = 0 as OPJ_UINT32
                            }
                            pass = pass.offset(1);
                            passno += 1;
                        }
                        cblk = cblk.offset(1)
                    }
                    cblkno += 1;
                }
            }
            bandno = bandno.wrapping_add(1);
            band = band.offset(1)
        }
        if !bio_storage.flush() {
            return 0i32;
        }
        l_nb_bytes = bio_storage.bytes_written() as OPJ_UINT32;
        c = c.offset(l_nb_bytes as isize);
        length = (length as core::ffi::c_uint).wrapping_sub(l_nb_bytes) as OPJ_UINT32;
        /* <EPH 0xff92> */
        if (*tcp).csty & 0x4u32 != 0 {
            if length < 2u32 {
                if p_t2_mode as core::ffi::c_uint == FINAL_PASS as core::ffi::c_uint {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "opj_t2_encode_packet(): only %u bytes remaining in output buffer. %u needed.\n",
                        length,
                        2i32,
                    );
                }
                return 0i32;
            }
            *c.offset(0) = 255 as OPJ_BYTE;
            *c.offset(1) = 146 as OPJ_BYTE;
            c = c.offset(2);
            length = (length as core::ffi::c_uint).wrapping_sub(2u32) as OPJ_UINT32 as OPJ_UINT32
        }
        /* </EPH> */
        if !cstr_info.is_null() && (*cstr_info).index_write != 0 {
            let mut info_PK: *mut opj_packet_info_t =
                &mut *(*(*cstr_info).tile.offset(tileno as isize))
                    .packet
                    .offset((*cstr_info).packno as isize) as *mut opj_packet_info_t;
            (*info_PK).end_ph_pos = c.offset_from(dest) as OPJ_OFF_T
        }
        /* Writing the packet body */
        band = (*res).bands.as_mut_ptr();
        bandno = 0 as OPJ_UINT32;
        while packet_empty == 0 && bandno < (*res).numbands {
            let mut prc_1 = std::ptr::null_mut::<opj_tcd_precinct_t>();
            if opj_tcd_is_band_empty(band) == 0 {
                prc_1 = &mut *(*band).precincts.offset(precno as isize) as *mut opj_tcd_precinct_t;
                l_nb_blocks = (*prc_1).cw.wrapping_mul((*prc_1).ch);
                cblk = (*prc_1).cblks.enc;
                cblkno = 0 as OPJ_UINT32;
                while cblkno < l_nb_blocks {
                    let mut layer_1: *mut opj_tcd_layer_t =
                        &mut *(*cblk).layers.offset(layno as isize) as *mut opj_tcd_layer_t;
                    if (*layer_1).numpasses == 0 {
                        cblk = cblk.offset(1)
                    } else {
                        if (*layer_1).len > length {
                            if p_t2_mode as core::ffi::c_uint == FINAL_PASS as core::ffi::c_uint {
                                event_msg!(
                                    p_manager,
                                    EVT_ERROR,
                                    "opj_t2_encode_packet(): only %u bytes remaining in output buffer. %u needed.\n",
                                    length,
                                    (*layer_1).len
                                );
                            }
                            return 0i32;
                        }
                        if p_t2_mode == FINAL_PASS {
                            memcpy(
                                c as *mut core::ffi::c_void,
                                (*layer_1).data as *const core::ffi::c_void,
                                (*layer_1).len as usize,
                            );
                        }
                        (*cblk).numpasses = ((*cblk).numpasses as core::ffi::c_uint)
                            .wrapping_add((*layer_1).numpasses)
                            as OPJ_UINT32;
                        c = c.offset((*layer_1).len as isize);
                        length = (length as core::ffi::c_uint).wrapping_sub((*layer_1).len)
                            as OPJ_UINT32;
                        if !cstr_info.is_null() && (*cstr_info).index_write != 0 {
                            let mut info_PK_0: *mut opj_packet_info_t =
                                &mut *(*(*cstr_info).tile.offset(tileno as isize))
                                    .packet
                                    .offset((*cstr_info).packno as isize)
                                    as *mut opj_packet_info_t;
                            (*info_PK_0).disto += (*layer_1).disto;
                            if (*cstr_info).D_max < (*info_PK_0).disto {
                                (*cstr_info).D_max = (*info_PK_0).disto
                            }
                        }
                        cblk = cblk.offset(1)
                    }
                    cblkno += 1;
                }
            }
            bandno = bandno.wrapping_add(1);
            band = band.offset(1)
        }
        assert!(c >= dest);
        *p_data_written = (*p_data_written as core::ffi::c_uint)
            .wrapping_add(c.offset_from(dest) as OPJ_UINT32)
            as OPJ_UINT32;
        1i32
    }
}
