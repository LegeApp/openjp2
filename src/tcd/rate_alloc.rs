//! Rate–distortion layer allocation for encoding.

use crate::event::*;
use crate::foundation::consts::*;
use crate::foundation::math::*;
use crate::openjpeg::*;
use crate::pi::THRESH_CALC;
use crate::t2::*;

use super::query::opj_tcd_is_band_empty;

extern "C" {
    fn pow(_: core::ffi::c_double, _: core::ffi::c_double) -> core::ffi::c_double;

    fn ceil(_: core::ffi::c_double) -> core::ffi::c_double;
}

pub(super) fn opj_tcd_rateallocate_fixed(mut tcd: &mut opj_tcd) {
    unsafe {
        let mut layno: OPJ_UINT32 = 0; /* fixed_quality */
        layno = 0 as OPJ_UINT32;
        while layno < (*(*tcd).tcp).numlayers {
            opj_tcd_makelayer_fixed(tcd, layno, 1 as OPJ_UINT32);
            layno += 1;
        }
    }
}

/** Returns OPJ_TRUE if the layer allocation is unchanged w.r.t to the previous
 * invokation with a different threshold */
pub(super) fn opj_tcd_makelayer(
    mut tcd: &mut opj_tcd,
    mut layno: OPJ_UINT32,
    mut thresh: OPJ_FLOAT64,
    mut final_0: OPJ_UINT32,
) -> bool {
    unsafe {
        let mut compno: OPJ_UINT32 = 0;
        let mut resno: OPJ_UINT32 = 0;
        let mut bandno: OPJ_UINT32 = 0;
        let mut precno: OPJ_UINT32 = 0;
        let mut cblkno: OPJ_UINT32 = 0;
        let mut passno: OPJ_UINT32 = 0;
        let mut layer_allocation_is_same = true;
        tcd.tcd_image.tiles.distolayer[layno as usize] = 0 as OPJ_FLOAT64;
        compno = 0 as OPJ_UINT32;
        while compno < tcd.tcd_image.tiles.numcomps {
            let mut tilec: *mut opj_tcd_tilecomp_t =
                &mut *tcd.tcd_image.tiles.comps.offset(compno as isize) as *mut opj_tcd_tilecomp_t;
            resno = 0 as OPJ_UINT32;
            while resno < (*tilec).numresolutions {
                let mut res: *mut opj_tcd_resolution_t =
                    &mut *(*tilec).resolutions.offset(resno as isize) as *mut opj_tcd_resolution_t;
                bandno = 0 as OPJ_UINT32;
                while bandno < (*res).numbands {
                    let mut band: *mut opj_tcd_band_t =
                        &mut *(*res).bands.as_mut_ptr().offset(bandno as isize)
                            as *mut opj_tcd_band_t;
                    /* Skip empty bands */
                    if opj_tcd_is_band_empty(band) == 0 {
                        precno = 0 as OPJ_UINT32;
                        while precno < (*res).pw.wrapping_mul((*res).ph) {
                            let mut prc: *mut opj_tcd_precinct_t =
                                &mut *(*band).precincts.offset(precno as isize)
                                    as *mut opj_tcd_precinct_t;
                            cblkno = 0 as OPJ_UINT32;
                            while cblkno < (*prc).cw.wrapping_mul((*prc).ch) {
                                let mut cblk: *mut opj_tcd_cblk_enc_t =
                                    &mut *(*prc).cblks.enc.offset(cblkno as isize)
                                        as *mut opj_tcd_cblk_enc_t;
                                let mut layer: *mut opj_tcd_layer_t =
                                    &mut *(*cblk).layers.offset(layno as isize)
                                        as *mut opj_tcd_layer_t;
                                let mut n: OPJ_UINT32 = 0;
                                if layno == 0u32 {
                                    (*cblk).numpassesinlayers = 0 as OPJ_UINT32
                                }
                                n = (*cblk).numpassesinlayers;
                                if thresh < 0 as core::ffi::c_double {
                                    /* Special value to indicate to use all passes */
                                    n = (*cblk).totalpasses
                                } else {
                                    passno = (*cblk).numpassesinlayers;
                                    while passno < (*cblk).totalpasses {
                                        let mut dr: OPJ_UINT32 = 0;
                                        let mut dd: OPJ_FLOAT64 = 0.;
                                        let mut pass: *mut opj_tcd_pass_t =
                                            &mut *(*cblk).passes.offset(passno as isize)
                                                as *mut opj_tcd_pass_t;
                                        if n == 0u32 {
                                            dr = (*pass).rate;
                                            dd = (*pass).distortiondec
                                        } else {
                                            dr = (*pass).rate.wrapping_sub(
                                                (*(*cblk)
                                                    .passes
                                                    .offset(n.wrapping_sub(1u32) as isize))
                                                .rate,
                                            );
                                            dd = (*pass).distortiondec
                                                - (*(*cblk)
                                                    .passes
                                                    .offset(n.wrapping_sub(1u32) as isize))
                                                .distortiondec
                                        }
                                        if dr == 0 {
                                            if dd != 0 as core::ffi::c_double {
                                                n = passno.wrapping_add(1u32)
                                            }
                                        } else if (thresh - dd / dr as core::ffi::c_double)
                                            < 2.220_446_049_250_313e-16_f64
                                        {
                                            /* do not rely on float equality, check with DBL_EPSILON margin */
                                            n = passno.wrapping_add(1u32)
                                        }
                                        passno += 1;
                                    }
                                } /*, matrice[tcd_tcp->numlayers][tcd_tile->comps[0].numresolutions][3]; */

                                if (*layer).numpasses != n - (*cblk).numpassesinlayers {
                                    layer_allocation_is_same = false;
                                    (*layer).numpasses = n - (*cblk).numpassesinlayers;
                                }
                                if (*layer).numpasses == 0 {
                                    (*layer).disto = 0 as OPJ_FLOAT64
                                } else {
                                    if (*cblk).numpassesinlayers == 0u32 {
                                        (*layer).len =
                                            (*(*cblk).passes.offset(n.wrapping_sub(1u32) as isize))
                                                .rate;
                                        (*layer).data = (*cblk).data;
                                        (*layer).disto =
                                            (*(*cblk).passes.offset(n.wrapping_sub(1u32) as isize))
                                                .distortiondec
                                    } else {
                                        (*layer).len =
                                            (*(*cblk).passes.offset(n.wrapping_sub(1u32) as isize))
                                                .rate
                                                .wrapping_sub(
                                                    (*(*cblk).passes.offset(
                                                        (*cblk).numpassesinlayers.wrapping_sub(1u32)
                                                            as isize,
                                                    ))
                                                    .rate,
                                                );
                                        (*layer).data = (*cblk).data.offset(
                                            (*(*cblk).passes.offset(
                                                (*cblk).numpassesinlayers.wrapping_sub(1u32)
                                                    as isize,
                                            ))
                                            .rate
                                                as isize,
                                        );
                                        (*layer).disto =
                                            (*(*cblk).passes.offset(n.wrapping_sub(1u32) as isize))
                                                .distortiondec
                                                - (*(*cblk).passes.offset(
                                                    (*cblk).numpassesinlayers.wrapping_sub(1u32)
                                                        as isize,
                                                ))
                                                .distortiondec
                                    }
                                    tcd.tcd_image.tiles.distolayer[layno as usize] +=
                                        (*layer).disto;
                                    if final_0 != 0 {
                                        (*cblk).numpassesinlayers = n
                                    }
                                }
                                cblkno += 1;
                            }
                            precno += 1;
                        }
                    }
                    bandno += 1;
                }
                resno += 1;
            }
            compno += 1;
        }
        layer_allocation_is_same
    }
}

