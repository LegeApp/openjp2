//! Tile initialization and geometry (`opj_tcd_init_tile`).

use crate::coders::tgt::*;
use crate::event::*;
use crate::foundation::consts::*;
use crate::foundation::math::*;
use crate::malloc::*;
use crate::openjpeg::*;

extern "C" {
    fn memset(_: *mut core::ffi::c_void, _: core::ffi::c_int, _: usize) -> *mut core::ffi::c_void;

    fn pow(_: core::ffi::c_double, _: core::ffi::c_double) -> core::ffi::c_double;
}

use super::cblk::{
    opj_tcd_code_block_dec_allocate, opj_tcd_code_block_enc_allocate,
    opj_tcd_code_block_enc_allocate_data,
};
use super::free_tile::opj_tcd_free_tile;
use super::query::opj_tcd_is_band_empty;

#[derive(Clone, Copy)]
struct TileInitPtrs {
    cp: *mut opj_cp_t,
    tcp: *mut opj_tcp_t,
    tccp: *mut opj_tccp_t,
    tilec: *mut opj_tcd_tilecomp_t,
    image: *mut opj_image_t,
    image_comp: *mut opj_image_comp_t,
    p: OPJ_UINT32,
    q: OPJ_UINT32,
}

#[inline]
unsafe fn opj_tcd_init_tile_envelope(
    tcd: &mut opj_tcd,
    tile_no: OPJ_UINT32,
    manager: &mut opj_event_mgr,
) -> Option<TileInitPtrs> {
    let cp = tcd.cp;
    let tcp = &mut (&mut (*cp).tcps)[tile_no as usize] as *mut opj_tcp_t;
    let tccp = (*tcp).tccps.as_mut_ptr();
    let tilec = tcd.tcd_image.tiles.comps;
    let image = tcd.image;
    let image_comp = (*tcd.image).comps;

    let p = tile_no.wrapping_rem((*cp).tw);
    let q = tile_no.wrapping_div((*cp).tw);

    let tx0 = (*cp).tx0.wrapping_add(p.wrapping_mul((*cp).tdx));
    tcd.tcd_image.tiles.x0 = opj_uint_max(tx0, (*image).x0) as OPJ_INT32;
    tcd.tcd_image.tiles.x1 = opj_uint_min(opj_uint_adds(tx0, (*cp).tdx), (*image).x1) as OPJ_INT32;
    if tcd.tcd_image.tiles.x0 < 0i32 || tcd.tcd_image.tiles.x1 <= tcd.tcd_image.tiles.x0 {
        event_msg!(manager, EVT_ERROR, "Tile X coordinates are not supported\n",);
        return None;
    }

    let ty0 = (*cp).ty0.wrapping_add(q.wrapping_mul((*cp).tdy));
    tcd.tcd_image.tiles.y0 = opj_uint_max(ty0, (*image).y0) as OPJ_INT32;
    tcd.tcd_image.tiles.y1 = opj_uint_min(opj_uint_adds(ty0, (*cp).tdy), (*image).y1) as OPJ_INT32;
    if tcd.tcd_image.tiles.y0 < 0i32 || tcd.tcd_image.tiles.y1 <= tcd.tcd_image.tiles.y0 {
        event_msg!(manager, EVT_ERROR, "Tile Y coordinates are not supported\n",);
        return None;
    }

    if (*tccp).numresolutions == 0u32 {
        event_msg!(
            manager,
            EVT_ERROR,
            "tiles require at least one resolution\n",
        );
        return None;
    }

    Some(TileInitPtrs {
        cp,
        tcp,
        tccp,
        tilec,
        image,
        image_comp,
        p,
        q,
    })
}

pub(crate) fn opj_tcd_init(
    mut p_tcd: &mut opj_tcd,
    mut p_image: *mut opj_image_t,
    mut p_cp: *mut opj_cp_t,
) -> OPJ_BOOL {
    unsafe {
        if !p_tcd.tcd_image.tiles.comps.is_null() {
            opj_tcd_free_tile(p_tcd);
        } else {
            p_tcd.tile_comps_owned = None;
        }
        p_tcd.image = p_image;
        p_tcd.cp = p_cp;
        let n = (*p_image).numcomps as usize;
        if n == 0 {
            p_tcd.tcd_image.tiles.comps = std::ptr::null_mut::<opj_tcd_tilecomp_t>();
            p_tcd.tile_comps_owned = None;
        } else {
            let mut v: Vec<opj_tcd_tilecomp_t> = (0..n)
                .map(|_| core::mem::zeroed::<opj_tcd_tilecomp_t>())
                .collect();
            p_tcd.tcd_image.tiles.comps = v.as_mut_ptr();
            p_tcd.tile_comps_owned = Some(v);
        }
        p_tcd.tcd_image.tiles.numcomps = (*p_image).numcomps;
        p_tcd.tp_pos = if !(*p_cp).m_specific_param.is_decoder() {
            (*p_cp).m_specific_param.enc().m_tp_pos
        } else {
            0
        };
        1i32
    }
}

