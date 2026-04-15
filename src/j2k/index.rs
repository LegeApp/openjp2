use super::{memcpy, Stream};
use crate::event::opj_event_mgr;
use crate::foundation::consts::event::EVT_ERROR;
use crate::image::opj_image;
use crate::openjpeg::*;
use crate::tcd::opj_tcd_init;
use crate::types::{
    opj_j2k, opj_mct_data_t, opj_simple_mcc_decorrelation_data_t, opj_tcp_t, OwnedCodestreamIndex,
};

#[cfg(feature = "file-io")]
use ::libc::FILE;

/* *
 * Builds the tcd decoder to use to decode tile.
 */
pub(super) fn opj_j2k_build_decoder(
    mut _p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* add here initialization of cp
    copy paste of setup_decoder */
    1i32
}

/* *
 * Builds the tcd encoder to use to encode tile.
 */
pub(super) fn opj_j2k_build_encoder(
    mut _p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* add here initialization of cp
    copy paste of setup_encoder */
    1i32
}

/* *
 * Copies the decoding tile parameters onto all the tile parameters.
 * Creates also the tile decoder.
 */
/* FIXME DOC*/
pub(super) fn opj_j2k_copy_default_tcp_and_create_tcd(
    mut p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_default_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_nb_tiles: OPJ_UINT32 = 0;
        let mut i: OPJ_UINT32 = 0;
        let mut j: OPJ_UINT32 = 0;
        let mut _l_mct_size: OPJ_UINT32 = 0;
        let mut l_image = std::ptr::null_mut::<opj_image_t>();
        let mut _l_mcc_records_size: OPJ_UINT32 = 0;
        let mut _l_mct_records_size: OPJ_UINT32 = 0;
        let mut l_src_mct_rec = std::ptr::null_mut::<opj_mct_data_t>();
        let mut l_dest_mct_rec = std::ptr::null_mut::<opj_mct_data_t>();
        let mut l_src_mcc_rec = std::ptr::null_mut::<opj_simple_mcc_decorrelation_data_t>();
        let mut l_dest_mcc_rec = std::ptr::null_mut::<opj_simple_mcc_decorrelation_data_t>();
        let mut l_offset: OPJ_UINT32 = 0;
        /* preconditions */

        l_image = p_j2k.private_image_ptr();
        l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw);
        l_tcp = p_j2k.m_cp.tcps.as_mut_ptr();
        l_default_tcp = p_j2k.decoder_default_tcp_ptr();
        _l_mct_size = (*l_image)
            .numcomps
            .wrapping_mul((*l_image).numcomps)
            .wrapping_mul(core::mem::size_of::<OPJ_FLOAT32>() as OPJ_UINT32);
        /* For each tile */
        i = 0 as OPJ_UINT32;
        while i < l_nb_tiles {
            /* Copy default coding parameters into the current tile (Vec tccps preserved per tile). */
            let saved_tccps = std::mem::take(&mut (*l_tcp).tccps);
            // Assignment drops old *l_tcp (all fields are owned Vecs), then replaces with clone.
            *l_tcp = (*l_default_tcp).clone();
            (*l_tcp).tccps = saved_tccps;
            /* Initialize some values of the current tile coding parameters*/
            (*l_tcp).cod = false;
            (*l_tcp).ppt = false;
            (*l_tcp).ppt_data = std::ptr::null_mut::<OPJ_BYTE>();
            (*l_tcp).m_current_tile_part_number = -(1i32);
            /* Remove memory not owned by this tile in case of early error return. */
            (*l_tcp).m_mct_decoding_matrix.clear();
            (*l_tcp).m_nb_max_mct_records = 0 as OPJ_UINT32;
            (*l_tcp).m_mct_records.clear();
            (*l_tcp).m_nb_max_mcc_records = 0 as OPJ_UINT32;
            (*l_tcp).m_mcc_records.clear();
            /* Get the mct_decoding_matrix of the dflt_tile_cp and copy them into the current tile cp*/
            if !(*l_default_tcp).m_mct_decoding_matrix.is_empty() {
                (*l_tcp).m_mct_decoding_matrix = (*l_default_tcp).m_mct_decoding_matrix.clone();
            }
            /* Get the mct_record of the dflt_tile_cp and copy them into the current tile cp*/
            (*l_tcp).m_mct_records = (*l_default_tcp).m_mct_records.clone();
            /* Copy the mct record data from dflt_tile_cp to the current tile*/
            j = 0 as OPJ_UINT32;
            while j < (*l_default_tcp).m_nb_mct_records {
                l_src_mct_rec =
                    &mut (&mut (*l_default_tcp).m_mct_records)[j as usize] as *mut opj_mct_data_t;
                l_dest_mct_rec =
                    &mut (&mut (*l_tcp).m_mct_records)[j as usize] as *mut opj_mct_data_t;
                (*l_dest_mct_rec).m_data = (*l_src_mct_rec).m_data.clone();
                /* Update with each pass to free exactly what has been allocated on early return. */
                (*l_tcp).m_nb_max_mct_records = ((*l_tcp).m_nb_max_mct_records as core::ffi::c_uint)
                    .wrapping_add(1u32)
                    as OPJ_UINT32;
                j += 1;
            }
            /* Get the mcc_record of the dflt_tile_cp and copy them into the current tile cp*/
            (*l_tcp).m_mcc_records = (*l_default_tcp).m_mcc_records.clone();
            (*l_tcp).m_nb_max_mcc_records = (*l_default_tcp).m_nb_max_mcc_records;
            /* Copy the mcc record data from dflt_tile_cp to the current tile*/
            j = 0 as OPJ_UINT32;
            while j < (*l_default_tcp).m_nb_max_mcc_records {
                l_src_mcc_rec = &mut (&mut (*l_default_tcp).m_mcc_records)[j as usize]
                    as *mut opj_simple_mcc_decorrelation_data_t;
                l_dest_mcc_rec = &mut (&mut (*l_tcp).m_mcc_records)[j as usize]
                    as *mut opj_simple_mcc_decorrelation_data_t;
                if !(*l_src_mcc_rec).m_decorrelation_array.is_null() {
                    l_offset = (*l_src_mcc_rec)
                        .m_decorrelation_array
                        .offset_from((*l_default_tcp).m_mct_records.as_ptr())
                        as core::ffi::c_long as OPJ_UINT32;
                    (*l_dest_mcc_rec).m_decorrelation_array = (*l_tcp)
                        .m_mct_records
                        .as_mut_ptr()
                        .offset(l_offset as isize)
                }
                if !(*l_src_mcc_rec).m_offset_array.is_null() {
                    l_offset = (*l_src_mcc_rec)
                        .m_offset_array
                        .offset_from((*l_default_tcp).m_mct_records.as_ptr())
                        as core::ffi::c_long as OPJ_UINT32;
                    (*l_dest_mcc_rec).m_offset_array = (*l_tcp)
                        .m_mct_records
                        .as_mut_ptr()
                        .offset(l_offset as isize)
                }
                j += 1;
            }
            /* Copy all the dflt_tile_compo_cp to the current tile cp */
            if (*l_tcp).tccps.len() == (*l_default_tcp).tccps.len() {
                (*l_tcp).tccps.copy_from_slice(&(*l_default_tcp).tccps);
            } else {
                (*l_tcp).tccps = (*l_default_tcp).tccps.clone();
            }
            /* Move to next tile cp*/
            l_tcp = l_tcp.offset(1);
            i += 1;
        }
        // Init the current tile decoder
        if opj_tcd_init(&mut p_j2k.m_tcd, l_image, &mut p_j2k.m_cp) == 0 {
            event_msg!(p_manager, EVT_ERROR, "Cannot decode tile, memory error\n",);
            return 0i32;
        }
        1i32
    }
}

