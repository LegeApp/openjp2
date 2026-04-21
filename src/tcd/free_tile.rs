use crate::coders::tgt::*;
use crate::malloc::*;
use crate::openjpeg::*;

use super::cblk::{opj_tcd_code_block_dec_deallocate, opj_tcd_code_block_enc_deallocate};

pub(super) fn opj_tcd_free_tile(mut p_tcd: &mut opj_tcd) {
    unsafe {
        let mut compno: OPJ_UINT32 = 0; /* for (resno */
        let mut resno: OPJ_UINT32 = 0;
        let mut bandno: OPJ_UINT32 = 0;
        let mut precno: OPJ_UINT32 = 0;
        let mut l_tile_comp = std::ptr::null_mut::<opj_tcd_tilecomp_t>();
        let mut l_res = std::ptr::null_mut::<opj_tcd_resolution_t>();
        let mut l_band = std::ptr::null_mut::<opj_tcd_band_t>();
        let mut l_precinct = std::ptr::null_mut::<opj_tcd_precinct_t>();
        let mut l_nb_resolutions: OPJ_UINT32 = 0;
        let mut l_nb_precincts: OPJ_UINT32 = 0;
        let l_tcd_code_block_deallocate = if p_tcd.m_is_decoder {
            opj_tcd_code_block_dec_deallocate
        } else {
            opj_tcd_code_block_enc_deallocate
        };
        l_tile_comp = p_tcd.tcd_image.tiles.comps;
        compno = 0 as OPJ_UINT32;
        while compno < p_tcd.tcd_image.tiles.numcomps {
            l_res = (*l_tile_comp).resolutions;
            if !l_res.is_null() {
                l_nb_resolutions = (*l_tile_comp)
                    .resolutions_size
                    .wrapping_div(core::mem::size_of::<opj_tcd_resolution_t>() as OPJ_UINT32);
                resno = 0 as OPJ_UINT32;
                while resno < l_nb_resolutions {
                    l_band = (*l_res).bands.as_mut_ptr();
                    bandno = 0 as OPJ_UINT32;
                    while bandno < 3u32 {
                        l_precinct = (*l_band).precincts;
                        if !l_precinct.is_null() {
                            l_nb_precincts =
                                (*l_band)
                                    .precincts_data_size
                                    .wrapping_div(
                                        core::mem::size_of::<opj_tcd_precinct_t>() as OPJ_UINT32
                                    );
                            precno = 0 as OPJ_UINT32;
                            while precno < l_nb_precincts {
                                opj_tgt_destroy((*l_precinct).incltree);
                                (*l_precinct).incltree = std::ptr::null_mut::<opj_tgt_tree_t>();
                                opj_tgt_destroy((*l_precinct).imsbtree);
                                (*l_precinct).imsbtree = std::ptr::null_mut::<opj_tgt_tree_t>();
                                l_tcd_code_block_deallocate(l_precinct);
                                l_precinct = l_precinct.offset(1);
                                precno += 1;
                            }
                            opj_free((*l_band).precincts as *mut core::ffi::c_void);
                            (*l_band).precincts = std::ptr::null_mut::<opj_tcd_precinct_t>()
                        }
                        l_band = l_band.offset(1);
                        bandno += 1;
                    }
                    l_res = l_res.offset(1);
                    resno += 1;
                }
                opj_free((*l_tile_comp).resolutions as *mut core::ffi::c_void);
                (*l_tile_comp).resolutions = std::ptr::null_mut::<opj_tcd_resolution_t>()
            }
            if (*l_tile_comp).ownsData != 0 && !(*l_tile_comp).data.is_null() {
                opj_image_data_free((*l_tile_comp).data as *mut core::ffi::c_void);
                (*l_tile_comp).data = std::ptr::null_mut::<OPJ_INT32>();
                (*l_tile_comp).ownsData = 0i32;
                (*l_tile_comp).data_size = 0i32 as size_t;
                (*l_tile_comp).data_size_needed = 0i32 as size_t
            }
            opj_image_data_free((*l_tile_comp).data_win as *mut core::ffi::c_void);
            l_tile_comp = l_tile_comp.offset(1);
            compno += 1;
        }
        p_tcd.tile_comps_owned = None;
        p_tcd.tcd_image.tiles.comps = std::ptr::null_mut::<opj_tcd_tilecomp_t>();
    }
}