pub(crate) fn opj_alloc_tile_component_data(mut l_tilec: *mut opj_tcd_tilecomp_t) -> OPJ_BOOL {
    unsafe {
        if (*l_tilec).data.is_null()
            || (*l_tilec).data_size_needed > (*l_tilec).data_size && (*l_tilec).ownsData == 0i32
        {
            (*l_tilec).data = opj_image_data_alloc((*l_tilec).data_size_needed) as *mut OPJ_INT32;
            if (*l_tilec).data.is_null() && (*l_tilec).data_size_needed != 0 {
                return 0i32;
            }
            /*fprintf(stderr, "tAllocate data of tilec (int): %d x OPJ_UINT32n",l_data_size);*/
            (*l_tilec).data_size = (*l_tilec).data_size_needed;
            (*l_tilec).ownsData = 1i32
        } else if (*l_tilec).data_size_needed > (*l_tilec).data_size {
            /* We don't need to keep old data */
            opj_image_data_free((*l_tilec).data as *mut core::ffi::c_void);
            (*l_tilec).data = opj_image_data_alloc((*l_tilec).data_size_needed) as *mut OPJ_INT32;
            if (*l_tilec).data.is_null() {
                (*l_tilec).data_size = 0i32 as size_t;
                (*l_tilec).data_size_needed = 0i32 as size_t;
                (*l_tilec).ownsData = 0i32;
                return 0i32;
            }
            /*fprintf(stderr, "tReallocate data of tilec (int): from %d to %d x OPJ_UINT32n", l_tilec->data_size, l_data_size);*/
            (*l_tilec).data_size = (*l_tilec).data_size_needed;
            (*l_tilec).ownsData = 1i32
        }
        1i32
    }
}
/*
 * The copyright in this software is being made available under the 2-clauses
 * BSD License, included below. This software may be subject to other third
 * party and contributor rights, including patent rights, and no such rights
 * are granted under this license.
 *
 * Copyright (c) 2002-2014, Universite catholique de Louvain (UCL), Belgium
 * Copyright (c) 2002-2014, Professor Benoit Macq
 * Copyright (c) 2001-2003, David Janssens
 * Copyright (c) 2002-2003, Yannick Verschueren
 * Copyright (c) 2003-2007, Francois-Olivier Devaux
 * Copyright (c) 2003-2014, Antonin Descampe
 * Copyright (c) 2005, Herve Drolon, FreeImage Team
 * Copyright (c) 2006-2007, Parvatha Elangovan
 * Copyright (c) 2008, 2011-2012, Centre National d'Etudes Spatiales (CNES), FR
 * Copyright (c) 2012, CS Systemes d'Information, France
 * Copyright (c) 2017, IntoPIX SA <support@intopix.com>
 * All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions
 * are met:
 * 1. Redistributions of source code must retain the above copyright
 *    notice, this list of conditions and the following disclaimer.
 * 2. Redistributions in binary form must reproduce the above copyright
 *    notice, this list of conditions and the following disclaimer in the
 *    documentation and/or other materials provided with the distribution.
 *
 * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS `AS IS'
 * AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 * IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 * ARE DISCLAIMED.  IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
 * LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
 * CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
 * SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
 * INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
 * CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
 * ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 * POSSIBILITY OF SUCH DAMAGE.
 */
/* ----------------------------------------------------------------------- */
/* TODO MSD: */
/* *
 * Initializes tile coding/decoding
 */