pub(crate) fn j2k_destroy_cstr_index(mut p_cstr_ind: *mut opj_codestream_index_t) {
    unsafe {
        if p_cstr_ind.is_null() {
            return;
        }
        // Reconstruct the Box that was created in j2k_get_cstr_index.
        let idx = Box::from_raw(p_cstr_ind);

        // Reconstruct and drop per-tile Vecs before dropping the tile_index Vec.
        if !idx.tile_index.is_null() && idx.nb_of_tiles > 0 {
            let nb = idx.nb_of_tiles as usize;
            for i in 0..nb {
                let tile = &*idx.tile_index.offset(i as isize);
                if !tile.marker.is_null() && tile.marknum > 0 {
                    drop(Vec::from_raw_parts(
                        tile.marker,
                        tile.marknum as usize,
                        tile.marknum as usize,
                    ));
                }
                if !tile.tp_index.is_null() && tile.nb_tps > 0 {
                    drop(Vec::from_raw_parts(
                        tile.tp_index,
                        tile.nb_tps as usize,
                        tile.nb_tps as usize,
                    ));
                }
                // packet_index is always null — no reclaim needed.
            }
            drop(Vec::from_raw_parts(idx.tile_index, nb, nb));
        }

        // Reconstruct and drop the main-header markers Vec.
        if !idx.marker.is_null() && idx.marknum > 0 {
            drop(Vec::from_raw_parts(
                idx.marker,
                idx.marknum as usize,
                idx.marknum as usize,
            ));
        }

        // Box<idx> drops here, freeing the struct allocation.
        // The raw pointer fields are now dangling (inner Vecs already reclaimed above),
        // but opj_codestream_index_t is Copy (no Drop), so Box just frees its own allocation.
        drop(idx);
    }
}

