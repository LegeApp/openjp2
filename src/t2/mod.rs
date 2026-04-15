mod t2_decode;
mod t2_encode;
mod packet_len;
mod t2_types;

// Re-export public API used by callers (tcd/decode.rs, tcd/encode.rs, tcd/rate_alloc.rs)
pub(crate) use t2_decode::opj_t2_decode_packets;
pub(crate) use t2_encode::opj_t2_encode_packets;
pub(crate) use t2_types::{opj_t2, opj_t2_t, T2Codec};

// Re-export PI constants so submodules can use `super::FINAL_PASS` etc.
pub(crate) use crate::pi::{FINAL_PASS, J2K_T2_MODE, THRESH_CALC};

use crate::openjpeg::*;

pub(crate) fn opj_t2_create(
    mut p_image: *mut opj_image_t,
    mut p_cp: *mut opj_cp_t,
) -> *mut opj_t2_t {
    let mut t2 = Box::new(opj_t2_t::default());
    t2.image = p_image;
    t2.cp = p_cp;
    Box::into_raw(t2)
}

pub(crate) fn opj_t2_destroy(mut t2: *mut opj_t2_t) {
    if !t2.is_null() {
        unsafe {
            drop(Box::from_raw(t2));
        }
    };
}
