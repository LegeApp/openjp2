#[allow(unused_imports)]
use crate::foundation::math::*;
use crate::openjpeg::*;

/* This table contains the norms of the 5-3 wavelets for different bands. */
/* </summary>                                                             */
/* FIXME! the array should really be extended up to 33 resolution levels */
/* See https://github.com/uclouvain/openjpeg/issues/493 */
const dwt_norms: [[f64; 10]; 4] = [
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
const dwt_norms_real: [[f64; 10]; 4] = [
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

pub(super) fn dwt_encode_stepsize(
    stepsize: i32,
    numbps: i32,
    bandno_stepsize: *mut opj_stepsize_t,
) {
    unsafe {
        let p = opj_int_floorlog2(stepsize) - 13;
        let n = 11 - opj_int_floorlog2(stepsize);
        (*bandno_stepsize).mant = if n < 0i32 {
            (stepsize) >> -n
        } else {
            (stepsize) << n
        } & 0x7ff;
        (*bandno_stepsize).expn = numbps - p;
    }
}

pub fn opj_dwt_getnorm(mut level: u32, orient: u32) -> f64 {
    /* FIXME ! This is just a band-aid to avoid a buffer overflow */
    /* but the array should really be extended up to 33 resolution levels */
    /* See https://github.com/uclouvain/openjpeg/issues/493 */
    if orient == 0 && level >= 10 {
        level = 9
    } else if orient > 0 && level >= 9 {
        level = 8
    }
    dwt_norms[orient as usize][level as usize]
}

/* <summary>                             */
/* Forward 9-7 wavelet transform in 2-D. */

pub fn opj_dwt_getnorm_real(mut level: u32, orient: u32) -> f64 {
    /* FIXME ! This is just a band-aid to avoid a buffer overflow */
    /* but the array should really be extended up to 33 resolution levels */
    /* See https://github.com/uclouvain/openjpeg/issues/493 */
    if orient == 0 && level >= 10 {
        level = 9
    } else if orient > 0 && level >= 9 {
        level = 8
    }
    dwt_norms_real[orient as usize][level as usize]
}

pub(crate) fn opj_dwt_calc_explicit_stepsizes(tccp: *mut opj_tccp_t, prec: u32) {
    unsafe {
        let numbands = 3u32
            .wrapping_mul((*tccp).numresolutions)
            .wrapping_sub(2u32);
        let mut bandno = 0u32;
        while bandno < numbands {
            let resno = if bandno == 0 {
                0u32
            } else {
                bandno
                    .wrapping_sub(1u32)
                    .wrapping_div(3u32)
                    .wrapping_add(1u32)
            };
            let orient = if bandno == 0 {
                0u32
            } else {
                bandno
                    .wrapping_sub(1u32)
                    .wrapping_rem(3u32)
                    .wrapping_add(1u32)
            };
            let level = (*tccp)
                .numresolutions
                .wrapping_sub(1u32)
                .wrapping_sub(resno);
            let gain = if (*tccp).qmfbid == 0 || orient == 0 {
                0u32
            } else if orient == 1 || orient == 2 {
                1u32
            } else {
                2u32
            };
            let stepsize = if (*tccp).qntsty == 0 {
                1.0
            } else {
                let norm = opj_dwt_getnorm_real(level, orient);
                ((1u32) << gain) as f64 / norm
            };
            dwt_encode_stepsize(
                (stepsize * 8192.0).floor() as i32,
                prec.wrapping_add(gain) as i32,
                &mut *(*tccp).stepsizes.as_mut_ptr().offset(bandno as isize),
            );
            bandno += 1;
        }
    }
}
/* <summary>                             */
/* Determine maximum computed resolution level for inverse wavelet transform */