pub(super) fn opj_j2k_create_cstr_index_owned() -> Option<Box<OwnedCodestreamIndex>> {
    let mut owned = Box::new(OwnedCodestreamIndex::default());
    owned.raw.maxmarknum = 100;
    // Own the main-header marker list in a Vec; `raw.marker` points into it.
    owned.mh_markers = Vec::with_capacity(owned.raw.maxmarknum as usize);
    owned.raw.marker = owned.mh_markers.as_mut_ptr();
    owned.raw.tile_index = std::ptr::null_mut::<opj_tile_index_t>();
    Some(owned)
}
#[cfg(feature = "file-io")]
fn opj_j2k_dump_tile_info(
    mut l_default_tile: *mut opj_tcp_t,
    mut numcomps: OPJ_INT32,
    mut out_stream: *mut FILE,
) {
    unsafe {
        if !l_default_tile.is_null() {
            let mut compno: OPJ_INT32 = 0;
            fprintf!(out_stream, "\t default tile {\n",);
            if (*l_default_tile).csty != 0 {
                fprintf!(out_stream, "\t\t csty=%#x\n", (*l_default_tile).csty,);
            } else {
                fprintf!(out_stream, "\t\t csty=0\n",);
            }
            if (*l_default_tile).prg != 0 {
                fprintf!(
                    out_stream,
                    "\t\t prg=%#x\n",
                    (*l_default_tile).prg as core::ffi::c_int,
                );
            } else {
                fprintf!(out_stream, "\t\t prg=0\n",);
            }
            fprintf!(
                out_stream,
                "\t\t numlayers=%d\n",
                (*l_default_tile).numlayers,
            );
            fprintf!(out_stream, "\t\t mct=%x\n", (*l_default_tile).mct,);
            /*end of default tile*/
            compno = 0i32; /*end of component of default tile*/
            while compno < numcomps {
                let mut l_tccp: *mut opj_tccp_t =
                    &mut (&mut (*l_default_tile).tccps)[compno as usize] as *mut opj_tccp_t;
                let mut resno: OPJ_UINT32 = 0;
                let mut bandno: OPJ_INT32 = 0;
                let mut numbands: OPJ_INT32 = 0;
                /* coding style*/
                fprintf!(out_stream, "\t\t comp %d {\n", compno,);
                if (*l_tccp).csty != 0 {
                    fprintf!(out_stream, "\t\t\t csty=%#x\n", (*l_tccp).csty,);
                } else {
                    fprintf!(out_stream, "\t\t\t csty=0\n",);
                }
                fprintf!(
                    out_stream,
                    "\t\t\t numresolutions=%d\n",
                    (*l_tccp).numresolutions,
                );
                fprintf!(out_stream, "\t\t\t cblkw=2^%d\n", (*l_tccp).cblkw,);
                fprintf!(out_stream, "\t\t\t cblkh=2^%d\n", (*l_tccp).cblkh,);
                if (*l_tccp).cblksty != 0 {
                    fprintf!(out_stream, "\t\t\t cblksty=%#x\n", (*l_tccp).cblksty,);
                } else {
                    fprintf!(out_stream, "\t\t\t cblksty=0\n",);
                }
                fprintf!(out_stream, "\t\t\t qmfbid=%d\n", (*l_tccp).qmfbid,);
                fprintf!(out_stream, "\t\t\t preccintsize (w,h)=",);
                resno = 0 as OPJ_UINT32;
                while resno < (*l_tccp).numresolutions {
                    fprintf!(
                        out_stream,
                        "(%d,%d) ",
                        (*l_tccp).prcw[resno as usize],
                        (*l_tccp).prch[resno as usize],
                    );
                    resno += 1;
                }
                fprintf!(out_stream, "\n",);
                /* quantization style*/
                fprintf!(out_stream, "\t\t\t qntsty=%d\n", (*l_tccp).qntsty,);
                fprintf!(out_stream, "\t\t\t numgbits=%d\n", (*l_tccp).numgbits,);
                fprintf!(out_stream, "\t\t\t stepsizes (m,e)=",);
                numbands = if (*l_tccp).qntsty == 1u32 {
                    1i32
                } else {
                    ((*l_tccp).numresolutions as OPJ_INT32 * 3i32) - 2i32
                };
                bandno = 0i32;
                while bandno < numbands {
                    fprintf!(
                        out_stream,
                        "(%d,%d) ",
                        (*l_tccp).stepsizes[bandno as usize].mant,
                        (*l_tccp).stepsizes[bandno as usize].expn,
                    );
                    bandno += 1
                }
                fprintf!(out_stream, "\n",);
                /* RGN value*/
                fprintf!(out_stream, "\t\t\t roishift=%d\n", (*l_tccp).roishift,);
                fprintf!(out_stream, "\t\t }\n",);
                compno += 1
            }
            fprintf!(out_stream, "\t }\n",);
        };
    }
}

