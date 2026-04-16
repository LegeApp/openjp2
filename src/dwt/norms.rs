use crate::openjpeg::*;
#[allow(unused_imports)]
use crate::foundation::math::*;

extern "C" {
    fn floor(_: core::ffi::c_double) -> core::ffi::c_double;
}

/* This table contains the norms of the 5-3 wavelets for different bands. */
/* </summary>                                                             */
/* FIXME! the array should really be extended up to 33 resolution levels */
/* See https://github.com/uclouvain/openjpeg/issues/493 */
const opj_dwt_norms: [[f64; 10]; 4] = [
    [
        1.000, 1.500, 2.750, 5.375, 10.68, 21.34, 42.67, 85.33, 170.7, 341.3,
    ],
    [
        1.038, 1.592, 2.919, 5.703, 11.33, 22.64, 45.25, 90.48, 180.9, 0.,
    ],
    [
        1.038, 1.592, 2.919, 5.703, 11.33, 22.64, 45.25, 90.48, 180.9, 0.,
    ],
    [
        0.7186, 0.9218, 1.586, 3.043, 6.019, 12.01, 24.00, 47.97, 95.93, 0.,
    ],
];
/* <summary>                                                              */
/* This table contains the norms of the 9-7 wavelets for different bands. */
/* </summary>                                                             */
/* FIXME! the array should really be extended up to 33 resolution levels */
/* See https://github.com/uclouvain/openjpeg/issues/493 */
const opj_dwt_norms_real: [[f64; 10]; 4] = [
    [
        1.000, 1.965, 4.177, 8.403, 16.90, 33.84, 67.69, 135.3, 270.6, 540.9,
    ],
    [
        2.022, 3.989, 8.355, 17.04, 34.27, 68.63, 137.3, 274.6, 549.0, 0.,
    ],
    [
        2.022, 3.989, 8.355, 17.04, 34.27, 68.63, 137.3, 274.6, 549.0, 0.,
    ],
    [
        2.080, 3.865, 8.307, 17.18, 34.71, 69.59, 139.3, 278.6, 557.2, 0.,
    ],
];

/*@}*/
/* * @name Local static functions */
/*@{*/
/* *
Forward lazy transform (horizontal)
*/
/*
==========================================================
   local functions
==========================================================
*/
/* <summary>                             */
/* Forward lazy transform (horizontal).  */

pub(super) fn opj_dwt_encode_stepsize(
    mut stepsize: OPJ_INT32,
    mut numbps: OPJ_INT32,
    mut bandno_stepsize: *mut opj_stepsize_t,
) {
    unsafe {
        let mut p: OPJ_INT32 = 0;
        let mut n: OPJ_INT32 = 0;
        p = opj_int_floorlog2(stepsize) - 13i32;
        n = 11i32 - opj_int_floorlog2(stepsize);
        (*bandno_stepsize).mant = if n < 0i32 {
            (stepsize) >> -n
        } else {
            (stepsize) << n
        } & 0x7ffi32;
        (*bandno_stepsize).expn = numbps - p;
    }
}

pub fn opj_dwt_getnorm(mut level: OPJ_UINT32, orient: OPJ_UINT32) -> OPJ_FLOAT64 {
    /* FIXME ! This is just a band-aid to avoid a buffer overflow */
    /* but the array should really be extended up to 33 resolution levels */
    /* See https://github.com/uclouvain/openjpeg/issues/493 */
    if orient == 0 && level >= 10 {
        level = 9
    } else if orient > 0 && level >= 9 {
        level = 8
    }
    opj_dwt_norms[orient as usize][level as usize]
}

/* <summary>                             */
/* Forward 9-7 wavelet transform in 2-D. */

pub fn opj_dwt_getnorm_real(mut level: OPJ_UINT32, orient: OPJ_UINT32) -> OPJ_FLOAT64 {
    /* FIXME ! This is just a band-aid to avoid a buffer overflow */
    /* but the array should really be extended up to 33 resolution levels */
    /* See https://github.com/uclouvain/openjpeg/issues/493 */
    if orient == 0 && level >= 10 {
        level = 9
    } else if orient > 0 && level >= 9 {
        level = 8
    }
    opj_dwt_norms_real[orient as usize][level as usize]
}


pub(crate) fn opj_dwt_calc_explicit_stepsizes(mut tccp: *mut opj_tccp_t, mut prec: OPJ_UINT32) {
    unsafe {
        let mut numbands: OPJ_UINT32 = 0;
        let mut bandno: OPJ_UINT32 = 0;
        numbands = (3u32)
            .wrapping_mul((*tccp).numresolutions)
            .wrapping_sub(2u32);
        bandno = 0 as OPJ_UINT32;
        while bandno < numbands {
            let mut stepsize: OPJ_FLOAT64 = 0.;
            let mut resno: OPJ_UINT32 = 0;
            let mut level: OPJ_UINT32 = 0;
            let mut orient: OPJ_UINT32 = 0;
            let mut gain: OPJ_UINT32 = 0;
            resno = if bandno == 0u32 {
                0u32
            } else {
                bandno
                    .wrapping_sub(1u32)
                    .wrapping_div(3u32)
                    .wrapping_add(1u32)
            };
            orient = if bandno == 0u32 {
                0u32
            } else {
                bandno
                    .wrapping_sub(1u32)
                    .wrapping_rem(3u32)
                    .wrapping_add(1u32)
            };
            level = (*tccp)
                .numresolutions
                .wrapping_sub(1u32)
                .wrapping_sub(resno);
            gain = if (*tccp).qmfbid == 0u32 {
                0i32
            } else if orient == 0u32 {
                0i32
            } else if orient == 1u32 || orient == 2u32 {
                1i32
            } else {
                2i32
            } as OPJ_UINT32;
            if (*tccp).qntsty == 0u32 {
                stepsize = 1.0f64
            } else {
                let mut norm = opj_dwt_getnorm_real(level, orient);
                stepsize = ((1i32) << gain) as core::ffi::c_double / norm
            }
            opj_dwt_encode_stepsize(
                floor(stepsize * 8192.0f64) as OPJ_INT32,
                prec.wrapping_add(gain) as OPJ_INT32,
                &mut *(*tccp).stepsizes.as_mut_ptr().offset(bandno as isize),
            );
            bandno += 1;
        }
    }
}
/* <summary>                             */
/* Determine maximum computed resolution level for inverse wavelet transform */

