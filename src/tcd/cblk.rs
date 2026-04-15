//! Code-block allocation, teardown, and decoded tile size helpers.

use alloc::vec::Vec;
use crate::malloc::*;
use crate::openjpeg::*;

extern "C" {
    fn memset(_: *mut core::ffi::c_void, _: core::ffi::c_int, _: usize) -> *mut core::ffi::c_void;
}

use super::{TCD_ENC_CBLK_LAYERS_CAP, TCD_ENC_CBLK_PASSES_CAP};

pub(super) fn opj_tcd_code_block_enc_allocate(
    mut p_code_block: *mut opj_tcd_cblk_enc_t,
) -> OPJ_BOOL {
    unsafe {
        if (*p_code_block).layers.is_null() {
            let mut v: Vec<opj_tcd_layer_t> = (0..TCD_ENC_CBLK_LAYERS_CAP)
                .map(|_| core::mem::zeroed::<opj_tcd_layer_t>())
                .collect();
            let p = v.as_mut_ptr();
            core::mem::forget(v);
            (*p_code_block).layers = p;
        }
        if (*p_code_block).passes.is_null() {
            let mut v: Vec<opj_tcd_pass_t> = (0..TCD_ENC_CBLK_PASSES_CAP)
                .map(|_| core::mem::zeroed::<opj_tcd_pass_t>())
                .collect();
            let p = v.as_mut_ptr();
            core::mem::forget(v);
            (*p_code_block).passes = p;
        }
        1i32
    }
}
/* *
 * Allocates data for an encoding code block
 */
/* *
 * Allocates data memory for an encoding code block.
 */
pub(super) fn opj_tcd_code_block_enc_allocate_data(
    mut p_code_block: *mut opj_tcd_cblk_enc_t,
) -> OPJ_BOOL {
    unsafe {
        let mut l_data_size: OPJ_UINT32 = 0;
        /* +1 is needed for https://github.com/uclouvain/openjpeg/issues/835 */
        /* and actually +2 required for https://github.com/uclouvain/openjpeg/issues/982 */
        /* and +7 for https://github.com/uclouvain/openjpeg/issues/1283 (-M 3) */
        /* and +26 for https://github.com/uclouvain/openjpeg/issues/1283 (-M 7) */
        /* and +28 for https://github.com/uclouvain/openjpeg/issues/1283 (-M 44) */
        /* and +33 for https://github.com/uclouvain/openjpeg/issues/1283 (-M 4) */
        /* and +63 for https://github.com/uclouvain/openjpeg/issues/1283 (-M 4 -IMF 2K) */
        /* and +74 for https://github.com/uclouvain/openjpeg/issues/1283 (-M 4 -n 8 -s 7,7 -I) */
        /* TODO: is there a theoretical upper-bound for the compressed code */
        /* block size ? */
        l_data_size = (74u32).wrapping_add(
            (((*p_code_block).x1 - (*p_code_block).x0)
                * ((*p_code_block).y1 - (*p_code_block).y0)
                * core::mem::size_of::<OPJ_UINT32>() as OPJ_INT32) as OPJ_UINT32,
        );
        if l_data_size > (*p_code_block).data_size {
            if !(*p_code_block).data.is_null() {
                /* We refer to data - 1 since below we incremented it */
                opj_free((*p_code_block).data.offset(-1) as *mut core::ffi::c_void);
            }
            (*p_code_block).data =
                opj_malloc(l_data_size.wrapping_add(1u32) as size_t) as *mut OPJ_BYTE;
            if (*p_code_block).data.is_null() {
                (*p_code_block).data_size = 0u32;
                return 0i32;
            }
            (*p_code_block).data_size = l_data_size;
            /*why +1 ?*/
            *(*p_code_block).data.offset(0) = 0 as OPJ_BYTE;
            (*p_code_block).data = (*p_code_block).data.offset(1)
        }
        1i32
    }
}

pub(crate) fn opj_tcd_reinit_segment(mut seg: *mut opj_tcd_seg_t) {
    unsafe {
        memset(
            seg as *mut core::ffi::c_void,
            0i32,
            core::mem::size_of::<opj_tcd_seg_t>(),
        );
    }
}
/* We reserve the initial byte as a fake byte to a non-FF value */
/* and increment the data pointer, so that opj_mqc_init_enc() */
/* can do bp = data - 1, and opj_mqc_byteout() can safely dereference */
/* it. */
/* *
* Allocates memory for a decoding code block.
*/
/* *
 * Allocates memory for a decoding code block.
 */