#[cfg(feature = "file-io")]
pub(crate) fn j2k_dump(mut p_j2k: &mut opj_j2k, mut flag: OPJ_INT32, mut out_stream: *mut FILE) {
    unsafe {
        /* Check if the flag is compatible with j2k file*/
        if flag & 128i32 != 0 || flag & 256i32 != 0 {
            fprintf!(out_stream, "Wrong flag\n",);
            return;
        }
        /* Dump the image_header */
        if flag & 1i32 != 0 && p_j2k.m_private_image.is_some() {
            j2k_dump_image_header(p_j2k.private_image_mut(), 0i32, out_stream);
        }
        /* Dump the codestream info from main header */
        if flag & 2i32 != 0 && p_j2k.m_private_image.is_some() {
            opj_j2k_dump_MH_info(p_j2k, out_stream);
        }
        /* Dump all tile/codestream info */
        if flag & 8i32 != 0 {
            let mut l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw);
            let mut i: OPJ_UINT32 = 0;
            if p_j2k.m_private_image.is_some() {
                i = 0 as OPJ_UINT32;
                while i < l_nb_tiles {
                    opj_j2k_dump_tile_info(
                        &mut p_j2k.m_cp.tcps[i as usize] as *mut opj_tcp_t,
                        p_j2k.private_image().numcomps as OPJ_INT32,
                        out_stream,
                    );
                    i += 1;
                }
            }
        }
        /* Dump the codestream info of the current tile */
        if flag & 4i32 != 0 {};
        /* Dump the codestream index from main header */
        if flag & 16i32 != 0 {
            opj_j2k_dump_MH_index(p_j2k, out_stream);
        }
        /* Dump the codestream index of the current tile */
        if flag & 32i32 != 0 {}
    }
}

