//! Phase-driven HT decode (guidance Phase 9). `decode_cblk_impl` in `block.rs` remains the
//! coordinator; helpers here name discrete steps for incremental migration.
//! Cleanup / sigprop–magref loop bodies live in `decode_passes.rs`.

use super::buffers::prepare_ht_scratch;
use super::errors::HtDecodeError;
use super::frwd::frwd_init;
use super::mel::mel_init;
use super::rev::{rev_init, rev_init_mrp};
use super::types::{dec_mel_t, frwd_struct_t, rev_struct_t};
use crate::event::*;
use crate::openjpeg::*;
use crate::tier1::opj_t1_t;

/// `prepare_ht_buffers` / Phase 10 wrapper: Tier-1 scratch for HT dimensions.
pub(crate) unsafe fn prepare_ht_buffers_phase(
    t1: &mut opj_t1_t,
    cblk: *mut opj_tcd_cblk_dec_t,
) -> Result<(), HtDecodeError> {
    prepare_ht_scratch(
        t1,
        ((*cblk).x1 - (*cblk).x0) as OPJ_UINT32,
        ((*cblk).y1 - (*cblk).y0) as OPJ_UINT32,
    )
}

/// Parsed lengths and dimensions after concatenating chunk data (guidance `parse_codeblock_description`).
#[derive(Clone, Copy)]
pub(crate) struct HtCodeblockLayout {
    pub zero_bplanes: OPJ_UINT32,
    pub num_passes: OPJ_UINT32,
    pub lengths1: OPJ_UINT32,
    pub lengths2: OPJ_UINT32,
    pub width: OPJ_INT32,
    pub height: OPJ_INT32,
    pub stride: OPJ_INT32,
    pub p: OPJ_UINT32,
    pub zero_bplanes_p1: OPJ_UINT32,
}

/// Read `num_passes`, segment lengths, geometry, and validate HT constraints before CUP/VLC.
pub(crate) unsafe fn parse_ht_codeblock_layout(
    cblk: *mut opj_tcd_cblk_dec_t,
    cblk_len: OPJ_UINT32,
    t1: &mut opj_t1_t,
    p_manager: &mut opj_event_mgr,
) -> Result<HtCodeblockLayout, HtDecodeError> {
    let zero_bplanes = (*cblk).Mb.wrapping_add(1u32).wrapping_sub((*cblk).numbps);
    let mut num_passes = if (*cblk).numsegs > 0u32 {
        (*(*cblk).segs.offset(0)).real_num_passes
    } else {
        0u32
    };
    num_passes = (num_passes as core::ffi::c_uint).wrapping_add(if (*cblk).numsegs > 1u32 {
        (*(*cblk).segs.offset(1)).real_num_passes
    } else {
        0u32
    }) as OPJ_UINT32;
    let lengths1 = if num_passes > 0u32 {
        (*(*cblk).segs.offset(0)).len
    } else {
        0u32
    };
    let lengths2 = if num_passes > 1u32 {
        (*(*cblk).segs.offset(1)).len
    } else {
        0u32
    };
    let width = (*cblk).x1 - (*cblk).x0;
    let height = (*cblk).y1 - (*cblk).y0;
    let stride = width;
    if num_passes > 1u32 && lengths2 == 0u32 {
        event_msg!(p_manager, EVT_WARNING,
                        "A malformed codeblock that has more than one coding pass, but zero length for 2nd and potentially the 3rd pass in an HT codeblock.\n");
        num_passes = 1;
    }
    if num_passes > 3u32 {
        event_msg!(p_manager, EVT_ERROR,
                        "We do not support more than 3 coding passes in an HT codeblock; This codeblocks has %d passes.\n", num_passes);
        return Err(HtDecodeError::InvalidCodeblock);
    }
    if (*cblk).Mb > 30u32 {
        event_msg!(p_manager, EVT_ERROR,
                        "32 bits are not enough to decode this codeblock, since the number of bitplane, %d, is larger than 30.\n", (*cblk).Mb);
        return Err(HtDecodeError::InvalidCodeblock);
    }
    if zero_bplanes > (*cblk).Mb {
        event_msg!(p_manager, EVT_ERROR,
                        "Malformed HT codeblock. Decoding this codeblock is stopped. There are %d zero bitplanes in %d bitplanes.\n", zero_bplanes,
                        (*cblk).Mb);
        return Err(HtDecodeError::InvalidCodeblock);
    } else if zero_bplanes == (*cblk).Mb && num_passes > 1u32 {
        if !t1.ht_cleanup_clamp_warning_emitted {
            t1.ht_cleanup_clamp_warning_emitted = true;
            event_msg!(p_manager, EVT_WARNING,
                              "Malformed HT codeblock. When the number of zero planes bitplanes is equal to the number of bitplanes, only the cleanup pass makes sense, but we have %d passes in this codeblock. Therefore, only the cleanup pass will be decoded. This message will not be displayed again.\n",
                              num_passes);
        }
        num_passes = 1;
    }
    let p = (*cblk).numbps;
    let zero_bplanes_p1 = zero_bplanes.wrapping_add(1u32);
    if lengths1 < 2u32 || lengths1 > cblk_len || lengths1.wrapping_add(lengths2) > cblk_len {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Malformed HT codeblock. Invalid codeblock length values.\n",
        );
        return Err(HtDecodeError::InvalidCodeblock);
    }
    Ok(HtCodeblockLayout {
        zero_bplanes,
        num_passes,
        lengths1,
        lengths2,
        width,
        height,
        stride,
        p,
        zero_bplanes_p1,
    })
}