pub(super) fn opj_tcd_makelayer_fixed(
    mut tcd: &mut opj_tcd,
    mut layno: OPJ_UINT32,
    mut final_0: OPJ_UINT32,
) {
    unsafe {
        let mut compno: OPJ_UINT32 = 0;
        let mut resno: OPJ_UINT32 = 0;
        let mut bandno: OPJ_UINT32 = 0;
        let mut precno: OPJ_UINT32 = 0;
        let mut cblkno: OPJ_UINT32 = 0;
        let mut value: OPJ_INT32 = 0;
        let mut matrice: [[[OPJ_INT32; 3]; J2K_TCD_MATRIX_MAX_RESOLUTION_COUNT as usize];
            J2K_TCD_MATRIX_MAX_LAYER_COUNT as usize] = [[[0; 3];
            J2K_TCD_MATRIX_MAX_RESOLUTION_COUNT as usize];
            J2K_TCD_MATRIX_MAX_LAYER_COUNT as usize];
        let mut i: OPJ_UINT32 = 0;
        let mut j: OPJ_UINT32 = 0;
        let mut k: OPJ_UINT32 = 0;
        let mut cp = tcd.cp;
        let mut tcd_tcp = tcd.tcp;
        compno = 0 as OPJ_UINT32;
        while compno < tcd.tcd_image.tiles.numcomps {
            let mut tilec: *mut opj_tcd_tilecomp_t =
                &mut *tcd.tcd_image.tiles.comps.offset(compno as isize) as *mut opj_tcd_tilecomp_t;
            i = 0 as OPJ_UINT32;
            while i < (*tcd_tcp).numlayers {
                j = 0 as OPJ_UINT32;
                while j < (*tilec).numresolutions {
                    k = 0 as OPJ_UINT32;
                    while k < 3u32 {
                        matrice[i as usize][j as usize][k as usize] =
                            ((*cp).m_specific_param.enc().m_matrice[i
                                .wrapping_mul((*tilec).numresolutions)
                                .wrapping_mul(3u32)
                                .wrapping_add(j.wrapping_mul(3u32))
                                .wrapping_add(k)
                                as usize] as OPJ_FLOAT32
                                * ((*(*(*tcd).image).comps.offset(compno as isize)).prec
                                    as core::ffi::c_double
                                    / 16.0f64) as OPJ_FLOAT32)
                                as OPJ_INT32;
                        k += 1;
                    }
                    j += 1;
                }
                i += 1;
            }
            resno = 0 as OPJ_UINT32;
            while resno < (*tilec).numresolutions {
                let mut res: *mut opj_tcd_resolution_t =
                    &mut *(*tilec).resolutions.offset(resno as isize) as *mut opj_tcd_resolution_t;
                bandno = 0 as OPJ_UINT32;
                while bandno < (*res).numbands {
                    let mut band: *mut opj_tcd_band_t =
                        &mut *(*res).bands.as_mut_ptr().offset(bandno as isize)
                            as *mut opj_tcd_band_t;
                    /* Skip empty bands */
                    if opj_tcd_is_band_empty(band) == 0 {
                        precno = 0 as OPJ_UINT32; /* number of bit-plan equal to zero */
                        while precno < (*res).pw.wrapping_mul((*res).ph) {
                            let mut prc: *mut opj_tcd_precinct_t =
                                &mut *(*band).precincts.offset(precno as isize)
                                    as *mut opj_tcd_precinct_t;
                            cblkno = 0 as OPJ_UINT32;
                            while cblkno < (*prc).cw.wrapping_mul((*prc).ch) {
                                let mut cblk: *mut opj_tcd_cblk_enc_t =
                                    &mut *(*prc).cblks.enc.offset(cblkno as isize)
                                        as *mut opj_tcd_cblk_enc_t;
                                let mut layer: *mut opj_tcd_layer_t =
                                    &mut *(*cblk).layers.offset(layno as isize)
                                        as *mut opj_tcd_layer_t;
                                let mut n: OPJ_UINT32 = 0;
                                let mut imsb = (*(*(*tcd).image).comps.offset(compno as isize))
                                    .prec
                                    .wrapping_sub((*cblk).numbps)
                                    as OPJ_INT32;
                                /* Correction of the matrix of coefficient to include the IMSB information */
                                if layno == 0u32 {
                                    value =
                                        matrice[layno as usize][resno as usize][bandno as usize]; /* fixed_quality */
                                    if imsb >= value {
                                        value = 0i32
                                    } else {
                                        value -= imsb
                                    }
                                } else {
                                    value = matrice[layno as usize][resno as usize]
                                        [bandno as usize]
                                        - matrice[layno.wrapping_sub(1u32) as usize]
                                            [resno as usize]
                                            [bandno as usize]; /* 1.1; fixed_quality */
                                    if imsb
                                        >= matrice[layno.wrapping_sub(1u32) as usize]
                                            [resno as usize]
                                            [bandno as usize]
                                    {
                                        value -= imsb
                                            - matrice[layno.wrapping_sub(1u32) as usize]
                                                [resno as usize]
                                                [bandno as usize]; /* fixed_quality */
                                        if value < 0i32 {
                                            value = 0i32
                                        }
                                    }
                                } /* compno */
                                if layno == 0u32 {
                                    (*cblk).numpassesinlayers = 0 as OPJ_UINT32
                                } /* resno */
                                n = (*cblk).numpassesinlayers;
                                if (*cblk).numpassesinlayers == 0u32 {
                                    if value != 0i32 {
                                        n = (3u32)
                                            .wrapping_mul(value as OPJ_UINT32)
                                            .wrapping_sub(2u32)
                                            .wrapping_add((*cblk).numpassesinlayers)
                                    } else {
                                        n = (*cblk).numpassesinlayers
                                    }
                                } else {
                                    n = (3u32)
                                        .wrapping_mul(value as OPJ_UINT32)
                                        .wrapping_add((*cblk).numpassesinlayers)
                                }
                                (*layer).numpasses = n.wrapping_sub((*cblk).numpassesinlayers);
                                if (*layer).numpasses != 0 {
                                    if (*cblk).numpassesinlayers == 0u32 {
                                        (*layer).len =
                                            (*(*cblk).passes.offset(n.wrapping_sub(1u32) as isize))
                                                .rate;
                                        (*layer).data = (*cblk).data
                                    } else {
                                        (*layer).len =
                                            (*(*cblk).passes.offset(n.wrapping_sub(1u32) as isize))
                                                .rate
                                                .wrapping_sub(
                                                    (*(*cblk).passes.offset(
                                                        (*cblk).numpassesinlayers.wrapping_sub(1u32)
                                                            as isize,
                                                    ))
                                                    .rate,
                                                );
                                        (*layer).data = (*cblk).data.offset(
                                            (*(*cblk).passes.offset(
                                                (*cblk).numpassesinlayers.wrapping_sub(1u32)
                                                    as isize,
                                            ))
                                            .rate
                                                as isize,
                                        )
                                    }
                                    if final_0 != 0 {
                                        (*cblk).numpassesinlayers = n
                                    }
                                }
                                cblkno += 1;
                            }
                            precno += 1;
                        }
                    }
                    bandno += 1;
                }
                resno += 1;
            }
            compno += 1;
        }
    }
}