#[cfg(feature = "file-io")]
fn opj_j2k_dump_MH_index(mut p_j2k: &mut opj_j2k, mut out_stream: *mut FILE) {
    unsafe {
        let mut cstr_index = p_j2k.cstr_index_ptr();
        if cstr_index.is_null() {
            return;
        }
        let mut it_marker: OPJ_UINT32 = 0;
        let mut it_tile: OPJ_UINT32 = 0;
        let mut it_tile_part: OPJ_UINT32 = 0;
        fprintf!(out_stream, "Codestream index from main header: {\n",);
        fprintf!(
            out_stream,
            "\t Main header start position=%li\n\t Main header end position=%li\n",
            (*cstr_index).main_head_start,
            (*cstr_index).main_head_end,
        );
        fprintf!(out_stream, "\t Marker list: {\n",);
        if !(*cstr_index).marker.is_null() {
            it_marker = 0 as OPJ_UINT32;
            while it_marker < (*cstr_index).marknum {
                let marker = *(*cstr_index).marker.offset(it_marker as isize);
                let ty = marker.type_ as i32;
                if ty != 0 {
                    fprintf!(
                        out_stream,
                        "\t\t type=%#x, pos=%li, len=%d\n",
                        ty,
                        marker.pos,
                        marker.len,
                    );
                } else {
                    fprintf!(
                        out_stream,
                        "\t\t type=%x, pos=%li, len=%d\n",
                        ty,
                        marker.pos,
                        marker.len,
                    );
                }
                it_marker += 1;
            }
        }
        fprintf!(out_stream, "\t }\n",);
        if !(*cstr_index).tile_index.is_null() {
            /* Simple test to avoid to write empty information*/
            let mut l_acc_nb_of_tile_part = 0 as OPJ_UINT32; /* Not fill from the main header*/
            it_tile = 0 as OPJ_UINT32;
            while it_tile < (*cstr_index).nb_of_tiles {
                l_acc_nb_of_tile_part = (l_acc_nb_of_tile_part as core::ffi::c_uint)
                    .wrapping_add((*(*cstr_index).tile_index.offset(it_tile as isize)).nb_tps)
                    as OPJ_UINT32;
                it_tile += 1;
            }
            if l_acc_nb_of_tile_part != 0 {
                fprintf!(out_stream, "\t Tile index: {\n",);
                it_tile = 0 as OPJ_UINT32;
                while it_tile < (*cstr_index).nb_of_tiles {
                    let mut nb_of_tile_part =
                        (*(*cstr_index).tile_index.offset(it_tile as isize)).nb_tps;
                    fprintf!(
                        out_stream,
                        "\t\t nb of tile-part in tile [%d]=%d\n",
                        it_tile,
                        nb_of_tile_part,
                    );
                    if !(*(*cstr_index).tile_index.offset(it_tile as isize))
                        .tp_index
                        .is_null()
                    {
                        it_tile_part = 0 as OPJ_UINT32;
                        while it_tile_part < nb_of_tile_part {
                            fprintf!(
                out_stream,
                "\t\t\t tile-part[%d]: star_pos=%li, end_header=%li, end_pos=%li.\n",
                it_tile_part,
                (*(*(*cstr_index).tile_index.offset(it_tile as isize))
                  .tp_index
                  .offset(it_tile_part as isize))
                .start_pos,
                (*(*(*cstr_index).tile_index.offset(it_tile as isize))
                  .tp_index
                  .offset(it_tile_part as isize))
                .end_header,
                (*(*(*cstr_index).tile_index.offset(it_tile as isize))
                  .tp_index
                  .offset(it_tile_part as isize))
                .end_pos,
              );
                            it_tile_part += 1;
                        }
                    }
                    if !(*(*cstr_index).tile_index.offset(it_tile as isize))
                        .marker
                        .is_null()
                    {
                        it_marker = 0 as OPJ_UINT32;
                        while it_marker
                            < (*(*cstr_index).tile_index.offset(it_tile as isize)).marknum
                        {
                            fprintf!(
                                out_stream,
                                "\t\t type=%#x, pos=%li, len=%d\n",
                                (*(*(*cstr_index).tile_index.offset(it_tile as isize))
                                    .marker
                                    .offset(it_marker as isize))
                                .type_ as core::ffi::c_int,
                                (*(*(*cstr_index).tile_index.offset(it_tile as isize))
                                    .marker
                                    .offset(it_marker as isize))
                                .pos,
                                (*(*(*cstr_index).tile_index.offset(it_tile as isize))
                                    .marker
                                    .offset(it_marker as isize))
                                .len,
                            );
                            it_marker += 1;
                        }
                    }
                    it_tile += 1;
                }
                fprintf!(out_stream, "\t }\n",);
            }
        }
        fprintf!(out_stream, "}\n",);
    }
}

