//! Rate–distortion helpers for Tier-1 encoding.

use crate::dwt::*;
use crate::openjpeg::*;

#[inline]
pub(crate) fn weighted_mse_decrement(
    nmsedec: OPJ_INT32,
    compno: OPJ_UINT32,
    level: OPJ_UINT32,
    orient: OPJ_UINT32,
    bpno: OPJ_INT32,
    qmfbid: OPJ_UINT32,
    mut stepsize: OPJ_FLOAT64,
    _numcomps: OPJ_UINT32,
    mct_norms: *const OPJ_FLOAT64,
    mct_numcomps: OPJ_UINT32,
) -> OPJ_FLOAT64 {
    let mut w1 = 1.0;
    let mut w2 = 0.0;
    let mut wmsedec = 0.0;
    unsafe {
        if !mct_norms.is_null() && compno < mct_numcomps {
            w1 = *mct_norms.offset(compno as isize);
        }
    }
    if qmfbid == 1 {
        w2 = opj_dwt_getnorm(level, orient);
    } else {
        let log2_gain = if orient == 0 {
            0
        } else if orient == 3 {
            2
        } else {
            1
        };
        w2 = opj_dwt_getnorm_real(level, orient);
        stepsize /= (1 << log2_gain) as f64;
    }
    wmsedec = w1 * w2 * stepsize * (1 << bpno) as f64;
    wmsedec *= wmsedec * nmsedec as f64 / 8192.0f64;
    wmsedec
}