/** Rate allocation for the following methods:
 * - allocation by rate/distortio (m_quality_layer_alloc_strategy == RATE_DISTORTION_RATIO)
 * - allocation by fixed quality  (m_quality_layer_alloc_strategy == FIXED_DISTORTION_RATIO)
 */
pub(super) fn opj_tcd_rateallocate(
    mut tcd: &mut opj_tcd,
    mut dest: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut len: OPJ_UINT32,
    mut cstr_info: *mut opj_codestream_info_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut compno: OPJ_UINT32 = 0;
        let mut resno: OPJ_UINT32 = 0;
        let mut bandno: OPJ_UINT32 = 0;
        let mut precno: OPJ_UINT32 = 0;
        let mut cblkno: OPJ_UINT32 = 0;
        let mut layno: OPJ_UINT32 = 0;
        let mut passno: OPJ_UINT32 = 0;
        let mut min: OPJ_FLOAT64 = 0.;
        let mut max: OPJ_FLOAT64 = 0.;
        let mut cumdisto: [OPJ_FLOAT64; 100] = [0.; 100];
        let K = 1 as OPJ_FLOAT64;
        let mut maxSE = 0 as OPJ_FLOAT64;
        let mut cp = tcd.cp;
        let mut tcd_tcp = tcd.tcp;
        min = 1.797_693_134_862_315_7e308_f64;
        max = 0 as OPJ_FLOAT64;
        tcd.tcd_image.tiles.numpix = 0i32;
        compno = 0 as OPJ_UINT32;
        while compno < tcd.tcd_image.tiles.numcomps {
            let mut tilec: *mut opj_tcd_tilecomp_t =
                &mut *tcd.tcd_image.tiles.comps.offset(compno as isize) as *mut opj_tcd_tilecomp_t;
            (*tilec).numpix = 0i32;
            resno = 0 as OPJ_UINT32;
            while resno < (*tilec).numresolutions {
                let mut res: *mut opj_tcd_resolution_t =
                    &mut *(*tilec).resolutions.offset(resno as isize) as *mut opj_tcd_resolution_t;
                bandno = 0 as OPJ_UINT32;
                while bandno < (*res).numbands {
                    let mut band: *mut opj_tcd_band_t =
                        &mut *(*res).bands.as_mut_ptr().offset(bandno as isize)
                            as *mut opj_tcd_band_t;
                    /* bandno */
                    /* precno */
                    /* Skip empty bands */
                    if opj_tcd_is_band_empty(band) == 0 {
                        precno = 0 as OPJ_UINT32;
                        while precno < (*res).pw.wrapping_mul((*res).ph) {
                            let mut prc: *mut opj_tcd_precinct_t =
                                &mut *(*band).precincts.offset(precno as isize)
                                    as *mut opj_tcd_precinct_t;
                            cblkno = 0 as OPJ_UINT32;
                            while cblkno < (*prc).cw.wrapping_mul((*prc).ch) {
                                let mut cblk: *mut opj_tcd_cblk_enc_t =
                                    &mut *(*prc).cblks.enc.offset(cblkno as isize)
                                        as *mut opj_tcd_cblk_enc_t;
                                /* cbklno */
                                passno = 0 as OPJ_UINT32; /* passno */
                                while passno < (*cblk).totalpasses {
                                    let mut pass: *mut opj_tcd_pass_t =
                                        &mut *(*cblk).passes.offset(passno as isize)
                                            as *mut opj_tcd_pass_t;
                                    let mut dr: OPJ_INT32 = 0;
                                    let mut dd: OPJ_FLOAT64 = 0.;
                                    let mut rdslope: OPJ_FLOAT64 = 0.;
                                    if passno == 0u32 {
                                        dr = (*pass).rate as OPJ_INT32;
                                        dd = (*pass).distortiondec
                                    } else {
                                        dr = (*pass).rate.wrapping_sub(
                                            (*(*cblk)
                                                .passes
                                                .offset(passno.wrapping_sub(1u32) as isize))
                                            .rate,
                                        ) as OPJ_INT32;
                                        dd = (*pass).distortiondec
                                            - (*(*cblk)
                                                .passes
                                                .offset(passno.wrapping_sub(1u32) as isize))
                                            .distortiondec
                                    }
                                    if dr != 0i32 {
                                        rdslope = dd / dr as core::ffi::c_double;
                                        if rdslope < min {
                                            min = rdslope
                                        }
                                        if rdslope > max {
                                            max = rdslope
                                        }
                                    }
                                    passno += 1;
                                }

                                {
                                    let cblk_pix_count =
                                        ((*cblk).x1 - (*cblk).x0) * ((*cblk).y1 - (*cblk).y0);
                                    tcd.tcd_image.tiles.numpix += cblk_pix_count;
                                    (*tilec).numpix += cblk_pix_count;
                                }
                                cblkno += 1;
                            }
                            precno += 1;
                        }
                    }
                    bandno += 1;
                }
                resno += 1;
            }
            maxSE += (((1i32) << (*(*(*tcd).image).comps.offset(compno as isize)).prec)
                as OPJ_FLOAT64
                - 1.0f64)
                * (((1i32) << (*(*(*tcd).image).comps.offset(compno as isize)).prec)
                    as OPJ_FLOAT64
                    - 1.0f64)
                * (*tilec).numpix as OPJ_FLOAT64;
            compno += 1;
        }

        /* index file */
        if !cstr_info.is_null() {
            let mut tile_info: *mut opj_tile_info_t =
                &mut *(*cstr_info).tile.offset((*tcd).tcd_tileno as isize) as *mut opj_tile_info_t;
            (*tile_info).numpix = tcd.tcd_image.tiles.numpix;
            (*tile_info).distotile = tcd.tcd_image.tiles.distotile;
            let n_layers = (*tcd_tcp).numlayers as usize;
            if n_layers == 0 {
                (*tile_info).thresh = core::ptr::null_mut();
            } else {
                let mut thresh_buf = alloc::vec::Vec::<OPJ_FLOAT64>::new();
                if thresh_buf.try_reserve_exact(n_layers).is_err() {
                    return 0i32;
                }
                thresh_buf.resize(n_layers, 0.0);
                let thresh_ptr = thresh_buf.as_mut_ptr();
                core::mem::forget(thresh_buf);
                (*tile_info).thresh = thresh_ptr;
            }
        } /* fixed_quality */

        layno = 0 as OPJ_UINT32;
        while layno < (*tcd_tcp).numlayers {
            let mut lo = min;
            let mut hi = max;
            let mut maxlen = if (*tcd_tcp).rates[layno as usize] > 0.0f32 {
                opj_uint_min(
                    ceil((*tcd_tcp).rates[layno as usize] as core::ffi::c_double) as OPJ_UINT32,
                    len,
                )
            } else {
                len
            };
            let mut goodthresh = 0 as OPJ_FLOAT64;
            let mut stable_thresh = 0 as OPJ_FLOAT64;
            let mut i: OPJ_UINT32 = 0;
            let mut distotarget: OPJ_FLOAT64 = 0.;

            distotarget = tcd.tcd_image.tiles.distotile
                - K * maxSE
                    / pow(
                        10 as OPJ_FLOAT32 as core::ffi::c_double,
                        ((*tcd_tcp).distoratio[layno as usize] / 10 as core::ffi::c_float)
                            as core::ffi::c_double,
                    );

            /* Don't try to find an optimal threshold but rather take everything not included yet, if
            -r xx,yy,zz,0   (m_quality_layer_alloc_strategy == RATE_DISTORTION_RATIO and rates == NULL)
            -q xx,yy,zz,0   (m_quality_layer_alloc_strategy == FIXED_DISTORTION_RATIO and distoratio == NULL)
            ==> possible to have some lossy layers and the last layer for sure lossless */
            if (*cp).m_specific_param.enc().m_quality_layer_alloc_strategy
                == J2K_QUALITY_LAYER_ALLOCATION_STRATEGY::RATE_DISTORTION_RATIO
                && (*tcd_tcp).rates[layno as usize] > 0.0f32
                || (*cp).m_specific_param.enc().m_quality_layer_alloc_strategy
                    == J2K_QUALITY_LAYER_ALLOCATION_STRATEGY::FIXED_DISTORTION_RATIO
                    && (*tcd_tcp).distoratio[layno as usize] as core::ffi::c_double > 0.0f64
            {
                let mut t2 = opj_t2_create((*tcd).image, cp); /* fixed_quality */
                let mut thresh = 0 as OPJ_FLOAT64;
                let mut last_layer_allocation_ok = false;

                if t2.is_null() {
                    return 0i32;
                }
                i = 0 as OPJ_UINT32;
                while i < 128u32 {
                    let mut distoachieved = 0 as OPJ_FLOAT64;
                    let new_thresh = (lo + hi) / 2.0;
                    /* Stop iterating when the threshold has stabilized enough */
                    /* 0.5 * 1e-5 is somewhat arbitrary, but has been selected */
                    /* so that this doesn't change the results of the regression */
                    /* test suite. */
                    if (new_thresh - thresh).abs() <= 0.5 * 1e-5 * thresh {
                        break;
                    }
                    thresh = new_thresh;

                    let layer_allocation_is_same =
                        opj_tcd_makelayer(tcd, layno, thresh, 0 as OPJ_UINT32) && i != 0;
                    if (*cp).m_specific_param.enc().m_quality_layer_alloc_strategy
                        == J2K_QUALITY_LAYER_ALLOCATION_STRATEGY::FIXED_DISTORTION_RATIO
                    {
                        if (*cp).rsiz as core::ffi::c_int >= 0x3i32
                            && (*cp).rsiz as core::ffi::c_int <= 0x6i32
                            || (*cp).rsiz as core::ffi::c_int >= 0x400i32
                                && (*cp).rsiz as core::ffi::c_int <= 0x900i32 | 0x9bi32
                        {
                            if opj_t2_encode_packets(
                                t2,
                                tcd.tcd_tileno,
                                &mut tcd.tcd_image.tiles,
                                layno.wrapping_add(1u32),
                                dest,
                                p_data_written,
                                maxlen,
                                cstr_info,
                                std::ptr::null_mut::<opj_tcd_marker_info_t>(),
                                (*tcd).cur_tp_num,
                                (*tcd).tp_pos,
                                (*tcd).cur_pino,
                                THRESH_CALC,
                                p_manager,
                            ) == 0
                            {
                                lo = thresh
                            } else {
                                distoachieved = if layno == 0u32 {
                                    tcd.tcd_image.tiles.distolayer[0_usize]
                                } else {
                                    (cumdisto[layno.wrapping_sub(1u32) as usize])
                                        + tcd.tcd_image.tiles.distolayer[layno as usize]
                                };
                                if distoachieved < distotarget {
                                    hi = thresh;
                                    stable_thresh = thresh
                                } else {
                                    lo = thresh
                                }
                            }
                        } else {
                            distoachieved = if layno == 0u32 {
                                tcd.tcd_image.tiles.distolayer[0_usize]
                            } else {
                                (cumdisto[layno.wrapping_sub(1u32) as usize])
                                    + tcd.tcd_image.tiles.distolayer[layno as usize]
                            };
                            if distoachieved < distotarget {
                                hi = thresh;
                                stable_thresh = thresh
                            } else {
                                lo = thresh
                            }
                        }
                    } else {
                        /* Disto/rate based optimization */
                        /* Check if the layer allocation done by opj_tcd_makelayer()
                         * is compatible of the maximum rate allocation. If not,
                         * retry with a higher threshold.
                         * If OK, try with a lower threshold.
                         * Call opj_t2_encode_packets() only if opj_tcd_makelayer()
                         * has resulted in different truncation points since its last
                         * call. */
                        if (layer_allocation_is_same && !last_layer_allocation_ok)
                            || (!layer_allocation_is_same
                                && opj_t2_encode_packets(
                                    t2,
                                    tcd.tcd_tileno,
                                    &mut tcd.tcd_image.tiles,
                                    layno.wrapping_add(1u32),
                                    dest,
                                    p_data_written,
                                    maxlen,
                                    cstr_info,
                                    std::ptr::null_mut::<opj_tcd_marker_info_t>(),
                                    tcd.cur_tp_num,
                                    tcd.tp_pos,
                                    tcd.cur_pino,
                                    THRESH_CALC,
                                    p_manager,
                                ) == 0)
                        {
                            last_layer_allocation_ok = false;
                            lo = thresh;
                        } else {
                            last_layer_allocation_ok = true;
                            hi = thresh;
                            stable_thresh = thresh
                        }
                    }
                    i += 1;
                }
                goodthresh = if stable_thresh == 0 as core::ffi::c_double {
                    thresh
                } else {
                    stable_thresh
                };
                opj_t2_destroy(t2);
            } else {
                /* Special value to indicate to use all passes */
                goodthresh = -(1i32) as OPJ_FLOAT64
            }
            if !cstr_info.is_null() {
                /* Threshold for Marcela Index */
                *(*(*cstr_info).tile.offset(tcd.tcd_tileno as isize))
                    .thresh
                    .offset(layno as isize) = goodthresh
            }

            opj_tcd_makelayer(tcd, layno, goodthresh, 1 as OPJ_UINT32);

            cumdisto[layno as usize] = if layno == 0u32 {
                tcd.tcd_image.tiles.distolayer[0_usize]
            } else {
                (cumdisto[layno.wrapping_sub(1u32) as usize])
                    + tcd.tcd_image.tiles.distolayer[layno as usize]
            };
            layno += 1;
        }
        1i32
    }
}