#[cfg(feature = "file-io")]
fn opj_j2k_dump_MH_info(mut p_j2k: &mut opj_j2k, mut out_stream: *mut FILE) {
    unsafe {
        fprintf!(out_stream, "Codestream info from main header: {\n",);
        fprintf!(
            out_stream,
            "\t tx0=%u, ty0=%u\n",
            p_j2k.m_cp.tx0,
            p_j2k.m_cp.ty0,
        );
        fprintf!(
            out_stream,
            "\t tdx=%u, tdy=%u\n",
            p_j2k.m_cp.tdx,
            p_j2k.m_cp.tdy,
        );
        fprintf!(
            out_stream,
            "\t tw=%u, th=%u\n",
            p_j2k.m_cp.tw,
            p_j2k.m_cp.th,
        );
        opj_j2k_dump_tile_info(
            p_j2k.decoder_default_tcp_ptr(),
            p_j2k.private_image().numcomps as OPJ_INT32,
            out_stream,
        );
        fprintf!(out_stream, "}\n",);
    }
}

#[cfg(feature = "file-io")]

pub(crate) fn j2k_dump_image_header(
    mut img_header: &mut opj_image,
    mut dev_dump_flag: OPJ_BOOL,
    mut out_stream: *mut FILE,
) {
    unsafe {
        let mut tab = "";
        if dev_dump_flag != 0 {
            fprintf!(out_stream, "[DEV] Dump an image_header struct {\n",);
        } else {
            fprintf!(out_stream, "Image info {\n",);
            tab = "\t";
        }
        fprintf!(
            out_stream,
            "%s x0=%d, y0=%d\n",
            tab,
            (*img_header).x0,
            (*img_header).y0,
        );
        fprintf!(
            out_stream,
            "%s x1=%d, y1=%d\n",
            tab,
            (*img_header).x1,
            (*img_header).y1,
        );
        fprintf!(out_stream, "%s numcomps=%d\n", tab, (*img_header).numcomps,);
        if !(*img_header).comps.is_null() {
            let mut compno: OPJ_UINT32 = 0;
            compno = 0 as OPJ_UINT32;
            while compno < (*img_header).numcomps {
                fprintf!(out_stream, "%s\t component %d {\n", tab, compno,);
                j2k_dump_image_comp_header(
                    &mut *(*img_header).comps.offset(compno as isize),
                    dev_dump_flag,
                    out_stream,
                );
                fprintf!(out_stream, "%s}\n", tab,);
                compno += 1;
            }
        }
        fprintf!(out_stream, "}\n",);
    }
}

#[cfg(feature = "file-io")]

pub(crate) fn j2k_dump_image_comp_header(
    mut comp_header: *mut opj_image_comp_t,
    mut dev_dump_flag: OPJ_BOOL,
    mut out_stream: *mut FILE,
) {
    unsafe {
        let mut tab = "";
        if dev_dump_flag != 0 {
            fprintf!(out_stream, "[DEV] Dump an image_comp_header struct {\n",);
        } else {
            tab = "\t\t";
        }
        fprintf!(
            out_stream,
            "%s dx=%d, dy=%d\n",
            tab,
            (*comp_header).dx,
            (*comp_header).dy,
        );
        fprintf!(out_stream, "%s prec=%d\n", tab, (*comp_header).prec,);
        fprintf!(out_stream, "%s sgnd=%d\n", tab, (*comp_header).sgnd,);
        if dev_dump_flag != 0 {
            fprintf!(out_stream, "}\n",);
        };
    }
}