/* ----------------------------------------------------------------------- */
pub(crate) fn opj_tcd_init_tile(
    mut p_tcd: &mut opj_tcd,
    mut p_tile_no: OPJ_UINT32,
    mut isEncoder: OPJ_BOOL,
    mut sizeof_block: OPJ_SIZE_T,
    mut manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut resno: OPJ_UINT32 = 0;
        let mut bandno: OPJ_UINT32 = 0;
        let mut precno: OPJ_UINT32 = 0;
        let mut cblkno: OPJ_UINT32 = 0;
        let mut l_cp = std::ptr::null_mut::<opj_cp_t>();
        let mut l_res = std::ptr::null_mut::<opj_tcd_resolution_t>();
        let mut l_band = std::ptr::null_mut::<opj_tcd_band_t>();
        let mut l_step_size = std::ptr::null_mut::<opj_stepsize_t>();
        let mut l_current_precinct = std::ptr::null_mut::<opj_tcd_precinct_t>();
        let mut _p: OPJ_UINT32 = 0;
        let mut _q: OPJ_UINT32 = 0;
        let mut l_level_no: OPJ_UINT32 = 0;
        let mut l_pdx: OPJ_UINT32 = 0;
        let mut l_pdy: OPJ_UINT32 = 0;
        let mut l_x0b: OPJ_INT32 = 0;
        let mut l_y0b: OPJ_INT32 = 0;
        let _l_tx0: OPJ_UINT32 = 0;
        let _l_ty0: OPJ_UINT32 = 0;
        /* extent of precincts , top left, bottom right**/
        let mut l_tl_prc_x_start: OPJ_INT32 = 0;
        let mut l_tl_prc_y_start: OPJ_INT32 = 0;
        let mut l_br_prc_x_end: OPJ_INT32 = 0;
        let mut l_br_prc_y_end: OPJ_INT32 = 0;
        /* number of precinct for a resolution */
        let mut l_nb_precincts: OPJ_UINT32 = 0;
        /* room needed to store l_nb_precinct precinct for a resolution */
        let mut l_nb_precinct_size: OPJ_UINT32 = 0;
        /* number of code blocks for a precinct*/
        let mut l_nb_code_blocks: OPJ_UINT32 = 0;
        /* room needed to store l_nb_code_blocks code blocks for a precinct*/
        let mut l_nb_code_blocks_size: OPJ_UINT32 = 0;
        /* size of data for a tile */
        let mut l_data_size: OPJ_UINT32 = 0;
        let Some(ptrs) = opj_tcd_init_tile_envelope(p_tcd, p_tile_no, manager) else {
            return 0i32;
        };
        l_cp = ptrs.cp;
        _p = ptrs.p;
        _q = ptrs.q;
        /*fprintf(stderr, "Tile border = %d,%d,%d,%d\n", l_tile->x0, l_tile->y0,l_tile->x1,l_tile->y1);*/
        /*tile->numcomps = image->numcomps; */
        let numcomps_ti = p_tcd.tcd_image.tiles.numcomps as usize;
        let tile_comps_ti = std::slice::from_raw_parts_mut(ptrs.tilec, numcomps_ti);
        let tccps_ti = std::slice::from_raw_parts_mut(ptrs.tccp, numcomps_ti);
        let image_comps_ti = std::slice::from_raw_parts_mut(ptrs.image_comp, numcomps_ti);
        for (compno, ((tilec_ref, tccp_ref), image_comp_ref)) in tile_comps_ti
            .iter_mut()
            .zip(tccps_ti.iter_mut())
            .zip(image_comps_ti.iter_mut())
            .enumerate()
        {
            let l_tilec = tilec_ref as *mut opj_tcd_tilecomp_t;
            let l_tccp = tccp_ref as *mut opj_tccp_t;
            let l_image_comp = image_comp_ref as *mut opj_image_comp_t;
            /*fprintf(stderr, "compno = %d/%d\n", compno, l_tile->numcomps);*/
            (*l_image_comp).resno_decoded = 0 as OPJ_UINT32;
            /* border of each l_tile component (global) */
            (*l_tilec).x0 =
                opj_int_ceildiv(p_tcd.tcd_image.tiles.x0, (*l_image_comp).dx as OPJ_INT32);
            (*l_tilec).y0 =
                opj_int_ceildiv(p_tcd.tcd_image.tiles.y0, (*l_image_comp).dy as OPJ_INT32);
            (*l_tilec).x1 =
                opj_int_ceildiv(p_tcd.tcd_image.tiles.x1, (*l_image_comp).dx as OPJ_INT32);
            (*l_tilec).y1 =
                opj_int_ceildiv(p_tcd.tcd_image.tiles.y1, (*l_image_comp).dy as OPJ_INT32);
            (*l_tilec).compno = compno as OPJ_UINT32;
            /*fprintf(stderr, "\tTile compo border = %d,%d,%d,%d\n", l_tilec->x0, l_tilec->y0,l_tilec->x1,l_tilec->y1);*/
            (*l_tilec).numresolutions = (*l_tccp).numresolutions;
            let cp_reduce = if (*l_cp).m_specific_param.is_decoder() {
                (*l_cp).m_specific_param.dec().m_reduce
            } else {
                0u32
            };
            if (*l_tccp).numresolutions < cp_reduce {
                (*l_tilec).minimum_num_resolutions = 1 as OPJ_UINT32
            } else {
                (*l_tilec).minimum_num_resolutions =
                    (*l_tccp).numresolutions.wrapping_sub(cp_reduce)
            }
            if isEncoder != 0 {
                let mut l_tile_data_size: OPJ_SIZE_T = 0;
                /* compute l_data_size with overflow check */
                let mut w = ((*l_tilec).x1 - (*l_tilec).x0) as OPJ_SIZE_T;
                let mut h = ((*l_tilec).y1 - (*l_tilec).y0) as OPJ_SIZE_T;
                /* issue 733, l_data_size == 0U, probably something wrong should be checked before getting here */
                if h > 0 && w > (usize::MAX).wrapping_div(h) {
                    event_msg!(
                        manager,
                        EVT_ERROR,
                        "Size of tile data exceeds system limits\n",
                    );
                    return 0i32;
                }
                l_tile_data_size = w.wrapping_mul(h);
                if (usize::MAX).wrapping_div(core::mem::size_of::<OPJ_UINT32>()) < l_tile_data_size
                {
                    event_msg!(
                        manager,
                        EVT_ERROR,
                        "Size of tile data exceeds system limits\n",
                    );
                    return 0i32;
                }
                l_tile_data_size =
                    l_tile_data_size.wrapping_mul(core::mem::size_of::<OPJ_UINT32>());
                (*l_tilec).data_size_needed = l_tile_data_size
            }
            l_data_size = (*l_tilec)
                .numresolutions
                .wrapping_mul(core::mem::size_of::<opj_tcd_resolution_t>() as OPJ_UINT32);
            opj_image_data_free((*l_tilec).data_win as *mut core::ffi::c_void);
            (*l_tilec).data_win = std::ptr::null_mut::<OPJ_INT32>();
            (*l_tilec).win_x0 = 0 as OPJ_UINT32;
            (*l_tilec).win_y0 = 0 as OPJ_UINT32;
            (*l_tilec).win_x1 = 0 as OPJ_UINT32;
            (*l_tilec).win_y1 = 0 as OPJ_UINT32;
            if (*l_tilec).resolutions.is_null() {
                (*l_tilec).resolutions =
                    opj_malloc(l_data_size as size_t) as *mut opj_tcd_resolution_t;
                if (*l_tilec).resolutions.is_null() {
                    return 0i32;
                }
                /*fprintf(stderr, "\tAllocate resolutions of tilec (opj_tcd_resolution_t): %d\n",l_data_size);*/
                (*l_tilec).resolutions_size = l_data_size;
                memset(
                    (*l_tilec).resolutions as *mut core::ffi::c_void,
                    0i32,
                    l_data_size as usize,
                );
            } else if l_data_size > (*l_tilec).resolutions_size {
                let mut new_resolutions = opj_realloc(
                    (*l_tilec).resolutions as *mut core::ffi::c_void,
                    l_data_size as size_t,
                ) as *mut opj_tcd_resolution_t;
                if new_resolutions.is_null() {
                    event_msg!(
                        manager,
                        EVT_ERROR,
                        "Not enough memory for tile resolutions\n",
                    );
                    opj_free((*l_tilec).resolutions as *mut core::ffi::c_void);
                    (*l_tilec).resolutions = std::ptr::null_mut::<opj_tcd_resolution_t>();
                    (*l_tilec).resolutions_size = 0 as OPJ_UINT32;
                    return 0i32;
                }
                (*l_tilec).resolutions = new_resolutions;
                /*fprintf(stderr, "\tReallocate data of tilec (int): from %d to %d x OPJ_UINT32\n", l_tilec->resolutions_size, l_data_size);*/
                memset(
                    ((*l_tilec).resolutions as *mut OPJ_BYTE)
                        .offset((*l_tilec).resolutions_size as isize)
                        as *mut core::ffi::c_void,
                    0i32,
                    l_data_size.wrapping_sub((*l_tilec).resolutions_size) as usize,
                );
                (*l_tilec).resolutions_size = l_data_size
            }
            l_level_no = (*l_tilec).numresolutions;
            l_res = (*l_tilec).resolutions;
            l_step_size = (*l_tccp).stepsizes.as_mut_ptr();
            /*fprintf(stderr, "\tlevel_no=%d\n",l_level_no);*/
            resno = 0 as OPJ_UINT32; /* resno */
            while resno < (*l_tilec).numresolutions {
                /*fprintf(stderr, "\t\tresno = %d/%d\n", resno, l_tilec->numresolutions);*/
                let mut tlcbgxstart: OPJ_INT32 = 0;
                let mut tlcbgystart: OPJ_INT32 = 0;
                let mut cbgwidthexpn: OPJ_UINT32 = 0;
                let mut cbgheightexpn: OPJ_UINT32 = 0;
                let mut cblkwidthexpn: OPJ_UINT32 = 0;
                let mut cblkheightexpn: OPJ_UINT32 = 0;
                l_level_no = l_level_no.wrapping_sub(1);
                /*, brcbgxend, brcbgyend*/
                (*l_res).x0 = opj_int_ceildivpow2((*l_tilec).x0, l_level_no as OPJ_INT32);
                (*l_res).y0 = opj_int_ceildivpow2((*l_tilec).y0, l_level_no as OPJ_INT32);
                (*l_res).x1 = opj_int_ceildivpow2((*l_tilec).x1, l_level_no as OPJ_INT32);
                (*l_res).y1 = opj_int_ceildivpow2((*l_tilec).y1, l_level_no as OPJ_INT32);
                l_pdx = (*l_tccp).prcw[resno as usize];
                l_pdy = (*l_tccp).prch[resno as usize];
                l_tl_prc_x_start = opj_int_floordivpow2((*l_res).x0, l_pdx as OPJ_INT32) << l_pdx;
                l_tl_prc_y_start = opj_int_floordivpow2((*l_res).y0, l_pdy as OPJ_INT32) << l_pdy;
                let mut tmp =
                    (opj_int_ceildivpow2((*l_res).x1, l_pdx as OPJ_INT32) as OPJ_UINT32) << l_pdx;
                if tmp > 2147483647 as OPJ_UINT32 {
                    event_msg!(manager, EVT_ERROR, "Integer overflow\n",);
                    return 0i32;
                }
                l_br_prc_x_end = tmp as OPJ_INT32;
                let mut tmp_0 =
                    (opj_int_ceildivpow2((*l_res).y1, l_pdy as OPJ_INT32) as OPJ_UINT32) << l_pdy;
                if tmp_0 > 2147483647 as OPJ_UINT32 {
                    event_msg!(manager, EVT_ERROR, "Integer overflow\n",);
                    return 0i32;
                }
                l_br_prc_y_end = tmp_0 as OPJ_INT32;
                (*l_res).pw = if (*l_res).x0 == (*l_res).x1 {
                    0u32
                } else {
                    ((l_br_prc_x_end - l_tl_prc_x_start) >> l_pdx) as OPJ_UINT32
                };
                (*l_res).ph = if (*l_res).y0 == (*l_res).y1 {
                    0u32
                } else {
                    ((l_br_prc_y_end - l_tl_prc_y_start) >> l_pdy) as OPJ_UINT32
                };
                if (*l_res).pw != 0u32
                    && (-(1i32) as OPJ_UINT32).wrapping_div((*l_res).pw) < (*l_res).ph
                {
                    event_msg!(
                        manager,
                        EVT_ERROR,
                        "Size of tile data exceeds system limits\n",
                    );
                    return 0i32;
                }
                l_nb_precincts = (*l_res).pw.wrapping_mul((*l_res).ph);
                if (-(1i32) as OPJ_UINT32)
                    .wrapping_div(core::mem::size_of::<opj_tcd_precinct_t>() as OPJ_UINT32)
                    < l_nb_precincts
                {
                    event_msg!(
                        manager,
                        EVT_ERROR,
                        "Size of tile data exceeds system limits\n",
                    );
                    return 0i32;
                }
                l_nb_precinct_size = l_nb_precincts
                    .wrapping_mul(core::mem::size_of::<opj_tcd_precinct_t>() as OPJ_UINT32);
                if resno == 0u32 {
                    tlcbgxstart = l_tl_prc_x_start;
                    tlcbgystart = l_tl_prc_y_start;
                    /* border for each resolution level (global) */
                    /*fprintf(stderr, "\t\t\tres_x0= %d, res_y0 =%d, res_x1=%d, res_y1=%d\n", l_res->x0, l_res->y0, l_res->x1, l_res->y1);*/
                    /* p. 35, table A-23, ISO/IEC FDIS154444-1 : 2000 (18 august 2000) */
                    /*fprintf(stderr, "\t\t\tpdx=%d, pdy=%d\n", l_pdx, l_pdy);*/
                    /* p. 64, B.6, ISO/IEC FDIS15444-1 : 2000 (18 august 2000)  */
                    /*fprintf(stderr, "\t\t\tprc_x_start=%d, prc_y_start=%d, br_prc_x_end=%d, br_prc_y_end=%d \n", l_tl_prc_x_start, l_tl_prc_y_start, l_br_prc_x_end ,l_br_prc_y_end );*/
                    /*fprintf(stderr, "\t\t\tres_pw=%d, res_ph=%d\n", l_res->pw, l_res->ph );*/
                    /*brcbgxend = l_br_prc_x_end;*/
                    /* brcbgyend = l_br_prc_y_end;*/
                    cbgwidthexpn = l_pdx;
                    cbgheightexpn = l_pdy;
                    (*l_res).numbands = 1 as OPJ_UINT32
                } else {
                    tlcbgxstart = opj_int_ceildivpow2(l_tl_prc_x_start, 1i32);
                    tlcbgystart = opj_int_ceildivpow2(l_tl_prc_y_start, 1i32);
                    /*brcbgxend = opj_int_ceildivpow2(l_br_prc_x_end, 1);*/
                    /*brcbgyend = opj_int_ceildivpow2(l_br_prc_y_end, 1);*/
                    cbgwidthexpn = l_pdx.wrapping_sub(1u32); /* bandno */
                    cbgheightexpn = l_pdy.wrapping_sub(1u32);
                    (*l_res).numbands = 3 as OPJ_UINT32
                }
                cblkwidthexpn = opj_uint_min((*l_tccp).cblkw, cbgwidthexpn);
                cblkheightexpn = opj_uint_min((*l_tccp).cblkh, cbgheightexpn);
                l_band = (*l_res).bands.as_mut_ptr();
                let mut current_block_246: u64;
                bandno = 0 as OPJ_UINT32;
                while bandno < (*l_res).numbands {
                    /*fprintf(stderr, "\t\t\tband_no=%d/%d\n", bandno, l_res->numbands );*/
                    if resno == 0u32 {
                        (*l_band).bandno = 0 as OPJ_UINT32;
                        (*l_band).x0 = opj_int_ceildivpow2((*l_tilec).x0, l_level_no as OPJ_INT32);
                        (*l_band).y0 = opj_int_ceildivpow2((*l_tilec).y0, l_level_no as OPJ_INT32);
                        (*l_band).x1 = opj_int_ceildivpow2((*l_tilec).x1, l_level_no as OPJ_INT32);
                        (*l_band).y1 = opj_int_ceildivpow2((*l_tilec).y1, l_level_no as OPJ_INT32)
                    } else {
                        (*l_band).bandno = bandno.wrapping_add(1u32);
                        /* x0b = 1 if bandno = 1 or 3 */
                        l_x0b = ((*l_band).bandno & 1u32) as OPJ_INT32;
                        /* y0b = 1 if bandno = 2 or 3 */
                        l_y0b = ((*l_band).bandno >> 1i32) as OPJ_INT32;
                        /* l_band border (global) */
                        (*l_band).x0 = opj_int64_ceildivpow2(
                            (*l_tilec).x0 as i64 - ((l_x0b as OPJ_INT64) << l_level_no),
                            l_level_no.wrapping_add(1u32) as OPJ_INT32,
                        );
                        (*l_band).y0 = opj_int64_ceildivpow2(
                            (*l_tilec).y0 as i64 - ((l_y0b as OPJ_INT64) << l_level_no),
                            l_level_no.wrapping_add(1u32) as OPJ_INT32,
                        );
                        (*l_band).x1 = opj_int64_ceildivpow2(
                            (*l_tilec).x1 as i64 - ((l_x0b as OPJ_INT64) << l_level_no),
                            l_level_no.wrapping_add(1u32) as OPJ_INT32,
                        );
                        (*l_band).y1 = opj_int64_ceildivpow2(
                            (*l_tilec).y1 as i64 - ((l_y0b as OPJ_INT64) << l_level_no),
                            l_level_no.wrapping_add(1u32) as OPJ_INT32,
                        )
                    }
                    if isEncoder != 0 {
                        /* precno */
                        /* Skip empty bands */
                        if opj_tcd_is_band_empty(l_band) != 0 {
                            current_block_246 = 10357520176418200368;
                        } else {
                            current_block_246 = 13895078145312174667;
                        }
                    } else {
                        current_block_246 = 13895078145312174667;
                    }
                    match current_block_246 {
                        13895078145312174667 => {
                            /* Table E-1 - Sub-band gains */
                            /* BUG_WEIRD_TWO_INVK (look for this identifier in dwt.c): */
                            /* the test (!isEncoder && l_tccp->qmfbid == 0) is strongly */
                            /* linked to the use of two_invK instead of invK */
                            let log2_gain = if isEncoder == 0 && (*l_tccp).qmfbid == 0u32 {
                                0i32
                            } else if (*l_band).bandno == 0u32 {
                                0i32
                            } else if (*l_band).bandno == 3u32 {
                                2i32
                            } else {
                                1i32
                            };
                            /* Nominal dynamic range. Equation E-4 */
                            let Rb = (*l_image_comp).prec as OPJ_INT32 + log2_gain;
                            /* Delta_b value of Equation E-3 in "E.1 Inverse quantization
                             * procedure" of the standard */
                            (*l_band).stepsize = ((1.0f64
                                + (*l_step_size).mant as core::ffi::c_double / 2048.0f64)
                                * pow(2.0f64, (Rb - (*l_step_size).expn) as core::ffi::c_double))
                                as OPJ_FLOAT32;
                            /* Mb value of Equation E-2 in "E.1 Inverse quantization
                             * procedure" of the standard */
                            (*l_band).numbps =
                                (*l_step_size).expn + (*l_tccp).numgbits as OPJ_INT32 - 1i32;
                            if (*l_band).precincts.is_null() && l_nb_precincts > 0u32 {
                                (*l_band).precincts = opj_malloc(l_nb_precinct_size as size_t)
                                    as *mut opj_tcd_precinct_t;
                                if (*l_band).precincts.is_null() {
                                    event_msg!(
                                        manager,
                                        EVT_ERROR,
                                        "Not enough memory to handle band precints\n",
                                    );
                                    return 0i32;
                                }
                                /*fprintf(stderr, "\t\t\t\tAllocate precincts of a band (opj_tcd_precinct_t): %d\n",l_nb_precinct_size);     */
                                memset(
                                    (*l_band).precincts as *mut core::ffi::c_void,
                                    0i32,
                                    l_nb_precinct_size as usize,
                                );
                                (*l_band).precincts_data_size = l_nb_precinct_size
                            } else if (*l_band).precincts_data_size < l_nb_precinct_size {
                                let mut new_precincts = opj_realloc(
                                    (*l_band).precincts as *mut core::ffi::c_void,
                                    l_nb_precinct_size as size_t,
                                )
                                    as *mut opj_tcd_precinct_t;
                                if new_precincts.is_null() {
                                    event_msg!(
                                        manager,
                                        EVT_ERROR,
                                        "Not enough memory to handle band precints\n",
                                    );
                                    opj_free((*l_band).precincts as *mut core::ffi::c_void);
                                    (*l_band).precincts =
                                        std::ptr::null_mut::<opj_tcd_precinct_t>();
                                    (*l_band).precincts_data_size = 0 as OPJ_UINT32;
                                    return 0i32;
                                }
                                (*l_band).precincts = new_precincts;
                                /*fprintf(stderr, "\t\t\t\tReallocate precincts of a band (opj_tcd_precinct_t): from %d to %d\n",l_band->precincts_data_size, l_nb_precinct_size);*/
                                memset(
                                    ((*l_band).precincts as *mut OPJ_BYTE)
                                        .offset((*l_band).precincts_data_size as isize)
                                        as *mut core::ffi::c_void,
                                    0i32,
                                    l_nb_precinct_size.wrapping_sub((*l_band).precincts_data_size)
                                        as usize,
                                );
                                (*l_band).precincts_data_size = l_nb_precinct_size
                            }
                            l_current_precinct = (*l_band).precincts;
                            precno = 0 as OPJ_UINT32;
                            while precno < l_nb_precincts {
                                let mut tlcblkxstart: OPJ_INT32 = 0;
                                let mut tlcblkystart: OPJ_INT32 = 0;
                                let mut brcblkxend: OPJ_INT32 = 0;
                                let mut brcblkyend: OPJ_INT32 = 0;
                                let mut cbgxstart = tlcbgxstart
                                    + precno.wrapping_rem((*l_res).pw) as OPJ_INT32
                                        * ((1i32) << cbgwidthexpn);
                                let mut cbgystart = tlcbgystart
                                    + precno.wrapping_div((*l_res).pw) as OPJ_INT32
                                        * ((1i32) << cbgheightexpn);
                                let mut cbgxend = cbgxstart + ((1i32) << cbgwidthexpn);
                                let mut cbgyend = cbgystart + ((1i32) << cbgheightexpn);
                                /*fprintf(stderr, "\t precno=%d; bandno=%d, resno=%d; compno=%d\n", precno, bandno , resno, compno);*/
                                /*fprintf(stderr, "\t tlcbgxstart(=%d) + (precno(=%d) percent res->pw(=%d)) * (1 << cbgwidthexpn(=%d)) \n",tlcbgxstart,precno,l_res->pw,cbgwidthexpn);*/
                                /* precinct size (global) */
                                /*fprintf(stderr, "\t cbgxstart=%d, l_band->x0 = %d \n",cbgxstart, l_band->x0);*/
                                (*l_current_precinct).x0 = opj_int_max(cbgxstart, (*l_band).x0);
                                (*l_current_precinct).y0 = opj_int_max(cbgystart, (*l_band).y0);
                                (*l_current_precinct).x1 = opj_int_min(cbgxend, (*l_band).x1);
                                (*l_current_precinct).y1 = opj_int_min(cbgyend, (*l_band).y1);
                                /*fprintf(stderr, "\t prc_x0=%d; prc_y0=%d, prc_x1=%d; prc_y1=%d\n",l_current_precinct->x0, l_current_precinct->y0 ,l_current_precinct->x1, l_current_precinct->y1);*/
                                tlcblkxstart = opj_int_floordivpow2(
                                    (*l_current_precinct).x0,
                                    cblkwidthexpn as OPJ_INT32,
                                ) << cblkwidthexpn;
                                /*fprintf(stderr, "\t tlcblkxstart =%d\n",tlcblkxstart );*/
                                tlcblkystart = opj_int_floordivpow2(
                                    (*l_current_precinct).y0,
                                    cblkheightexpn as OPJ_INT32,
                                ) << cblkheightexpn;
                                /*fprintf(stderr, "\t tlcblkystart =%d\n",tlcblkystart );*/
                                brcblkxend = opj_int_ceildivpow2(
                                    (*l_current_precinct).x1,
                                    cblkwidthexpn as OPJ_INT32,
                                ) << cblkwidthexpn;
                                /*fprintf(stderr, "\t brcblkxend =%d\n",brcblkxend );*/
                                brcblkyend = opj_int_ceildivpow2(
                                    (*l_current_precinct).y1,
                                    cblkheightexpn as OPJ_INT32,
                                ) << cblkheightexpn;
                                /*fprintf(stderr, "\t brcblkyend =%d\n",brcblkyend );*/
                                (*l_current_precinct).cw =
                                    ((brcblkxend - tlcblkxstart) >> cblkwidthexpn) as OPJ_UINT32;
                                (*l_current_precinct).ch =
                                    ((brcblkyend - tlcblkystart) >> cblkheightexpn) as OPJ_UINT32;
                                l_nb_code_blocks = (*l_current_precinct)
                                    .cw
                                    .wrapping_mul((*l_current_precinct).ch);
                                /*fprintf(stderr, "\t\t\t\t precinct_cw = %d x recinct_ch = %d\n",l_current_precinct->cw, l_current_precinct->ch);      */
                                if (-(1i32) as OPJ_UINT32).wrapping_div(sizeof_block as OPJ_UINT32)
                                    < l_nb_code_blocks
                                {
                                    event_msg!(
                                        manager,
                                        EVT_ERROR,
                                        "Size of code block data exceeds system limits\n",
                                    );
                                    return 0i32;
                                }
                                l_nb_code_blocks_size =
                                    l_nb_code_blocks.wrapping_mul(sizeof_block as OPJ_UINT32);
                                if (*l_current_precinct).cblks.blocks.is_null()
                                    && l_nb_code_blocks > 0u32
                                {
                                    (*l_current_precinct).cblks.blocks =
                                        opj_malloc(l_nb_code_blocks_size as size_t);
                                    if (*l_current_precinct).cblks.blocks.is_null() {
                                        return 0i32;
                                    }
                                    /*fprintf(stderr, "\t\t\t\tAllocate cblks of a precinct (opj_tcd_cblk_dec_t): %d\n",l_nb_code_blocks_size);*/
                                    memset(
                                        (*l_current_precinct).cblks.blocks,
                                        0i32,
                                        l_nb_code_blocks_size as usize,
                                    );
                                    (*l_current_precinct).block_size = l_nb_code_blocks_size
                                } else if l_nb_code_blocks_size > (*l_current_precinct).block_size {
                                    let mut new_blocks = opj_realloc(
                                        (*l_current_precinct).cblks.blocks,
                                        l_nb_code_blocks_size as size_t,
                                    );
                                    if new_blocks.is_null() {
                                        opj_free((*l_current_precinct).cblks.blocks);
                                        (*l_current_precinct).cblks.blocks =
                                            std::ptr::null_mut::<core::ffi::c_void>();
                                        (*l_current_precinct).block_size = 0 as OPJ_UINT32;
                                        event_msg!(
                      manager,
                      EVT_ERROR,
                      "Not enough memory for current precinct codeblock element\n",
                    );
                                        return 0i32;
                                    }
                                    (*l_current_precinct).cblks.blocks = new_blocks;
                                    /*fprintf(stderr, "\t\t\t\tReallocate cblks of a precinct (opj_tcd_cblk_dec_t): from %d to %d\n",l_current_precinct->block_size, l_nb_code_blocks_size);     */
                                    memset(
                                        ((*l_current_precinct).cblks.blocks as *mut OPJ_BYTE)
                                            .offset((*l_current_precinct).block_size as isize)
                                            as *mut core::ffi::c_void,
                                        0i32,
                                        l_nb_code_blocks_size
                                            .wrapping_sub((*l_current_precinct).block_size)
                                            as usize,
                                    );
                                    (*l_current_precinct).block_size = l_nb_code_blocks_size
                                }
                                if (*l_current_precinct).incltree.is_null() {
                                    (*l_current_precinct).incltree = opj_tgt_create(
                                        (*l_current_precinct).cw,
                                        (*l_current_precinct).ch,
                                        manager,
                                    )
                                } else {
                                    (*l_current_precinct).incltree = opj_tgt_init(
                                        (*l_current_precinct).incltree,
                                        (*l_current_precinct).cw,
                                        (*l_current_precinct).ch,
                                        manager,
                                    )
                                }
                                if (*l_current_precinct).imsbtree.is_null() {
                                    (*l_current_precinct).imsbtree = opj_tgt_create(
                                        (*l_current_precinct).cw,
                                        (*l_current_precinct).ch,
                                        manager,
                                    )
                                } else {
                                    (*l_current_precinct).imsbtree = opj_tgt_init(
                                        (*l_current_precinct).imsbtree,
                                        (*l_current_precinct).cw,
                                        (*l_current_precinct).ch,
                                        manager,
                                    )
                                }
                                cblkno = 0 as OPJ_UINT32;
                                while cblkno < l_nb_code_blocks {
                                    let mut cblkxstart = tlcblkxstart
                                        + cblkno.wrapping_rem((*l_current_precinct).cw)
                                            as OPJ_INT32
                                            * ((1i32) << cblkwidthexpn);
                                    let mut cblkystart = tlcblkystart
                                        + cblkno.wrapping_div((*l_current_precinct).cw)
                                            as OPJ_INT32
                                            * ((1i32) << cblkheightexpn);
                                    let mut cblkxend = cblkxstart + ((1i32) << cblkwidthexpn);
                                    let mut cblkyend = cblkystart + ((1i32) << cblkheightexpn);
                                    if isEncoder != 0 {
                                        let mut l_code_block =
                                            (*l_current_precinct).cblks.enc.offset(cblkno as isize);
                                        if opj_tcd_code_block_enc_allocate(l_code_block) == 0 {
                                            return 0i32;
                                        }
                                        /* code-block size (global) */
                                        (*l_code_block).x0 =
                                            opj_int_max(cblkxstart, (*l_current_precinct).x0);
                                        (*l_code_block).y0 =
                                            opj_int_max(cblkystart, (*l_current_precinct).y0);
                                        (*l_code_block).x1 =
                                            opj_int_min(cblkxend, (*l_current_precinct).x1);
                                        (*l_code_block).y1 =
                                            opj_int_min(cblkyend, (*l_current_precinct).y1);
                                        if opj_tcd_code_block_enc_allocate_data(l_code_block) == 0 {
                                            return 0i32;
                                        }
                                    } else {
                                        let mut l_code_block_0 =
                                            (*l_current_precinct).cblks.dec.offset(cblkno as isize);
                                        if opj_tcd_code_block_dec_allocate(l_code_block_0) == 0 {
                                            return 0i32;
                                        }
                                        /* code-block size (global) */
                                        (*l_code_block_0).x0 =
                                            opj_int_max(cblkxstart, (*l_current_precinct).x0);
                                        (*l_code_block_0).y0 =
                                            opj_int_max(cblkystart, (*l_current_precinct).y0);
                                        (*l_code_block_0).x1 =
                                            opj_int_min(cblkxend, (*l_current_precinct).x1);
                                        (*l_code_block_0).y1 =
                                            opj_int_min(cblkyend, (*l_current_precinct).y1)
                                    }
                                    cblkno += 1;
                                }
                                l_current_precinct = l_current_precinct.offset(1);
                                precno += 1;
                            }
                        }
                        _ => {}
                    }
                    /* Do not zero l_band->precints to avoid leaks */
                    /* but make sure we don't use it later, since */
                    /* it will point to precincts of previous bands... */
                    bandno = bandno.wrapping_add(1);
                    l_band = l_band.offset(1);
                    l_step_size = l_step_size.offset(1)
                }
                l_res = l_res.offset(1);
                resno += 1;
            }
        }
        1i32
    }
}

pub(crate) fn opj_tcd_init_encode_tile(
    mut p_tcd: &mut opj_tcd,
    mut p_tile_no: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    opj_tcd_init_tile(
        p_tcd,
        p_tile_no,
        1i32,
        core::mem::size_of::<opj_tcd_cblk_enc_t>(),
        p_manager,
    )
}

pub(crate) fn opj_tcd_init_decode_tile(
    mut p_tcd: &mut opj_tcd,
    mut p_tile_no: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    opj_tcd_init_tile(
        p_tcd,
        p_tile_no,
        0i32,
        core::mem::size_of::<opj_tcd_cblk_dec_t>(),
        p_manager,
    )
}
