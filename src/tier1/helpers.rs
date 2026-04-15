//! Tier-1 bitplane helpers (pure, no C names in public surface of this module).

use crate::foundation::consts::*;
use crate::coders::mqc::*;
use crate::openjpeg::*;
use crate::t1_luts::*;

#[inline]
pub(crate) fn set_curctx(mqc: &mut opj_mqc_t, ctxno: u8) {
    mqc.set_curctx(ctxno);
}

#[inline]
pub(crate) fn smr_abs(x: i32) -> u32 {
    x as u32 & 0x7FFFFFFFu32
}

#[inline]
pub(crate) fn smr_sign(x: i32) -> u32 {
    x as u32 >> 31
}

#[inline]
pub(crate) fn to_smr(x: i32) -> u32 {
    if x >= 0 {
        x as u32
    } else {
        -x as u32 | 0x80000000
    }
}

#[inline]
pub(crate) fn zero_coding_ctx(mqc: &mut opj_mqc_t, f: OPJ_UINT32) -> OPJ_BYTE {
    mqc.lut_ctxno_zc_orient[(f & T1_SIGMA_NEIGHBOURS) as usize]
}

#[inline]
pub(crate) fn sign_coding_ctx_index(
    mut f_x: OPJ_UINT32,
    mut pf_x: OPJ_UINT32,
    mut nf_x: OPJ_UINT32,
    mut ci: OPJ_UINT32,
) -> OPJ_UINT32 {
    let mut lu = f_x >> ci.wrapping_mul(3) & (T1_SIGMA_1 | T1_SIGMA_3 | T1_SIGMA_5 | T1_SIGMA_7);

    lu |= (pf_x >> T1_CHI_THIS_I.wrapping_add(ci.wrapping_mul(3))) & (1 << 0);
    lu |= (nf_x >> (T1_CHI_THIS_I - 2).wrapping_add(ci.wrapping_mul(3))) & (1 << 2);
    if ci == 0 {
        lu |= (f_x >> (T1_CHI_0_I - 4)) & (1 << 4);
    } else {
        lu |= (f_x >> (T1_CHI_1_I - 4).wrapping_add(ci.wrapping_sub(1).wrapping_mul(3))) & (1 << 4);
    }
    lu |= (f_x >> (T1_CHI_2_I - 6).wrapping_add(ci.wrapping_mul(3))) & (1 << 6);
    lu
}

#[inline]
pub(crate) fn sign_coding_ctx(lu: OPJ_UINT32) -> OPJ_BYTE {
    lut_ctxno_sc[lu as usize]
}

#[inline]
pub(crate) fn magnitude_ctx(f: OPJ_UINT32) -> u8 {
    let tmp = if f & T1_SIGMA_NEIGHBOURS != 0 {
        T1_CTXNO_MAG + 1
    } else {
        T1_CTXNO_MAG
    };

    if f & T1_MU_0 != 0 {
        T1_CTXNO_MAG + 2
    } else {
        tmp
    }
}

#[inline]
pub(crate) fn sign_prediction_bit(lu: OPJ_UINT32) -> OPJ_BYTE {
    lut_spb[lu as usize]
}

#[inline]
pub(crate) fn nmsedec_sig(x: OPJ_UINT32, bitplane: OPJ_UINT32) -> OPJ_INT16 {
    if bitplane > 0 {
        return lut_nmsedec_sig[((x >> bitplane) & ((1 << T1_NMSEDEC_BITS) - 1)) as usize];
    }
    lut_nmsedec_sig0[(x & ((1 << T1_NMSEDEC_BITS) - 1)) as usize]
}

#[inline]
pub(crate) fn nmsedec_ref(x: OPJ_UINT32, bitplane: OPJ_UINT32) -> OPJ_INT16 {
    if bitplane > 0 {
        return lut_nmsedec_ref[((x >> bitplane) & ((1 << T1_NMSEDEC_BITS) - 1)) as usize];
    }
    lut_nmsedec_ref0[(x & ((1 << T1_NMSEDEC_BITS) - 1)) as usize]
}

/// Row-major zigzag stripe layout used by OpenJPEG T1: column `x`, row `y`.
#[inline]
pub(crate) fn coeff_index(w: u32, x: u32, y: u32) -> usize {
    let stripe = y / 4;
    let lane = y % 4;
    (stripe * w + x) as usize * 4 + lane as usize
}