pub(crate) fn j2k_get_cstr_info(mut p_j2k: &mut opj_j2k) -> *mut opj_codestream_info_v2_t {
    unsafe {
        let mut compno: OPJ_UINT32 = 0;
        let mut numcomps = p_j2k.private_image().numcomps;
        let mut l_default_tile = std::ptr::null_mut::<opj_tcp_t>();
        let mut cstr_info = Box::new(core::mem::zeroed::<opj_codestream_info_v2_t>());
        cstr_info.nbcomps = p_j2k.private_image().numcomps;
        cstr_info.tx0 = p_j2k.m_cp.tx0;
        cstr_info.ty0 = p_j2k.m_cp.ty0;
        cstr_info.tdx = p_j2k.m_cp.tdx;
        cstr_info.tdy = p_j2k.m_cp.tdy;
        cstr_info.tw = p_j2k.m_cp.tw;
        cstr_info.th = p_j2k.m_cp.th;
        cstr_info.tile_info = std::ptr::null_mut::<opj_tile_info_v2_t>();
        l_default_tile = p_j2k.decoder_default_tcp_ptr();
        cstr_info.m_default_tile_info.csty = (*l_default_tile).csty;
        cstr_info.m_default_tile_info.prg = (*l_default_tile).prg;
        cstr_info.m_default_tile_info.numlayers = (*l_default_tile).numlayers;
        cstr_info.m_default_tile_info.mct = (*l_default_tile).mct;
        let mut tccp_vec = vec![core::mem::zeroed::<opj_tccp_info_t>(); numcomps as usize];
        compno = 0 as OPJ_UINT32;
        while compno < numcomps {
            let mut l_tccp: *mut opj_tccp_t =
                &mut (&mut (*l_default_tile).tccps)[compno as usize] as *mut opj_tccp_t;
            let l_tccp_info = &mut tccp_vec[compno as usize];
            let mut bandno: OPJ_INT32 = 0;
            let mut numbands: OPJ_INT32 = 0;
            /* coding style*/
            l_tccp_info.csty = (*l_tccp).csty;
            l_tccp_info.numresolutions = (*l_tccp).numresolutions;
            l_tccp_info.cblkw = (*l_tccp).cblkw;
            l_tccp_info.cblkh = (*l_tccp).cblkh;
            l_tccp_info.cblksty = (*l_tccp).cblksty;
            l_tccp_info.qmfbid = (*l_tccp).qmfbid;
            if (*l_tccp).numresolutions < 33u32 {
                memcpy(
                    l_tccp_info.prch.as_mut_ptr() as *mut core::ffi::c_void,
                    (*l_tccp).prch.as_mut_ptr() as *const core::ffi::c_void,
                    (*l_tccp).numresolutions as usize,
                );
                memcpy(
                    l_tccp_info.prcw.as_mut_ptr() as *mut core::ffi::c_void,
                    (*l_tccp).prcw.as_mut_ptr() as *const core::ffi::c_void,
                    (*l_tccp).numresolutions as usize,
                );
            }
            /* quantization style*/
            l_tccp_info.qntsty = (*l_tccp).qntsty;
            l_tccp_info.numgbits = (*l_tccp).numgbits;
            numbands = if (*l_tccp).qntsty == 1u32 {
                1i32
            } else {
                ((*l_tccp).numresolutions as OPJ_INT32 * 3i32) - 2i32
            };
            if numbands < 3i32 * 33i32 - 2i32 {
                bandno = 0i32;
                while bandno < numbands {
                    l_tccp_info.stepsizes_mant[bandno as usize] =
                        (*l_tccp).stepsizes[bandno as usize].mant as OPJ_UINT32;
                    l_tccp_info.stepsizes_expn[bandno as usize] =
                        (*l_tccp).stepsizes[bandno as usize].expn as OPJ_UINT32;
                    bandno += 1
                }
            }
            /* RGN value*/
            l_tccp_info.roishift = (*l_tccp).roishift;
            compno += 1;
        }
        // Leak the Vec into a raw pointer that the struct will own.
        // Reclaimed in opj_destroy_cstr_info via Vec::from_raw_parts.
        cstr_info.m_default_tile_info.tccp_info = tccp_vec.as_mut_ptr();
        core::mem::forget(tccp_vec);
        Box::into_raw(cstr_info)
    }
}

