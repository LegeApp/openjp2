use crate::openjpeg::*;
use crate::tier1::opj_t1_t;

use super::errors::HtDecodeError;

pub(crate) fn prepare_ht_scratch(
    t1: &mut opj_t1_t,
    w: OPJ_UINT32,
    h: OPJ_UINT32,
) -> Result<(), HtDecodeError> {
    if opj_t1_allocate_buffers(t1, w, h) == 0 {
        return Err(HtDecodeError::InvalidCodeblock);
    }
    Ok(())
}

pub(super) fn opj_t1_allocate_buffers(
    mut t1: &mut opj_t1_t,
    mut w: OPJ_UINT32,
    mut h: OPJ_UINT32,
) -> OPJ_BOOL {
    /* No risk of overflow. Prior checks ensure those assert are met */
    /* They are per the specification */

    assert!(w <= 1024u32);
    assert!(h <= 1024u32);
    assert!(w.wrapping_mul(h) <= 4096u32);
    let datasize = w * h;
    t1.scratch.coeffs.resize(datasize as usize, 0);
    // We expand these buffers to multiples of 16 bytes.
    // We need 4 buffers of 129 integers each, expanded to 132 integers each
    // We also need 514 bytes of buffer, expanded to 528 bytes
    let flagssize = 132usize * core::mem::size_of::<OPJ_UINT32>() * 4 + 528;
    t1.scratch.flags.resize_words_only(flagssize);
    t1.w = w;
    t1.h = h;
    t1.datasize = datasize;
    1i32
}
