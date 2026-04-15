use crate::foundation::math::*;
use crate::openjpeg::*;

pub(crate) fn opj_tcd_is_band_empty(mut band: *mut opj_tcd_band_t) -> OPJ_BOOL {
    unsafe {
        ((*band).x1 - (*band).x0 == 0i32 || (*band).y1 - (*band).y0 == 0i32) as core::ffi::c_int
    }
}

pub(crate) fn opj_tcd_is_subband_area_of_interest(
    mut tcd: &mut opj_tcd,
    mut compno: OPJ_UINT32,
    mut resno: OPJ_UINT32,
    mut bandno: OPJ_UINT32,
    mut band_x0: OPJ_UINT32,
    mut band_y0: OPJ_UINT32,
    mut band_x1: OPJ_UINT32,
    mut band_y1: OPJ_UINT32,
) -> OPJ_BOOL {
    unsafe {
        /* Note: those values for filter_margin are in part the result of */
        /* experimentation. The value 2 for QMFBID=1 (5x3 filter) can be linked */
        /* to the maximum left/right extension given in tables F.2 and F.3 of the */
        /* standard. The value 3 for QMFBID=0 (9x7 filter) is more suspicious, */
        /* since F.2 and F.3 would lead to 4 instead, so the current 3 might be */
        /* needed to be bumped to 4, in case inconsistencies are found while */
        /* decoding parts of irreversible coded images. */
        /* See opj_dwt_decode_partial_53 and opj_dwt_decode_partial_97 as well */
        let mut filter_margin = if (&(*(*tcd).tcp).tccps)[compno as usize].qmfbid == 1u32 {
            2i32
        } else {
            3i32
        } as OPJ_UINT32;
        let mut tilec: *mut opj_tcd_tilecomp_t =
            &mut *tcd.tcd_image.tiles.comps.offset(compno as isize) as *mut opj_tcd_tilecomp_t;
        let mut image_comp: *mut opj_image_comp_t =
            &mut *(*(*tcd).image).comps.offset(compno as isize) as *mut opj_image_comp_t;
        /* Compute the intersection of the area of interest, expressed in tile coordinates */
        /* with the tile coordinates */
        let mut tcx0 = opj_uint_max(
            (*tilec).x0 as OPJ_UINT32,
            opj_uint_ceildiv((*tcd).win_x0, (*image_comp).dx),
        );
        let mut tcy0 = opj_uint_max(
            (*tilec).y0 as OPJ_UINT32,
            opj_uint_ceildiv((*tcd).win_y0, (*image_comp).dy),
        );
        let mut tcx1 = opj_uint_min(
            (*tilec).x1 as OPJ_UINT32,
            opj_uint_ceildiv((*tcd).win_x1, (*image_comp).dx),
        );
        let mut tcy1 = opj_uint_min(
            (*tilec).y1 as OPJ_UINT32,
            opj_uint_ceildiv((*tcd).win_y1, (*image_comp).dy),
        );
        /* Compute number of decomposition for this band. See table F-1 */
        let mut nb = if resno == 0u32 {
            (*tilec).numresolutions.wrapping_sub(1u32)
        } else {
            (*tilec).numresolutions.wrapping_sub(resno)
        };
        /* Map above tile-based coordinates to sub-band-based coordinates per */
        /* equation B-15 of the standard */
        let mut x0b = bandno & 1u32;
        let mut y0b = bandno >> 1i32;
        let mut tbx0 = if nb == 0u32 {
            tcx0
        } else if tcx0 <= ((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(x0b) {
            0u32
        } else {
            opj_uint_ceildivpow2(
                tcx0.wrapping_sub(((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(x0b)),
                nb,
            )
        };
        let mut tby0 = if nb == 0u32 {
            tcy0
        } else if tcy0 <= ((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(y0b) {
            0u32
        } else {
            opj_uint_ceildivpow2(
                tcy0.wrapping_sub(((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(y0b)),
                nb,
            )
        };
        let mut tbx1 = if nb == 0u32 {
            tcx1
        } else if tcx1 <= ((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(x0b) {
            0u32
        } else {
            opj_uint_ceildivpow2(
                tcx1.wrapping_sub(((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(x0b)),
                nb,
            )
        };
        let mut tby1 = if nb == 0u32 {
            tcy1
        } else if tcy1 <= ((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(y0b) {
            0u32
        } else {
            opj_uint_ceildivpow2(
                tcy1.wrapping_sub(((1u32) << nb.wrapping_sub(1u32)).wrapping_mul(y0b)),
                nb,
            )
        };
        let mut intersects: OPJ_BOOL = 0;
        if tbx0 < filter_margin {
            tbx0 = 0 as OPJ_UINT32
        } else {
            tbx0 = (tbx0 as core::ffi::c_uint).wrapping_sub(filter_margin) as OPJ_UINT32
        }
        if tby0 < filter_margin {
            tby0 = 0 as OPJ_UINT32
        } else {
            tby0 = (tby0 as core::ffi::c_uint).wrapping_sub(filter_margin) as OPJ_UINT32
        }
        tbx1 = opj_uint_adds(tbx1, filter_margin);
        tby1 = opj_uint_adds(tby1, filter_margin);
        intersects = (band_x0 < tbx1 && band_y0 < tby1 && band_x1 > tbx0 && band_y1 > tby0)
            as core::ffi::c_int;
        intersects
    }
}
/* * Returns whether a tile componenent is fully decoded, taking into account
 * p_tcd->win_* members.
 *
 * @param p_tcd    TCD handle.
 * @param compno Component number
 * @return OPJ_TRUE whether the tile componenent is fully decoded
 */
pub(super) fn opj_tcd_is_whole_tilecomp_decoding(
    mut p_tcd: &mut opj_tcd,
    mut compno: OPJ_UINT32,
) -> OPJ_BOOL {
    unsafe {
        let mut tilec: *mut opj_tcd_tilecomp_t =
            &mut *p_tcd.tcd_image.tiles.comps.offset(compno as isize) as *mut opj_tcd_tilecomp_t;
        let mut image_comp: *mut opj_image_comp_t =
            &mut *(*p_tcd.image).comps.offset(compno as isize) as *mut opj_image_comp_t;
        /* Compute the intersection of the area of interest, expressed in tile coordinates */
        /* with the tile coordinates */
        let mut tcx0 = opj_uint_max(
            (*tilec).x0 as OPJ_UINT32,
            opj_uint_ceildiv(p_tcd.win_x0, (*image_comp).dx),
        );
        let mut tcy0 = opj_uint_max(
            (*tilec).y0 as OPJ_UINT32,
            opj_uint_ceildiv(p_tcd.win_y0, (*image_comp).dy),
        );
        let mut tcx1 = opj_uint_min(
            (*tilec).x1 as OPJ_UINT32,
            opj_uint_ceildiv(p_tcd.win_x1, (*image_comp).dx),
        );
        let mut tcy1 = opj_uint_min(
            (*tilec).y1 as OPJ_UINT32,
            opj_uint_ceildiv(p_tcd.win_y1, (*image_comp).dy),
        );
        let mut shift = (*tilec)
            .numresolutions
            .wrapping_sub((*tilec).minimum_num_resolutions);
        /* Tolerate small margin within the reduced resolution factor to consider if */
        /* the whole tile path must be taken */
        (tcx0 >= (*tilec).x0 as OPJ_UINT32
            && tcy0 >= (*tilec).y0 as OPJ_UINT32
            && tcx1 <= (*tilec).x1 as OPJ_UINT32
            && tcy1 <= (*tilec).y1 as OPJ_UINT32
            && (shift >= 32u32
                || tcx0.wrapping_sub((*tilec).x0 as OPJ_UINT32) >> shift == 0u32
                    && tcy0.wrapping_sub((*tilec).y0 as OPJ_UINT32) >> shift == 0u32
                    && ((*tilec).x1 as OPJ_UINT32).wrapping_sub(tcx1) >> shift == 0u32
                    && ((*tilec).y1 as OPJ_UINT32).wrapping_sub(tcy1) >> shift == 0u32))
            as core::ffi::c_int
    }
}