pub(super) fn opj_tcd_code_block_dec_allocate(
    mut p_code_block: *mut opj_tcd_cblk_dec_t,
) -> OPJ_BOOL {
    unsafe {
        if (*p_code_block).segs.is_null() {
            let cap = 10usize;
            let mut v: Vec<opj_tcd_seg_t> =
                (0..cap).map(|_| core::mem::zeroed::<opj_tcd_seg_t>()).collect();
            v.shrink_to_fit();
            let n = v.len();
            debug_assert_eq!(n, v.capacity());
            let p = v.as_mut_ptr();
            core::mem::forget(v);
            (*p_code_block).segs = p;
            (*p_code_block).m_current_max_segs = n as OPJ_UINT32;
        } else {
            /*fprintf(stderr, "Allocate %d elements of code_block->data\n", OPJ_J2K_DEFAULT_NB_SEGS * sizeof(opj_tcd_seg_t));*/
            /* sanitize */
            let mut l_segs = (*p_code_block).segs; /*(/ 8)*/
            let mut l_current_max_segs = (*p_code_block).m_current_max_segs; /* (%8) */
            let mut l_chunks = (*p_code_block).chunks;
            let mut l_numchunksalloc = (*p_code_block).numchunksalloc;
            let mut i: OPJ_UINT32 = 0;
            opj_aligned_free((*p_code_block).decoded_data as *mut core::ffi::c_void);
            (*p_code_block).decoded_data = std::ptr::null_mut::<OPJ_INT32>();
            memset(
                p_code_block as *mut core::ffi::c_void,
                0i32,
                core::mem::size_of::<opj_tcd_cblk_dec_t>(),
            );
            (*p_code_block).segs = l_segs;
            (*p_code_block).m_current_max_segs = l_current_max_segs;
            i = 0 as OPJ_UINT32;
            while i < l_current_max_segs {
                opj_tcd_reinit_segment(&mut *l_segs.offset(i as isize));
                i += 1;
            }
            (*p_code_block).chunks = l_chunks;
            (*p_code_block).numchunksalloc = l_numchunksalloc
        }
        1i32
    }
}

pub(crate) fn opj_tcd_get_decoded_tile_size(
    mut p_tcd: &mut opj_tcd,
    mut take_into_account_partial_decoding: OPJ_BOOL,
) -> OPJ_UINT32 {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut l_data_size = 0 as OPJ_UINT32;
        let mut l_img_comp = std::ptr::null_mut::<opj_image_comp_t>();
        let mut l_tile_comp = std::ptr::null_mut::<opj_tcd_tilecomp_t>();
        let mut l_res = std::ptr::null_mut::<opj_tcd_resolution_t>();
        let mut l_size_comp: OPJ_UINT32 = 0;
        let mut l_remaining: OPJ_UINT32 = 0;
        let mut l_temp: OPJ_UINT32 = 0;
        l_tile_comp = p_tcd.tcd_image.tiles.comps;
        l_img_comp = (*p_tcd.image).comps;
        i = 0 as OPJ_UINT32;
        while i < (*p_tcd.image).numcomps {
            let mut w: OPJ_UINT32 = 0;
            let mut h: OPJ_UINT32 = 0;
            l_size_comp = (*l_img_comp).prec >> 3i32;
            l_remaining = (*l_img_comp).prec & 7u32;
            if l_remaining != 0 {
                l_size_comp += 1;
            }
            if l_size_comp == 3u32 {
                l_size_comp = 4 as OPJ_UINT32
            }
            l_res = (*l_tile_comp)
                .resolutions
                .offset((*l_tile_comp).minimum_num_resolutions as isize)
                .offset(-1);
            if take_into_account_partial_decoding != 0 && p_tcd.whole_tile_decoding == 0 {
                w = (*l_res).win_x1.wrapping_sub((*l_res).win_x0);
                h = (*l_res).win_y1.wrapping_sub((*l_res).win_y0)
            } else {
                w = ((*l_res).x1 - (*l_res).x0) as OPJ_UINT32;
                h = ((*l_res).y1 - (*l_res).y0) as OPJ_UINT32
            }
            if h > 0u32
                && (2147483647u32)
                    .wrapping_mul(2u32)
                    .wrapping_add(1u32)
                    .wrapping_div(w)
                    < h
            {
                return (2147483647u32).wrapping_mul(2u32).wrapping_add(1u32);
            }
            l_temp = w.wrapping_mul(h);
            if l_size_comp != 0
                && (2147483647u32)
                    .wrapping_mul(2u32)
                    .wrapping_add(1u32)
                    .wrapping_div(l_size_comp)
                    < l_temp
            {
                return (2147483647u32).wrapping_mul(2u32).wrapping_add(1u32);
            }
            l_temp = (l_temp as core::ffi::c_uint).wrapping_mul(l_size_comp) as OPJ_UINT32;
            if l_temp
                > (2147483647u32)
                    .wrapping_mul(2u32)
                    .wrapping_add(1u32)
                    .wrapping_sub(l_data_size)
            {
                return (2147483647u32).wrapping_mul(2u32).wrapping_add(1u32);
            }
            l_data_size = (l_data_size as core::ffi::c_uint).wrapping_add(l_temp) as OPJ_UINT32;
            l_img_comp = l_img_comp.offset(1);
            l_tile_comp = l_tile_comp.offset(1);
            i += 1;
        }
        l_data_size
    }
}
pub(super) fn opj_tcd_code_block_dec_deallocate(mut p_precinct: *mut opj_tcd_precinct_t) {
    unsafe {
        let mut cblkno: OPJ_UINT32 = 0;
        let mut l_nb_code_blocks: OPJ_UINT32 = 0;
        let mut l_code_block = (*p_precinct).cblks.dec;
        if !l_code_block.is_null() {
            /*fprintf(stderr,"deallocate codeblock:{\n");*/
            /*fprintf(stderr,"\t x0=%d, y0=%d, x1=%d, y1=%d\n",l_code_block->x0, l_code_block->y0, l_code_block->x1, l_code_block->y1);*/
            /*fprintf(stderr,"\t numbps=%d, numlenbits=%d, len=%d, numnewpasses=%d, real_num_segs=%d, m_current_max_segs=%d\n ",
            l_code_block->numbps, l_code_block->numlenbits, l_code_block->len, l_code_block->numnewpasses, l_code_block->real_num_segs, l_code_block->m_current_max_segs );*/
            l_nb_code_blocks = (*p_precinct)
                .block_size
                .wrapping_div(core::mem::size_of::<opj_tcd_cblk_dec_t>() as OPJ_UINT32);
            /*fprintf(stderr,"nb_code_blocks =%d\t}\n", l_nb_code_blocks);*/
            cblkno = 0 as OPJ_UINT32;
            while cblkno < l_nb_code_blocks {
                if !(*l_code_block).segs.is_null() {
                    let cap = (*l_code_block).m_current_max_segs as usize;
                    let p = (*l_code_block).segs;
                    (*l_code_block).segs = std::ptr::null_mut::<opj_tcd_seg_t>();
                    (*l_code_block).m_current_max_segs = 0;
                    drop(Vec::from_raw_parts(p, cap, cap));
                }
                if !(*l_code_block).chunks.is_null() {
                    let cap = (*l_code_block).numchunksalloc as usize;
                    let p = (*l_code_block).chunks;
                    (*l_code_block).chunks = std::ptr::null_mut::<opj_tcd_seg_data_chunk_t>();
                    (*l_code_block).numchunksalloc = 0;
                    drop(Vec::from_raw_parts(p, cap, cap));
                }
                opj_aligned_free((*l_code_block).decoded_data as *mut core::ffi::c_void);
                (*l_code_block).decoded_data = std::ptr::null_mut::<OPJ_INT32>();
                l_code_block = l_code_block.offset(1);
                cblkno += 1;
            }
            opj_free((*p_precinct).cblks.dec as *mut core::ffi::c_void);
            (*p_precinct).cblks.dec = std::ptr::null_mut::<opj_tcd_cblk_dec_t>()
        };
    }
}