/// Read `lcup` / `scup` from cleanup-pass tail bytes.
pub(crate) unsafe fn read_ht_lcup_scup(
    coded_data: *mut OPJ_UINT8,
    lengths1: OPJ_UINT32,
    p_manager: &mut opj_event_mgr,
) -> Result<(core::ffi::c_int, core::ffi::c_int), HtDecodeError> {
    let lcup = lengths1 as core::ffi::c_int;
    let scup = ((*coded_data.offset((lcup - 1i32) as isize) as core::ffi::c_int) << 4i32)
        + (*coded_data.offset((lcup - 2i32) as isize) as core::ffi::c_int & 0xfi32);
    if scup < 2i32 || scup > lcup || scup > 4079i32 {
        event_msg!(p_manager, EVT_ERROR,
                        "Malformed HT codeblock. One of the following condition is not met: 2 <= Scup <= min(Lcup, 4079)\n");
        return Err(HtDecodeError::InvalidCodeblock);
    }
    Ok((lcup, scup))
}

/// Initialize MEL / VLC / MagSgn / SPP / MRP readers (guidance `init_ht_readers`).
pub(crate) unsafe fn init_ht_readers(
    mel: &mut dec_mel_t,
    vlc: &mut rev_struct_t,
    magsgn: &mut frwd_struct_t,
    sigprop: &mut frwd_struct_t,
    magref: &mut rev_struct_t,
    coded_data: *mut OPJ_UINT8,
    lcup: core::ffi::c_int,
    scup: core::ffi::c_int,
    lengths1: OPJ_UINT32,
    lengths2: OPJ_UINT32,
    num_passes: OPJ_UINT32,
    p_manager: &mut opj_event_mgr,
) -> Result<(), HtDecodeError> {
    if !mel_init(mel, coded_data, lcup, scup) {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Malformed HT codeblock.  Incorrect MEL segment sequence.\n"
        );
        return Err(HtDecodeError::InvalidCodeblock);
    }
    rev_init(vlc, coded_data, lcup, scup);
    frwd_init(magsgn, coded_data, lcup - scup, 0xff as OPJ_UINT32);
    if num_passes > 1u32 {
        frwd_init(
            sigprop,
            coded_data.offset(lengths1 as isize),
            lengths2 as core::ffi::c_int,
            0 as OPJ_UINT32,
        );
    }
    if num_passes > 2u32 {
        rev_init_mrp(
            magref,
            coded_data,
            lengths1 as core::ffi::c_int,
            lengths2 as core::ffi::c_int,
        );
    }
    Ok(())
}

/// Final pass: convert decoded magnitudes to signed coefficients (end of `decode_cblk_impl`).
pub(crate) unsafe fn finalize_ht_coefficients(
    decoded_data: *mut OPJ_UINT32,
    width: OPJ_INT32,
    height: OPJ_INT32,
    stride: OPJ_INT32,
) {
    let mut y = 0i32;
    while y < height {
        let mut sp = (decoded_data as *mut OPJ_INT32).offset((y * stride) as isize);
        let mut x = 0i32;
        while x < width {
            let mut val_17 = *sp & 0x7fffffffi32;
            *sp = if *sp as OPJ_UINT32 & 0x80000000u32 != 0 {
                -val_17
            } else {
                val_17
            };
            x += 1;
            sp = sp.offset(1);
        }
        y += 1;
    }
}
