use crate::coders::tgt::*;
use crate::openjpeg::*;

use super::cblk::{opj_tcd_code_block_dec_deallocate, opj_tcd_code_block_enc_deallocate};

pub(super) fn opj_tcd_free_tile(mut p_tcd: &mut opj_tcd) {
    unsafe {
        let l_tcd_code_block_deallocate = if p_tcd.m_is_decoder {
            opj_tcd_code_block_dec_deallocate
        } else {
            opj_tcd_code_block_enc_deallocate
        };
        for l_tile_comp in p_tcd.tcd_image.tiles.comps_slice_mut().iter_mut() {
            for l_res in l_tile_comp.resolutions_slice_mut().iter_mut() {
                for l_band in l_res.bands.iter_mut() {
                    for l_precinct in l_band.precincts_slice_mut().iter_mut() {
                        opj_tgt_destroy(l_precinct.incltree);
                        l_precinct.incltree = std::ptr::null_mut::<opj_tgt_tree_t>();
                        opj_tgt_destroy(l_precinct.imsbtree);
                        l_precinct.imsbtree = std::ptr::null_mut::<opj_tgt_tree_t>();
                        l_tcd_code_block_deallocate(l_precinct);
                    }
                    l_band.precincts_owned.clear();
                    l_band.refresh_precinct_ptr();
                    l_band.precincts = std::ptr::null_mut::<opj_tcd_precinct_t>();
                }
            }
            l_tile_comp.resolutions_owned.clear();
            l_tile_comp.refresh_resolution_ptr();
            l_tile_comp.resolutions = std::ptr::null_mut::<opj_tcd_resolution_t>();
            if l_tile_comp.ownsData != 0 && !l_tile_comp.data.is_null() {
                opj_image_data_free(l_tile_comp.data as *mut core::ffi::c_void);
                l_tile_comp.data = std::ptr::null_mut::<OPJ_INT32>();
                l_tile_comp.ownsData = 0i32;
                l_tile_comp.data_size = 0i32 as size_t;
                l_tile_comp.data_size_needed = 0i32 as size_t
            }
            opj_image_data_free(l_tile_comp.data_win as *mut core::ffi::c_void);
            l_tile_comp.data_win = std::ptr::null_mut::<OPJ_INT32>();
        }
        p_tcd.tile_comps_owned = None;
        p_tcd.tcd_image.tiles.comps = std::ptr::null_mut::<opj_tcd_tilecomp_t>();
    }
}