/* *
 * Deallocates the encoding data of the given precinct.
 */
pub(super) fn opj_tcd_code_block_enc_deallocate(mut p_precinct: *mut opj_tcd_precinct_t) {
    unsafe {
        let mut cblkno: OPJ_UINT32 = 0;
        let mut l_nb_code_blocks: OPJ_UINT32 = 0;
        let mut l_code_block = (*p_precinct).cblks.enc;
        if !l_code_block.is_null() {
            l_nb_code_blocks = (*p_precinct)
                .block_size
                .wrapping_div(core::mem::size_of::<opj_tcd_cblk_enc_t>() as OPJ_UINT32);
            cblkno = 0 as OPJ_UINT32;
            while cblkno < l_nb_code_blocks {
                if !(*l_code_block).data.is_null() {
                    /* We refer to data - 1 since below we incremented it */
                    /* in opj_tcd_code_block_enc_allocate_data() */
                    opj_free((*l_code_block).data.offset(-1) as *mut core::ffi::c_void); /*(/ 8)*/
                    (*l_code_block).data = std::ptr::null_mut::<OPJ_BYTE>()
                } /* (%8) */
                if !(*l_code_block).layers.is_null() {
                    let p = (*l_code_block).layers;
                    (*l_code_block).layers = std::ptr::null_mut::<opj_tcd_layer_t>();
                    drop(Vec::from_raw_parts(
                        p,
                        TCD_ENC_CBLK_LAYERS_CAP,
                        TCD_ENC_CBLK_LAYERS_CAP,
                    ));
                }
                if !(*l_code_block).passes.is_null() {
                    let p = (*l_code_block).passes;
                    (*l_code_block).passes = std::ptr::null_mut::<opj_tcd_pass_t>();
                    drop(Vec::from_raw_parts(
                        p,
                        TCD_ENC_CBLK_PASSES_CAP,
                        TCD_ENC_CBLK_PASSES_CAP,
                    ));
                }
                l_code_block = l_code_block.offset(1);
                cblkno += 1;
            }
            opj_free((*p_precinct).cblks.enc as *mut core::ffi::c_void);
            (*p_precinct).cblks.enc = std::ptr::null_mut::<opj_tcd_cblk_enc_t>()
        };
    }
}