pub(crate) fn j2k_get_cstr_index(mut p_j2k: &mut opj_j2k) -> *mut opj_codestream_index_t {
    unsafe {
        let src = p_j2k.cstr_index_ptr();
        if src.is_null() {
            return std::ptr::null_mut::<opj_codestream_index_t>();
        }
        let mut idx = Box::new(core::mem::zeroed::<opj_codestream_index_t>());
        idx.main_head_start = (*src).main_head_start;
        idx.main_head_end = (*src).main_head_end;
        idx.codestream_size = (*src).codestream_size;
        idx.marknum = (*src).marknum;
        idx.maxmarknum = (*src).maxmarknum;
        idx.nb_of_tiles = (*src).nb_of_tiles;

        // Clone main-header markers
        if !(*src).marker.is_null() && (*src).marknum > 0 {
            let marker_slice =
                core::slice::from_raw_parts((*src).marker, (*src).marknum as usize);
            let mut markers = marker_slice.to_vec();
            idx.marker = markers.as_mut_ptr();
            core::mem::forget(markers);
        }

        // Clone tile index array
        if !(*src).tile_index.is_null() && (*src).nb_of_tiles > 0 {
            let nb_tiles = (*src).nb_of_tiles as usize;
            let mut tiles = vec![core::mem::zeroed::<opj_tile_index_t>(); nb_tiles];
            for i in 0..nb_tiles {
                let src_tile = &*(*src).tile_index.offset(i as isize);
                let dst_tile = &mut tiles[i];
                dst_tile.tileno = src_tile.tileno;
                dst_tile.nb_tps = src_tile.nb_tps;
                dst_tile.current_nb_tps = src_tile.current_nb_tps;
                dst_tile.current_tpsno = src_tile.current_tpsno;
                dst_tile.marknum = src_tile.marknum;
                dst_tile.maxmarknum = src_tile.maxmarknum;
                dst_tile.nb_packet = 0;
                dst_tile.packet_index = std::ptr::null_mut();

                // Clone tile markers
                if !src_tile.marker.is_null() && src_tile.marknum > 0 {
                    let mk_slice = core::slice::from_raw_parts(
                        src_tile.marker,
                        src_tile.marknum as usize,
                    );
                    let mut mk_vec = mk_slice.to_vec();
                    dst_tile.marker = mk_vec.as_mut_ptr();
                    core::mem::forget(mk_vec);
                }

                // Clone tile-part index
                if !src_tile.tp_index.is_null() && src_tile.nb_tps > 0 {
                    let tp_slice = core::slice::from_raw_parts(
                        src_tile.tp_index,
                        src_tile.nb_tps as usize,
                    );
                    let mut tp_vec = tp_slice.to_vec();
                    dst_tile.tp_index = tp_vec.as_mut_ptr();
                    core::mem::forget(tp_vec);
                }
            }
            idx.tile_index = tiles.as_mut_ptr();
            core::mem::forget(tiles);
        }

        Box::into_raw(idx)
    }
}

pub(super) fn opj_j2k_allocate_tile_element_cstr_index(mut p_j2k: &mut opj_j2k) -> OPJ_BOOL {
    unsafe {
        let cstr_index = p_j2k.cstr_index_ptr();
        if cstr_index.is_null() {
            return 0i32;
        }
        let nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th) as usize;
        let Some(owned) = p_j2k.cstr_index_owned_mut() else {
            return 0i32;
        };
        let mut it_tile = 0 as OPJ_UINT32;
        (*cstr_index).nb_of_tiles = nb_tiles as OPJ_UINT32;
        owned.tile_indices = vec![core::mem::zeroed::<opj_tile_index_t>(); nb_tiles];
        (*cstr_index).tile_index = owned.tile_indices.as_mut_ptr();
        if (*cstr_index).tile_index.is_null() && nb_tiles != 0 {
            return 0i32;
        }
        owned.tile_markers = vec![Vec::with_capacity(100); nb_tiles];
        owned.tile_tp_indices = vec![Vec::new(); nb_tiles];
        it_tile = 0 as OPJ_UINT32;
        while it_tile < (*cstr_index).nb_of_tiles {
            (*(*cstr_index).tile_index.offset(it_tile as isize)).maxmarknum = 100 as OPJ_UINT32;
            (*(*cstr_index).tile_index.offset(it_tile as isize)).marknum = 0 as OPJ_UINT32;
            let tile_vec = &mut owned.tile_markers[it_tile as usize];
            (*(*cstr_index).tile_index.offset(it_tile as isize)).marker = tile_vec.as_mut_ptr();
            (*(*cstr_index).tile_index.offset(it_tile as isize)).tp_index =
                std::ptr::null_mut::<opj_tp_index_t>();
            it_tile += 1;
        }
        1i32
    }
}

