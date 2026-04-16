use crate::event::*;
use crate::openjpeg::*;
use crate::t1_ht_luts::*;
use crate::tier1::opj_t1_t;

#[cfg(feature = "profiler")]
use crate::profiler::{Section, Span};

use super::errors::HtDecodeError;
use super::frwd::{frwd_advance, frwd_fetch};
use super::helpers::{count_leading_zeros, population_count};
use super::mel::mel_get_run;
use super::options::HtDecodeOptions;
use super::phases::{
    finalize_ht_coefficients, init_ht_readers, parse_ht_codeblock_layout, prepare_ht_buffers_phase,
    read_ht_lcup_scup,
};
use super::rev::{rev_advance, rev_advance_mrp, rev_fetch, rev_fetch_mrp};
use super::types::{dec_mel_t, frwd_struct_t, rev_struct_t};
use super::uvlc::{decode_init_uvlc_pair, decode_noninit_uvlc_pair};

extern "C" {
    fn memcpy(
        _: *mut core::ffi::c_void,
        _: *const core::ffi::c_void,
        _: usize,
    ) -> *mut core::ffi::c_void;

    fn memset(_: *mut core::ffi::c_void, _: core::ffi::c_int, _: usize) -> *mut core::ffi::c_void;
}

pub(crate) fn opj_t1_ht_decode_cblk(
    mut t1: &mut opj_t1_t,
    mut cblk: *mut opj_tcd_cblk_dec_t,
    mut _orient: OPJ_UINT32,
    mut roishift: OPJ_UINT32,
    mut cblksty: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
    mut _check_pterm: OPJ_BOOL,
    _options: HtDecodeOptions,
) -> OPJ_BOOL {
    #[cfg(feature = "profiler")]
    let _span_ht_decode = Span::new(Section::Tier1Block);
    match unsafe { decode_cblk_impl(t1, cblk, roishift, cblksty, p_manager) } {
        Ok(()) => 1i32,
        Err(_e) => 0i32,
    }
}

unsafe fn decode_cblk_impl(
    mut t1: &mut opj_t1_t,
    mut cblk: *mut opj_tcd_cblk_dec_t,
    mut roishift: OPJ_UINT32,
    mut cblksty: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> Result<(), HtDecodeError> {
    let mut cblkdata = std::ptr::null_mut::<OPJ_BYTE>(); // fetched data from VLC bitstream
    let mut coded_data = std::ptr::null_mut::<OPJ_UINT8>(); // loop indices
    let mut decoded_data = std::ptr::null_mut::<OPJ_UINT32>();
    let mut num_passes: OPJ_UINT32 = 0;
    let mut lengths1: OPJ_UINT32 = 0;
    let mut lengths2: OPJ_UINT32 = 0;
    let mut width: OPJ_INT32 = 0;
    let mut height: OPJ_INT32 = 0;
    let mut stride: OPJ_INT32 = 0;
    let mut pflags = std::ptr::null_mut::<OPJ_UINT32>();
    let mut sigma1 = std::ptr::null_mut::<OPJ_UINT32>();
    let mut sigma2 = std::ptr::null_mut::<OPJ_UINT32>();
    let mut mbr1 = std::ptr::null_mut::<OPJ_UINT32>();
    let mut mbr2 = std::ptr::null_mut::<OPJ_UINT32>();
    let mut sip = std::ptr::null_mut::<OPJ_UINT32>();
    let mut sip_shift: OPJ_UINT32 = 0;
    let mut p: OPJ_UINT32 = 0;
    let mut zero_bplanes_p1: OPJ_UINT32 = 0;
    let mut lcup: core::ffi::c_int = 0;
    let mut scup: core::ffi::c_int = 0;
    let mut mel = dec_mel_t {
        data: std::ptr::null_mut::<OPJ_UINT8>(),
        tmp: 0,
        bits: 0,
        size: 0,
        unstuff: 0,
        k: 0,
        num_runs: 0,
        runs: 0,
    };
    let mut vlc = rev_struct_t {
        data: std::ptr::null_mut::<OPJ_UINT8>(),
        tmp: 0,
        bits: 0,
        size: 0,
        unstuff: 0,
    };
    let mut magsgn = frwd_struct_t {
        data: std::ptr::null::<OPJ_UINT8>(),
        tmp: 0,
        bits: 0,
        unstuff: 0,
        size: 0,
        X: 0,
    };
    let mut sigprop = frwd_struct_t {
        data: std::ptr::null::<OPJ_UINT8>(),
        tmp: 0,
        bits: 0,
        unstuff: 0,
        size: 0,
        X: 0,
    };
    let mut magref = rev_struct_t {
        data: std::ptr::null_mut::<OPJ_UINT8>(),
        tmp: 0,
        bits: 0,
        size: 0,
        unstuff: 0,
    };
    let mut lsp = std::ptr::null_mut::<OPJ_UINT8>();
    let mut line_state = std::ptr::null_mut::<OPJ_UINT8>();
    let mut run: core::ffi::c_int = 0;
    let mut vlc_val: OPJ_UINT32 = 0;
    let mut qinf: [OPJ_UINT32; 2] = [0; 2];
    let mut c_q: OPJ_UINT32 = 0;
    let mut sp = std::ptr::null_mut::<OPJ_UINT32>();
    let mut x: OPJ_INT32 = 0;
    let mut y: OPJ_INT32 = 0;
    let mut stripe_causal = (cblksty & 0x8u32 != 0u32) as core::ffi::c_int;
    let mut cblk_len = 0 as OPJ_UINT32;
    // stops unused parameter message
    // stops unused parameter message
    // We ignor orient, because the same decoder is used for all subbands
    // We also ignore check_pterm, because I am not sure how it applies
    if roishift != 0u32 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "We do not support ROI in decoding HT codeblocks\n",
        );
        return Err(HtDecodeError::InvalidCodeblock);
    }
    prepare_ht_buffers_phase(t1, cblk)?;
    if (*cblk).Mb == 0u32 {
        return Ok(());
    }
    /* numbps = Mb + 1 - zero_bplanes, Mb = Kmax, zero_bplanes = missing_msbs */
    /* Compute whole codeblock length from chunk lengths */
    cblk_len = 0 as OPJ_UINT32;
    let mut i: OPJ_UINT32 = 0;
    i = 0 as OPJ_UINT32;
    while i < (*cblk).numchunks {
        cblk_len = (cblk_len as core::ffi::c_uint)
            .wrapping_add((*(*cblk).chunks.offset(i as isize)).len)
            as OPJ_UINT32;
        i += 1;
    }
    if (*cblk).numchunks > 1u32 || t1.mustuse_cblkdatabuffer != 0 {
        let mut i_0: OPJ_UINT32 = 0;
        /* Allocate temporary memory if needed */
        let needed = cblk_len as usize;
        if t1.cblkdatabuffer.len() < needed {
            t1.cblkdatabuffer.resize(needed, 0);
        }

        /* Concatenate all chunks */
        cblkdata = t1.cblkdatabuffer.as_mut_ptr();
        cblk_len = 0 as OPJ_UINT32;
        i_0 = 0 as OPJ_UINT32;
        while i_0 < (*cblk).numchunks {
            memcpy(
                cblkdata.offset(cblk_len as isize) as *mut core::ffi::c_void,
                (*(*cblk).chunks.offset(i_0 as isize)).data as *const core::ffi::c_void,
                (*(*cblk).chunks.offset(i_0 as isize)).len as usize,
            );
            cblk_len = (cblk_len as core::ffi::c_uint)
                .wrapping_add((*(*cblk).chunks.offset(i_0 as isize)).len)
                as OPJ_UINT32;
            i_0 += 1;
        }
    } else if (*cblk).numchunks == 1u32 {
        cblkdata = (*(*cblk).chunks.offset(0)).data
    } else {
        /* Not sure if that can happen in practice, but avoid Coverity to */
        /* think we will dereference a null cblkdta pointer */
        return Ok(());
    }
    // OPJ_BYTE* coded_data is a pointer to bitstream
    coded_data = cblkdata;
    // OPJ_UINT32* decoded_data is a pointer to decoded codeblock data buf.
    decoded_data = t1.scratch.coeffs.as_mut_ptr() as *mut OPJ_UINT32;
    let layout = parse_ht_codeblock_layout(cblk, cblk_len, t1, p_manager)?;
    num_passes = layout.num_passes;
    lengths1 = layout.lengths1;
    lengths2 = layout.lengths2;
    width = layout.width;
    height = layout.height;
    stride = layout.stride;
    p = layout.p;
    zero_bplanes_p1 = layout.zero_bplanes_p1;
    /*  sigma1 and sigma2 contains significant (i.e., non-zero) pixel
     *  locations.  The buffers are used interchangeably, because we need
     *  more than 4 rows of significance information at a given time.
     *  Each 32 bits contain significance information for 4 rows of 8
     *  columns each.  If we denote 32 bits by 0xaaaaaaaa, the each "a" is
     *  called a nibble and has significance information for 4 rows.
     *  The least significant nibble has information for the first column,
     *  and so on. The nibble's LSB is for the first row, and so on.
     *  Since, at most, we can have 1024 columns in a quad, we need 128
     *  entries; we added 1 for convenience when propagation of signifcance
     *  goes outside the structure
     *  To work in OpenJPEG these buffers has been expanded to 132.
     */
    // OPJ_UINT32 *pflags, *sigma1, *sigma2, *mbr1, *mbr2;
    pflags = t1.scratch.flags.words.as_mut_ptr() as *mut OPJ_UINT32;
    sigma1 = pflags;
    sigma2 = sigma1.offset(132);
    // mbr arrangement is similar to sigma; mbr contains locations
    // that become significant during significance propagation pass
    mbr1 = sigma2.offset(132);
    mbr2 = mbr1.offset(132);
    //a pointer to sigma
    sip = sigma1; //pointers to arrays to be used interchangeably
    sip_shift = 0 as OPJ_UINT32; //the amount of shift needed for sigma
    let (lcup_i, scup_i) = read_ht_lcup_scup(coded_data, lengths1, p_manager)?;
    lcup = lcup_i;
    scup = scup_i;
    init_ht_readers(
        &mut mel,
        &mut vlc,
        &mut magsgn,
        &mut sigprop,
        &mut magref,
        coded_data,
        lcup,
        scup,
        lengths1,
        lengths2,
        num_passes,
        p_manager,
    )?;
    /* * State storage
     *  One byte per quad; for 1024 columns, or 512 quads, we need
     *  512 bytes. We are using 2 extra bytes one on the left and one on
     *  the right for convenience.
     *
     *  The MSB bit in each byte is (\sigma^nw | \sigma^n), and the 7 LSBs
     *  contain max(E^nw | E^n)
     */
    // 514 is enough for a block width of 1024, +2 extra
    // here expanded to 528
    line_state = mbr2.offset(132) as *mut OPJ_UINT8;
    //initial 2 lines
    // ///////////////
    lsp = line_state; // point to line state
    *lsp.offset(0) = 0 as OPJ_UINT8; // for initial row of quad, we set to 0
    run = mel_get_run(&mut mel); // decode runs of events from MEL bitstrm
                                 // data represented as runs of 0 events
                                 // See mel_decode description
    qinf[1_usize] = 0 as OPJ_UINT32; // quad info decoded from VLC bitstream
    qinf[0_usize] = qinf[1_usize]; // context for quad q
    c_q = 0 as OPJ_UINT32; // decoded codeblock samples
    sp = decoded_data;
    // vlc_val;                 // fetched data from VLC bitstream
    x = 0i32;
    while x < width {
        // one iteration per quad pair
        let mut U_q: [OPJ_UINT32; 2] = [0; 2]; // u values for the quad pair
        let mut uvlc_mode: OPJ_UINT32 = 0;
        let mut consumed_bits: OPJ_UINT32 = 0;
        let mut m_n: OPJ_UINT32 = 0;
        let mut v_n: OPJ_UINT32 = 0;
        let mut ms_val: OPJ_UINT32 = 0;
        let mut locs: OPJ_UINT32 = 0;
        // decode VLC
        // ///////////
        //first quad
        // Get the head of the VLC bitstream. One fetch is enough for two
        // quads, since the largest VLC code is 7 bits, and maximum number of
        // bits used for u is 8.  Therefore for two quads we need 30 bits
        // (if we include unstuffing, then 32 bits are enough, since we have
        // a maximum of one stuffing per two bytes)
        vlc_val = rev_fetch(&mut vlc);
        //decode VLC using the context c_q and the head of the VLC bitstream
        qinf[0_usize] = vlc_tbl0[(c_q << 7i32 | vlc_val & 0x7fu32) as usize] as OPJ_UINT32;
        if c_q == 0u32 {
            // if zero context, we need to use one MEL event
            run -= 2i32; //the number of 0 events is multiplied by 2, so subtract 2
                         // Is the run terminated in 1? if so, use decoded VLC code,
                         // otherwise, discard decoded data, since we will decoded again
                         // using a different context
            qinf[0_usize] = if run == -(1i32) { qinf[0_usize] } else { 0u32 };
            // is run -1 or -2? this means a run has been consumed
            if run < 0i32 {
                run = mel_get_run(&mut mel)
                // get another run
            }
        }
        // prepare context for the next quad; eqn. 1 in ITU T.814
        c_q = (qinf[0_usize] & 0x10u32) >> 4i32 | (qinf[0_usize] & 0xe0u32) >> 5i32;
        //remove data from vlc stream (0 bits are removed if qinf is not used)
        vlc_val = rev_advance(&mut vlc, qinf[0_usize] & 0x7u32);
        //update sigma
        // The update depends on the value of x; consider one OPJ_UINT32
        // if x is 0, 8, 16 and so on, then this line update c locations
        //      nibble (4 bits) number   0 1 2 3 4 5 6 7
        //                         LSB   c c 0 0 0 0 0 0
        //                               c c 0 0 0 0 0 0
        //                               0 0 0 0 0 0 0 0
        //                               0 0 0 0 0 0 0 0
        // if x is 4, 12, 20, then this line update locations c
        //      nibble (4 bits) number   0 1 2 3 4 5 6 7
        //                         LSB   0 0 0 0 c c 0 0
        //                               0 0 0 0 c c 0 0
        //                               0 0 0 0 0 0 0 0
        //                               0 0 0 0 0 0 0 0
        *sip |=
            ((qinf[0_usize] & 0x30u32) >> 4i32 | (qinf[0_usize] & 0xc0u32) >> 2i32) << sip_shift;
        //second quad
        qinf[1_usize] = 0 as OPJ_UINT32;
        if (x + 2i32) < width {
            // do not run if codeblock is narrower
            //decode VLC using the context c_q and the head of the VLC bitstream
            qinf[1_usize] = vlc_tbl0[(c_q << 7i32 | vlc_val & 0x7fu32) as usize] as OPJ_UINT32;
            // if context is zero, use one MEL event
            if c_q == 0u32 {
                //zero context
                run -= 2i32; //subtract 2, since events number if multiplied by 2
                             // if event is 0, discard decoded qinf
                qinf[1_usize] = if run == -(1i32) { qinf[1_usize] } else { 0u32 };
                if run < 0i32 {
                    // have we consumed all events in a run
                    run = mel_get_run(&mut mel)
                    // if yes, then get another run
                }
            }
            //prepare context for the next quad, eqn. 1 in ITU T.814
            c_q = (qinf[1_usize] & 0x10u32) >> 4i32 | (qinf[1_usize] & 0xe0u32) >> 5i32;
            //remove data from vlc stream, if qinf is not used, cwdlen is 0
            vlc_val = rev_advance(&mut vlc, qinf[1_usize] & 0x7u32)
        }
        //update sigma
        // The update depends on the value of x; consider one OPJ_UINT32
        // if x is 0, 8, 16 and so on, then this line update c locations
        //      nibble (4 bits) number   0 1 2 3 4 5 6 7
        //                         LSB   0 0 c c 0 0 0 0
        //                               0 0 c c 0 0 0 0
        //                               0 0 0 0 0 0 0 0
        //                               0 0 0 0 0 0 0 0
        // if x is 4, 12, 20, then this line update locations c
        //      nibble (4 bits) number   0 1 2 3 4 5 6 7
        //                         LSB   0 0 0 0 0 0 c c
        //                               0 0 0 0 0 0 c c
        //                               0 0 0 0 0 0 0 0
        //                               0 0 0 0 0 0 0 0
        *sip |= (qinf[1_usize] & 0x30u32 | (qinf[1_usize] & 0xc0u32) << 2i32)
            << (4u32).wrapping_add(sip_shift); // move sigma pointer to next entry
        sip = sip.offset(if x & 0x7i32 != 0 { 1i32 } else { 0i32 } as isize); // increment/decrement sip_shift by 16
        sip_shift ^= 0x10u32;
        // retrieve u
        // ///////////
        // uvlc_mode is made up of u_offset bits from the quad pair
        uvlc_mode = (qinf[0_usize] & 0x8u32) >> 3i32 | (qinf[1_usize] & 0x8u32) >> 2i32;
        if uvlc_mode == 3u32 {
            // if both u_offset are set, get an event from
            // the MEL run of events
            run -= 2i32; //subtract 2, since events number if multiplied by 2
            uvlc_mode = (uvlc_mode as core::ffi::c_uint).wrapping_add(if run == -(1i32) {
                1i32
            } else {
                0i32
            }
                as core::ffi::c_uint) as OPJ_UINT32; //increment uvlc_mode if event is 1
            if run < 0i32 {
                // if run is consumed (run is -1 or -2), get another run
                run = mel_get_run(&mut mel)
            }
        }
        //decode uvlc_mode to get u for both quads
        let uvlc_init = decode_init_uvlc_pair(vlc_val, uvlc_mode);
        consumed_bits = uvlc_init.consumed_bits;
        U_q[0_usize] = uvlc_init.u0;
        U_q[1_usize] = uvlc_init.u1;
        if U_q[0_usize] > zero_bplanes_p1 || U_q[1_usize] > zero_bplanes_p1 {
            event_msg!(p_manager, EVT_ERROR,
                            "Malformed HT codeblock. Decoding this codeblock is stopped. U_q is larger than zero bitplanes + 1 \n");
            return Err(HtDecodeError::InvalidCodeblock);
        }
        //consume u bits in the VLC code
        vlc_val = rev_advance(&mut vlc, consumed_bits);
        //decode magsgn and update line_state
        // ///////////////////////////////////
        //We obtain a mask for the samples locations that needs evaluation
        locs = 0xff as OPJ_UINT32;
        if x + 4i32 > width {
            locs >>= (x + 4i32 - width) << 1i32
            // limits width
        } // limits height
        locs = if height > 1i32 {
            locs
        } else {
            (locs) & 0x55u32
        };
        if ((qinf[0_usize] & 0xf0u32) >> 4i32 | qinf[1_usize] & 0xf0u32) & !locs != 0 {
            event_msg!(p_manager, EVT_ERROR,
                            "Malformed HT codeblock. VLC code produces significant samples outside the codeblock area.\n");
            return Err(HtDecodeError::InvalidCodeblock);
        }
        //first quad, starting at first sample in quad and moving on
        if qinf[0_usize] & 0x10u32 != 0 {
            //is it significant? (sigma_n)
            let mut val: OPJ_UINT32 = 0; //get 32 bits of magsgn data
            ms_val = frwd_fetch(&mut magsgn); //evaluate m_n (number of bits
            m_n = U_q[0_usize].wrapping_sub(qinf[0_usize] >> 12i32 & 1u32);
            // to read from bitstream), using EMB e_k
            frwd_advance(&mut magsgn, m_n); //consume m_n
            val = ms_val << 31i32; //get sign bit
            v_n = ms_val & ((1u32) << m_n).wrapping_sub(1u32); //keep only m_n bits
            v_n |= ((qinf[0_usize] & 0x100u32) >> 8i32) << m_n; //add EMB e_1 as MSB
            v_n |= 1u32; //add center of bin
                         //v_n now has 2 * (\mu - 1) + 0.5 with correct sign bit
                         //add 2 to make it 2*\mu+0.5, shift it up to missing MSBs
            *sp.offset(0) = val | v_n.wrapping_add(2u32) << p.wrapping_sub(1u32)
        } else if locs & 0x1u32 != 0 {
            // if this is inside the codeblock, set the
            *sp.offset(0) = 0 as OPJ_UINT32
            // sample to zero
        }
        if qinf[0_usize] & 0x20u32 != 0 {
            //sigma_n
            let mut val_0: OPJ_UINT32 = 0; //get 32 bits
            let mut t: OPJ_UINT32 = 0; //m_n, uses EMB e_k
            ms_val = frwd_fetch(&mut magsgn); //consume m_n
            m_n = U_q[0_usize].wrapping_sub(qinf[0_usize] >> 13i32 & 1u32); //get sign bit
            frwd_advance(&mut magsgn, m_n); //keep only m_n bits
            val_0 = ms_val << 31i32; //add EMB e_1
            v_n = ms_val & ((1u32) << m_n).wrapping_sub(1u32); //bin center
            v_n |= ((qinf[0_usize] & 0x200u32) >> 9i32) << m_n;
            v_n |= 1u32;
            //v_n now has 2 * (\mu - 1) + 0.5 with correct sign bit
            //add 2 to make it 2*\mu+0.5, shift it up to missing MSBs
            *sp.offset(stride as isize) = val_0 | v_n.wrapping_add(2u32) << p.wrapping_sub(1u32);
            //update line_state: bit 7 (\sigma^N), and E^N
            t = (*lsp.offset(0) as core::ffi::c_int & 0x7fi32) as OPJ_UINT32; // keep E^NW
            v_n = (32u32).wrapping_sub(count_leading_zeros(v_n));
            *lsp.offset(0) = (0x80u32 | (if t > v_n { t } else { v_n })) as OPJ_UINT8
        } else if locs & 0x2u32 != 0 {
            // if this is inside the codeblock, set the
            *sp.offset(stride as isize) = 0 as OPJ_UINT32
            // sample to zero
        } // move to next quad information
        lsp = lsp.offset(1); // move to next column of samples
        sp = sp.offset(1);
        //this is similar to the above two samples
        if qinf[0_usize] & 0x40u32 != 0 {
            let mut val_1: OPJ_UINT32 = 0; //m_n
            ms_val = frwd_fetch(&mut magsgn); //center of bin
            m_n = U_q[0_usize].wrapping_sub(qinf[0_usize] >> 14i32 & 1u32);
            frwd_advance(&mut magsgn, m_n);
            val_1 = ms_val << 31i32;
            v_n = ms_val & ((1u32) << m_n).wrapping_sub(1u32);
            v_n |= ((qinf[0_usize] & 0x400u32) >> 10i32) << m_n;
            v_n |= 1u32;
            *sp.offset(0) = val_1 | v_n.wrapping_add(2u32) << p.wrapping_sub(1u32)
        } else if locs & 0x4u32 != 0 {
            *sp.offset(0) = 0 as OPJ_UINT32
        }
        *lsp.offset(0) = 0 as OPJ_UINT8;
        if qinf[0_usize] & 0x80u32 != 0 {
            let mut val_2: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[0_usize].wrapping_sub(qinf[0_usize] >> 15i32 & 1u32);
            frwd_advance(&mut magsgn, m_n);
            val_2 = ms_val << 31i32;
            v_n = ms_val & ((1u32) << m_n).wrapping_sub(1u32);
            v_n |= ((qinf[0_usize] & 0x800u32) >> 11i32) << m_n;
            v_n |= 1u32;
            *sp.offset(stride as isize) = val_2 | v_n.wrapping_add(2u32) << p.wrapping_sub(1u32);
            //line_state: bit 7 (\sigma^NW), and E^NW for next quad
            *lsp.offset(0) = (0x80u32 | (32u32).wrapping_sub(count_leading_zeros(v_n))) as OPJ_UINT8
        } else if locs & 0x8u32 != 0 {
            //if outside set to 0
            *sp.offset(stride as isize) = 0 as OPJ_UINT32
        } //move to next column
        sp = sp.offset(1);
        //second quad
        if qinf[1_usize] & 0x10u32 != 0 {
            let mut val_3: OPJ_UINT32 = 0; //m_n
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[1_usize].wrapping_sub(qinf[1_usize] >> 12i32 & 1u32);
            frwd_advance(&mut magsgn, m_n);
            val_3 = ms_val << 31i32;
            v_n = ms_val & ((1u32) << m_n).wrapping_sub(1u32);
            v_n |= ((qinf[1_usize] & 0x100u32) >> 8i32) << m_n;
            v_n |= 1u32;
            *sp.offset(0) = val_3 | v_n.wrapping_add(2u32) << p.wrapping_sub(1u32)
        } else if locs & 0x10u32 != 0 {
            *sp.offset(0) = 0 as OPJ_UINT32
        }
        if qinf[1_usize] & 0x20u32 != 0 {
            let mut val_4: OPJ_UINT32 = 0;
            let mut t_0: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            //max(E^NW, E^N) | s
            m_n = U_q[1_usize].wrapping_sub(qinf[1_usize] >> 13i32 & 1u32); //m_n
            frwd_advance(&mut magsgn, m_n);
            val_4 = ms_val << 31i32;
            v_n = ms_val & ((1u32) << m_n).wrapping_sub(1u32);
            v_n |= ((qinf[1_usize] & 0x200u32) >> 9i32) << m_n;
            v_n |= 1u32;
            *sp.offset(stride as isize) = val_4 | v_n.wrapping_add(2u32) << p.wrapping_sub(1u32);
            t_0 = (*lsp.offset(0) as core::ffi::c_int & 0x7fi32) as OPJ_UINT32;
            v_n = (32u32).wrapping_sub(count_leading_zeros(v_n));
            *lsp.offset(0) = (0x80u32 | (if t_0 > v_n { t_0 } else { v_n })) as OPJ_UINT8
        } else if locs & 0x20u32 != 0 {
            *sp.offset(stride as isize) = 0 as OPJ_UINT32
            //update line_state: bit 7 (\sigma^N), and E^N
            //E^NW
            //E^N
            //no need to update line_state
        } //move line state to next quad
        lsp = lsp.offset(1); //move to next sample
        sp = sp.offset(1); //m_n
        if qinf[1_usize] & 0x40u32 != 0 {
            let mut val_5: OPJ_UINT32 = 0; //m_n
            ms_val = frwd_fetch(&mut magsgn); //center of bin
            m_n = U_q[1_usize].wrapping_sub(qinf[1_usize] >> 14i32 & 1u32);
            frwd_advance(&mut magsgn, m_n);
            val_5 = ms_val << 31i32;
            v_n = ms_val & ((1u32) << m_n).wrapping_sub(1u32);
            v_n |= ((qinf[1_usize] & 0x400u32) >> 10i32) << m_n;
            v_n |= 1u32;
            *sp.offset(0) = val_5 | v_n.wrapping_add(2u32) << p.wrapping_sub(1u32)
        } else if locs & 0x40u32 != 0 {
            *sp.offset(0) = 0 as OPJ_UINT32
        }
        *lsp.offset(0) = 0 as OPJ_UINT8;
        if qinf[1_usize] & 0x80u32 != 0 {
            let mut val_6: OPJ_UINT32 = 0;
            ms_val = frwd_fetch(&mut magsgn);
            m_n = U_q[1_usize].wrapping_sub(qinf[1_usize] >> 15i32 & 1u32);
            frwd_advance(&mut magsgn, m_n);
            val_6 = ms_val << 31i32;
            v_n = ms_val & ((1u32) << m_n).wrapping_sub(1u32);
            v_n |= ((qinf[1_usize] & 0x800u32) >> 11i32) << m_n;
            v_n |= 1u32;
            *sp.offset(stride as isize) = val_6 | v_n.wrapping_add(2u32) << p.wrapping_sub(1u32);
            //line_state: bit 7 (\sigma^NW), and E^NW for next quad
            *lsp.offset(0) = (0x80u32 | (32u32).wrapping_sub(count_leading_zeros(v_n))) as OPJ_UINT8
        } else if locs & 0x80u32 != 0 {
            *sp.offset(stride as isize) = 0 as OPJ_UINT32
        }
        sp = sp.offset(1);
        x += 4i32
    }
    //non-initial lines
    // ////////////////////////
    y = 2i32;
    while y < height {
        /*done at the end of loop*/
        let mut sip_0 = std::ptr::null_mut::<OPJ_UINT32>(); // shift sigma to the upper half od the nibble
        let mut ls0: OPJ_UINT8 = 0; //move back to 0 (it might have been at 0x10)
        let mut x_0: OPJ_INT32 = 0; //choose sigma array
        sip_shift ^= 0x2u32; // read the line state value
        sip_shift &= 0xffffffefu32; // and set it to zero
        sip_0 = if y & 0x4i32 != 0 { sigma2 } else { sigma1 }; // generated samples
        lsp = line_state; // context
        ls0 = *lsp.offset(0);
        *lsp.offset(0) = 0 as OPJ_UINT8;
        sp = decoded_data.offset((y * stride) as isize);
        c_q = 0 as OPJ_UINT32;
        x_0 = 0i32;
        while x_0 < width {
            let mut U_q_0: [OPJ_UINT32; 2] = [0; 2];
            let mut uvlc_mode_0: OPJ_UINT32 = 0;
            let mut consumed_bits_0: OPJ_UINT32 = 0;
            let mut m_n_0: OPJ_UINT32 = 0;
            let mut v_n_0: OPJ_UINT32 = 0;
            let mut ms_val_0: OPJ_UINT32 = 0;
            let mut locs_0: OPJ_UINT32 = 0;
            // decode vlc
            // ///////////
            //first quad
            // get context, eqn. 2 ITU T.814
            // c_q has \sigma^W | \sigma^SW
            c_q |= (ls0 as core::ffi::c_int >> 7i32) as core::ffi::c_uint; //\sigma^NW | \sigma^N
            c_q |= (*lsp.offset(1) as core::ffi::c_int >> 5i32 & 0x4i32) as core::ffi::c_uint; //\sigma^NE | \sigma^NF
                                                                                               //the following is very similar to previous code, so please refer to
                                                                                               // that
            vlc_val = rev_fetch(&mut vlc);
            qinf[0_usize] = vlc_tbl1[(c_q << 7i32 | vlc_val & 0x7fu32) as usize] as OPJ_UINT32;
            if c_q == 0u32 {
                //zero context
                run -= 2i32;
                qinf[0_usize] = if run == -(1i32) { qinf[0_usize] } else { 0u32 };
                if run < 0i32 {
                    run = mel_get_run(&mut mel)
                }
            }
            //prepare context for the next quad, \sigma^W | \sigma^SW
            c_q = (qinf[0_usize] & 0x40u32) >> 5i32 | (qinf[0_usize] & 0x80u32) >> 6i32;
            //remove data from vlc stream
            vlc_val = rev_advance(&mut vlc, qinf[0_usize] & 0x7u32);
            //update sigma
            // The update depends on the value of x and y; consider one OPJ_UINT32
            // if x is 0, 8, 16 and so on, and y is 2, 6, etc., then this
            // line update c locations
            //      nibble (4 bits) number   0 1 2 3 4 5 6 7
            //                         LSB   0 0 0 0 0 0 0 0
            //                               0 0 0 0 0 0 0 0
            //                               c c 0 0 0 0 0 0
            //                               c c 0 0 0 0 0 0
            *sip_0 |= ((qinf[0_usize] & 0x30u32) >> 4i32 | (qinf[0_usize] & 0xc0u32) >> 2i32)
                << sip_shift;
            //second quad
            qinf[1_usize] = 0 as OPJ_UINT32;
            if (x_0 + 2i32) < width {
                c_q |= (*lsp.offset(1) as core::ffi::c_int >> 7i32) as core::ffi::c_uint;
                c_q |= (*lsp.offset(2) as core::ffi::c_int >> 5i32 & 0x4i32) as core::ffi::c_uint;
                qinf[1_usize] = vlc_tbl1[(c_q << 7i32 | vlc_val & 0x7fu32) as usize] as OPJ_UINT32;
                if c_q == 0u32 {
                    //zero context
                    run -= 2i32;
                    qinf[1_usize] = if run == -(1i32) { qinf[1_usize] } else { 0u32 };
                    if run < 0i32 {
                        run = mel_get_run(&mut mel)
                    }
                }
                //prepare context for the next quad
                c_q = (qinf[1_usize] & 0x40u32) >> 5i32 | (qinf[1_usize] & 0x80u32) >> 6i32;
                //remove data from vlc stream
                vlc_val = rev_advance(&mut vlc, qinf[1_usize] & 0x7u32)
            }
            //update sigma
            *sip_0 |= (qinf[1_usize] & 0x30u32 | (qinf[1_usize] & 0xc0u32) << 2i32)
                << (4u32).wrapping_add(sip_shift);
            sip_0 = sip_0.offset(if x_0 & 0x7i32 != 0 { 1i32 } else { 0i32 } as isize);
            sip_shift ^= 0x10u32;
            //retrieve u
            // //////////
            uvlc_mode_0 = (qinf[0_usize] & 0x8u32) >> 3i32 | (qinf[1_usize] & 0x8u32) >> 2i32;
            let uvlc_ni = decode_noninit_uvlc_pair(vlc_val, uvlc_mode_0);
            consumed_bits_0 = uvlc_ni.consumed_bits;
            U_q_0[0_usize] = uvlc_ni.u0;
            U_q_0[1_usize] = uvlc_ni.u1;
            vlc_val = rev_advance(&mut vlc, consumed_bits_0);
            //calculate E^max and add it to U_q, eqns 5 and 6 in ITU T.814
            if qinf[0_usize] & 0xf0u32 & (qinf[0_usize] & 0xf0u32).wrapping_sub(1u32) != 0 {
                // is \gamma_q 1?
                let mut E = ls0 as core::ffi::c_uint & 0x7fu32; //max(E, E^NE, E^NF)
                E = if E > *lsp.offset(1) as core::ffi::c_uint & 0x7fu32 {
                    E
                } else {
                    (*lsp.offset(1) as core::ffi::c_uint) & 0x7fu32
                };
                //since U_q already has u_q + 1, we subtract 2 instead of 1
                U_q_0[0_usize] = (U_q_0[0_usize] as core::ffi::c_uint).wrapping_add(if E > 2u32 {
                    E.wrapping_sub(2u32)
                } else {
                    0u32
                }) as OPJ_UINT32
            }
            if qinf[1_usize] & 0xf0u32 & (qinf[1_usize] & 0xf0u32).wrapping_sub(1u32) != 0 {
                //is \gamma_q 1?
                let mut E_0 = *lsp.offset(1) as core::ffi::c_uint & 0x7fu32; //max(E, E^NE, E^NF)
                E_0 = if E_0 > *lsp.offset(2) as core::ffi::c_uint & 0x7fu32 {
                    E_0
                } else {
                    (*lsp.offset(2) as core::ffi::c_uint) & 0x7fu32
                };
                //since U_q already has u_q + 1, we subtract 2 instead of 1
                U_q_0[1_usize] = (U_q_0[1_usize] as core::ffi::c_uint).wrapping_add(if E_0 > 2u32 {
                    E_0.wrapping_sub(2u32)
                } else {
                    0u32
                }) as OPJ_UINT32
            } //for next double quad
            if U_q_0[0_usize] > zero_bplanes_p1 || U_q_0[1_usize] > zero_bplanes_p1 {
                event_msg!(p_manager, EVT_ERROR,
                                "Malformed HT codeblock. Decoding this codeblock is stopped. U_q islarger than bitplanes + 1 \n");
                return Err(HtDecodeError::InvalidCodeblock);
            }
            ls0 = *lsp.offset(2);
            let fresh14 = &mut (*lsp.offset(2));
            *fresh14 = 0 as OPJ_UINT8;
            *lsp.offset(1) = *fresh14;
            //decode magsgn and update line_state
            // ///////////////////////////////////
            //locations where samples need update
            locs_0 = 0xff as OPJ_UINT32;
            if x_0 + 4i32 > width {
                locs_0 >>= (x_0 + 4i32 - width) << 1i32
            }
            locs_0 = if y + 2i32 <= height {
                locs_0
            } else {
                (locs_0) & 0x55u32
            };
            if ((qinf[0_usize] & 0xf0u32) >> 4i32 | qinf[1_usize] & 0xf0u32) & !locs_0 != 0 {
                event_msg!(p_manager, EVT_ERROR,
                              "Malformed HT codeblock. VLC code produces significant samples outside the codeblock area.\n");
                return Err(HtDecodeError::InvalidCodeblock);
            }
            if qinf[0_usize] & 0x10u32 != 0 {
                //sigma_n
                let mut val_7: OPJ_UINT32 = 0; //m_n
                ms_val_0 = frwd_fetch(&mut magsgn); //center of bin
                m_n_0 = U_q_0[0_usize].wrapping_sub(qinf[0_usize] >> 12i32 & 1u32);
                frwd_advance(&mut magsgn, m_n_0);
                val_7 = ms_val_0 << 31i32;
                v_n_0 = ms_val_0 & ((1u32) << m_n_0).wrapping_sub(1u32);
                v_n_0 |= ((qinf[0_usize] & 0x100u32) >> 8i32) << m_n_0;
                v_n_0 |= 1u32;
                *sp.offset(0) = val_7 | v_n_0.wrapping_add(2u32) << p.wrapping_sub(1u32)
            } else if locs_0 & 0x1u32 != 0 {
                *sp.offset(0) = 0 as OPJ_UINT32
            }
            if qinf[0_usize] & 0x20u32 != 0 {
                //sigma_n
                let mut val_8: OPJ_UINT32 = 0; //m_n
                let mut t_1: OPJ_UINT32 = 0; //center of bin
                ms_val_0 = frwd_fetch(&mut magsgn);
                m_n_0 = U_q_0[0_usize].wrapping_sub(qinf[0_usize] >> 13i32 & 1u32);
                frwd_advance(&mut magsgn, m_n_0);
                val_8 = ms_val_0 << 31i32;
                v_n_0 = ms_val_0 & ((1u32) << m_n_0).wrapping_sub(1u32);
                v_n_0 |= ((qinf[0_usize] & 0x200u32) >> 9i32) << m_n_0;
                v_n_0 |= 1u32;
                *sp.offset(stride as isize) =
                    val_8 | v_n_0.wrapping_add(2u32) << p.wrapping_sub(1u32);
                //update line_state: bit 7 (\sigma^N), and E^N
                t_1 = (*lsp.offset(0) as core::ffi::c_int & 0x7fi32) as OPJ_UINT32; //E^NW
                v_n_0 = (32u32).wrapping_sub(count_leading_zeros(v_n_0));
                *lsp.offset(0) = (0x80u32 | (if t_1 > v_n_0 { t_1 } else { v_n_0 })) as OPJ_UINT8
            } else if locs_0 & 0x2u32 != 0 {
                *sp.offset(stride as isize) = 0 as OPJ_UINT32
                //no need to update line_state
            }
            lsp = lsp.offset(1);
            sp = sp.offset(1);
            if qinf[0_usize] & 0x40u32 != 0 {
                //sigma_n
                let mut val_9: OPJ_UINT32 = 0; //m_n
                ms_val_0 = frwd_fetch(&mut magsgn); //center of bin
                m_n_0 = U_q_0[0_usize].wrapping_sub(qinf[0_usize] >> 14i32 & 1u32);
                frwd_advance(&mut magsgn, m_n_0);
                val_9 = ms_val_0 << 31i32;
                v_n_0 = ms_val_0 & ((1u32) << m_n_0).wrapping_sub(1u32);
                v_n_0 |= ((qinf[0_usize] & 0x400u32) >> 10i32) << m_n_0;
                v_n_0 |= 1u32;
                *sp.offset(0) = val_9 | v_n_0.wrapping_add(2u32) << p.wrapping_sub(1u32)
            } else if locs_0 & 0x4u32 != 0 {
                *sp.offset(0) = 0 as OPJ_UINT32
            }
            if qinf[0_usize] & 0x80u32 != 0 {
                //sigma_n
                let mut val_10: OPJ_UINT32 = 0; //m_n
                ms_val_0 = frwd_fetch(&mut magsgn); //center of bin
                m_n_0 = U_q_0[0_usize].wrapping_sub(qinf[0_usize] >> 15i32 & 1u32);
                frwd_advance(&mut magsgn, m_n_0);
                val_10 = ms_val_0 << 31i32;
                v_n_0 = ms_val_0 & ((1u32) << m_n_0).wrapping_sub(1u32);
                v_n_0 |= ((qinf[0_usize] & 0x800u32) >> 11i32) << m_n_0;
                v_n_0 |= 1u32;
                *sp.offset(stride as isize) =
                    val_10 | v_n_0.wrapping_add(2u32) << p.wrapping_sub(1u32);
                //update line_state: bit 7 (\sigma^NW), and E^NW for next quad
                *lsp.offset(0) =
                    (0x80u32 | (32u32).wrapping_sub(count_leading_zeros(v_n_0))) as OPJ_UINT8
            } else if locs_0 & 0x8u32 != 0 {
                *sp.offset(stride as isize) = 0 as OPJ_UINT32
            }
            sp = sp.offset(1);
            if qinf[1_usize] & 0x10u32 != 0 {
                //sigma_n
                let mut val_11: OPJ_UINT32 = 0; //m_n
                ms_val_0 = frwd_fetch(&mut magsgn); //center of bin
                m_n_0 = U_q_0[1_usize].wrapping_sub(qinf[1_usize] >> 12i32 & 1u32);
                frwd_advance(&mut magsgn, m_n_0);
                val_11 = ms_val_0 << 31i32;
                v_n_0 = ms_val_0 & ((1u32) << m_n_0).wrapping_sub(1u32);
                v_n_0 |= ((qinf[1_usize] & 0x100u32) >> 8i32) << m_n_0;
                v_n_0 |= 1u32;
                *sp.offset(0) = val_11 | v_n_0.wrapping_add(2u32) << p.wrapping_sub(1u32)
            } else if locs_0 & 0x10u32 != 0 {
                *sp.offset(0) = 0 as OPJ_UINT32
            }
            if qinf[1_usize] & 0x20u32 != 0 {
                //sigma_n
                let mut val_12: OPJ_UINT32 = 0; //m_n
                let mut t_2: OPJ_UINT32 = 0; //center of bin
                ms_val_0 = frwd_fetch(&mut magsgn);
                m_n_0 = U_q_0[1_usize].wrapping_sub(qinf[1_usize] >> 13i32 & 1u32);
                frwd_advance(&mut magsgn, m_n_0);
                val_12 = ms_val_0 << 31i32;
                v_n_0 = ms_val_0 & ((1u32) << m_n_0).wrapping_sub(1u32);
                v_n_0 |= ((qinf[1_usize] & 0x200u32) >> 9i32) << m_n_0;
                v_n_0 |= 1u32;
                *sp.offset(stride as isize) =
                    val_12 | v_n_0.wrapping_add(2u32) << p.wrapping_sub(1u32);
                //update line_state: bit 7 (\sigma^N), and E^N
                t_2 = (*lsp.offset(0) as core::ffi::c_int & 0x7fi32) as OPJ_UINT32; //E^NW
                v_n_0 = (32u32).wrapping_sub(count_leading_zeros(v_n_0));
                *lsp.offset(0) = (0x80u32 | (if t_2 > v_n_0 { t_2 } else { v_n_0 })) as OPJ_UINT8
            } else if locs_0 & 0x20u32 != 0 {
                *sp.offset(stride as isize) = 0 as OPJ_UINT32
                //no need to update line_state
            }
            lsp = lsp.offset(1);
            sp = sp.offset(1);
            if qinf[1_usize] & 0x40u32 != 0 {
                //sigma_n
                let mut val_13: OPJ_UINT32 = 0; //m_n
                ms_val_0 = frwd_fetch(&mut magsgn); //center of bin
                m_n_0 = U_q_0[1_usize].wrapping_sub(qinf[1_usize] >> 14i32 & 1u32);
                frwd_advance(&mut magsgn, m_n_0);
                val_13 = ms_val_0 << 31i32;
                v_n_0 = ms_val_0 & ((1u32) << m_n_0).wrapping_sub(1u32);
                v_n_0 |= ((qinf[1_usize] & 0x400u32) >> 10i32) << m_n_0;
                v_n_0 |= 1u32;
                *sp.offset(0) = val_13 | v_n_0.wrapping_add(2u32) << p.wrapping_sub(1u32)
            } else if locs_0 & 0x40u32 != 0 {
                *sp.offset(0) = 0 as OPJ_UINT32
            }
            if qinf[1_usize] & 0x80u32 != 0 {
                //sigma_n
                let mut val_14: OPJ_UINT32 = 0; //m_n
                ms_val_0 = frwd_fetch(&mut magsgn); //center of bin
                m_n_0 = U_q_0[1_usize].wrapping_sub(qinf[1_usize] >> 15i32 & 1u32);
                frwd_advance(&mut magsgn, m_n_0);
                val_14 = ms_val_0 << 31i32;
                v_n_0 = ms_val_0 & ((1u32) << m_n_0).wrapping_sub(1u32);
                v_n_0 |= ((qinf[1_usize] & 0x800u32) >> 11i32) << m_n_0;
                v_n_0 |= 1u32;
                *sp.offset(stride as isize) =
                    val_14 | v_n_0.wrapping_add(2u32) << p.wrapping_sub(1u32);
                //update line_state: bit 7 (\sigma^NW), and E^NW for next quad
                *lsp.offset(0) =
                    (0x80u32 | (32u32).wrapping_sub(count_leading_zeros(v_n_0))) as OPJ_UINT8
            } else if locs_0 & 0x80u32 != 0 {
                *sp.offset(stride as isize) = 0 as OPJ_UINT32
            }
            sp = sp.offset(1);
            x_0 += 4i32
        }
        y += 2i32;
        if num_passes > 1u32 && y & 3i32 == 0i32 {
            //executed at multiples of 4
            // This is for SPP and potentially MRP
            if num_passes > 2u32 {
                //do MRP
                // select the current stripe
                let mut cur_sig = if y & 0x4i32 != 0 { sigma1 } else { sigma2 };
                // the address of the data that needs updating
                let mut dpp = decoded_data.offset(((y - 4i32) * stride) as isize); // half the center of the bin
                let mut half = (1u32) << p.wrapping_sub(2u32);
                let mut i_1: OPJ_INT32 = 0;
                i_1 = 0i32;
                while i_1 < width {
                    //Process one entry from sigma array at a time
                    // Each nibble (4 bits) in the sigma array represents 4 rows,
                    // and the 32 bits contain 8 columns
                    let mut cwd = rev_fetch_mrp(&mut magref); // get 32 bit data
                    let fresh15 = cur_sig; // 32 bit that will be processed now
                    cur_sig = cur_sig.offset(1); // a mask for a column in sig
                    let mut sig = *fresh15; // next column in decode samples
                    let mut col_mask = 0xfu32;
                    let mut dp = dpp.offset(i_1 as isize);
                    if sig != 0 {
                        // if any of the 32 bits are set
                        let mut j: core::ffi::c_int = 0;
                        j = 0i32;
                        while j < 8i32 {
                            //one column at a time
                            if sig & col_mask != 0 {
                                // lowest nibble
                                let mut sample_mask = 0x11111111u32 & col_mask; //LSB
                                if sig & sample_mask != 0 {
                                    //if LSB is set
                                    let mut sym: OPJ_UINT32 = 0; // decoded value cannot be zero
                                    assert!(*dp.offset(0) != 0u32);
                                    sym = cwd & 1u32;
                                    // remove center of bin if sym is 0
                                    let fresh16 = &mut (*dp.offset(0)); // put half the center of bin
                                    *fresh16 ^= (1u32).wrapping_sub(sym) << p.wrapping_sub(1u32); //next row
                                    let fresh17 = &mut (*dp.offset(0));
                                    *fresh17 |= half;
                                    cwd >>= 1i32
                                }
                                sample_mask = (sample_mask as core::ffi::c_uint)
                                    .wrapping_add(sample_mask)
                                    as OPJ_UINT32
                                    as OPJ_UINT32;
                                if sig & sample_mask != 0 {
                                    let mut sym_0: OPJ_UINT32 = 0;
                                    assert!(*dp.offset(stride as isize) != 0u32);
                                    sym_0 = cwd & 1u32;
                                    let fresh18 = &mut (*dp.offset(stride as isize));
                                    *fresh18 ^= (1u32).wrapping_sub(sym_0) << p.wrapping_sub(1u32);
                                    let fresh19 = &mut (*dp.offset(stride as isize));
                                    *fresh19 |= half;
                                    cwd >>= 1i32
                                }
                                sample_mask = (sample_mask as core::ffi::c_uint)
                                    .wrapping_add(sample_mask)
                                    as OPJ_UINT32
                                    as OPJ_UINT32;
                                if sig & sample_mask != 0 {
                                    let mut sym_1: OPJ_UINT32 = 0;
                                    assert!(*dp.offset((2i32 * stride) as isize) != 0u32);
                                    sym_1 = cwd & 1u32;
                                    let fresh20 = &mut (*dp.offset((2i32 * stride) as isize));
                                    *fresh20 ^= (1u32).wrapping_sub(sym_1) << p.wrapping_sub(1u32);
                                    let fresh21 = &mut (*dp.offset((2i32 * stride) as isize));
                                    *fresh21 |= half;
                                    cwd >>= 1i32
                                }
                                sample_mask = (sample_mask as core::ffi::c_uint)
                                    .wrapping_add(sample_mask)
                                    as OPJ_UINT32
                                    as OPJ_UINT32;
                                if sig & sample_mask != 0 {
                                    let mut sym_2: OPJ_UINT32 = 0;
                                    assert!(*dp.offset((3i32 * stride) as isize) != 0u32);
                                    sym_2 = cwd & 1u32;
                                    let fresh22 = &mut (*dp.offset((3i32 * stride) as isize));
                                    *fresh22 ^= (1u32).wrapping_sub(sym_2) << p.wrapping_sub(1u32);
                                    let fresh23 = &mut (*dp.offset((3i32 * stride) as isize));
                                    *fresh23 |= half;
                                    cwd >>= 1i32
                                }
                                sample_mask = (sample_mask as core::ffi::c_uint)
                                    .wrapping_add(sample_mask)
                                    as OPJ_UINT32
                                    as OPJ_UINT32
                            }
                            col_mask <<= 4i32;
                            j += 1;
                            dp = dp.offset(1)
                            //next column
                        }
                    }
                    // consume data according to the number of bits set
                    rev_advance_mrp(&mut magref, population_count(sig));
                    i_1 += 8i32
                }
            }
            if y >= 4i32 {
                // update mbr array at the end of each stripe
                //generate mbr corresponding to a stripe
                let mut sig_0 = if y & 0x4i32 != 0 { sigma1 } else { sigma2 };
                let mut mbr = if y & 0x4i32 != 0 { mbr1 } else { mbr2 };
                //data is processed in patches of 8 columns, each
                // each 32 bits in sigma1 or mbr1 represent 4 rows
                //integrate horizontally
                let mut prev = 0 as OPJ_UINT32; // previous columns
                let mut i_2: OPJ_INT32 = 0;
                i_2 = 0i32;
                while i_2 < width {
                    let mut t_3: OPJ_UINT32 = 0;
                    let mut z: OPJ_UINT32 = 0;
                    //remove already significance samples
                    *mbr.offset(0) = *sig_0.offset(0); //start with significant samples
                    let fresh24 = &mut (*mbr.offset(0)); //for first column, left neighbors
                    *fresh24 |= prev >> 28i32; //left neighbors
                    let fresh25 = &mut (*mbr.offset(0)); //right neighbors
                    *fresh25 |= *sig_0.offset(0) << 4i32; //for last column, right neighbors
                    let fresh26 = &mut (*mbr.offset(0)); // for next group of columns
                    *fresh26 |= *sig_0.offset(0) >> 4i32;
                    let fresh27 = &mut (*mbr.offset(0));
                    *fresh27 |= *sig_0.offset(1) << 28i32;
                    prev = *sig_0.offset(0);
                    t_3 = *mbr.offset(0);
                    z = *mbr.offset(0);
                    z |= (t_3 & 0x77777777u32) << 1i32;
                    z |= (t_3 & 0xeeeeeeeeu32) >> 1i32;
                    *mbr.offset(0) = z & !*sig_0.offset(0);
                    i_2 += 8i32;
                    mbr = mbr.offset(1);
                    sig_0 = sig_0.offset(1)
                }
            }
            if y >= 8i32 {
                //integrate vertically
                //above neighbors
                //below neighbors
                //wait until 8 rows has been processed
                let mut cur_sig_0 = std::ptr::null_mut::<OPJ_UINT32>();
                let mut cur_mbr = std::ptr::null_mut::<OPJ_UINT32>();
                let mut nxt_sig = std::ptr::null_mut::<OPJ_UINT32>();
                let mut nxt_mbr = std::ptr::null_mut::<OPJ_UINT32>();
                let mut prev_0: OPJ_UINT32 = 0;
                let mut val_15: OPJ_UINT32 = 0;
                let mut i_3: OPJ_INT32 = 0;
                // add membership from the next stripe, obtained above
                cur_sig_0 = if y & 0x4i32 != 0 { sigma2 } else { sigma1 }; //future samples
                cur_mbr = if y & 0x4i32 != 0 { mbr2 } else { mbr1 }; // the columns before these group of 8 columns
                nxt_sig = if y & 0x4i32 != 0 { sigma1 } else { sigma2 };
                prev_0 = 0 as OPJ_UINT32;
                i_3 = 0i32;
                while i_3 < width {
                    let mut t_4 = *nxt_sig.offset(0);
                    //remove already significance samples
                    t_4 |= prev_0 >> 28i32; //for first column, left neighbors
                    t_4 |= *nxt_sig.offset(0) << 4i32; //left neighbors
                    t_4 |= *nxt_sig.offset(0) >> 4i32; //right neighbors
                    t_4 |= *nxt_sig.offset(1) << 28i32; //for last column, right neighbors
                    prev_0 = *nxt_sig.offset(0); // for next group of columns
                    if stripe_causal == 0 {
                        let fresh28 = &mut (*cur_mbr.offset(0));
                        *fresh28 |= (t_4 & 0x11111111u32) << 3i32
                        //propagate up to cur_mbr
                    }
                    let fresh29 = &mut (*cur_mbr.offset(0));
                    *fresh29 &= !*cur_sig_0.offset(0);
                    i_3 += 8i32;
                    cur_mbr = cur_mbr.offset(1);
                    cur_sig_0 = cur_sig_0.offset(1);
                    nxt_sig = nxt_sig.offset(1)
                }
                //find new locations and get signs
                cur_sig_0 = if y & 0x4i32 != 0 { sigma2 } else { sigma1 }; //future samples
                cur_mbr = if y & 0x4i32 != 0 { mbr2 } else { mbr1 }; //future samples
                nxt_sig = if y & 0x4i32 != 0 { sigma1 } else { sigma2 }; // sample values for newly discovered
                nxt_mbr = if y & 0x4i32 != 0 { mbr1 } else { mbr2 };
                val_15 = (3u32) << p.wrapping_sub(2u32);
                // significant samples including the bin center
                i_3 = 0i32;
                while i_3 < width {
                    let mut ux: OPJ_UINT32 = 0;
                    let mut tx: OPJ_UINT32 = 0;
                    let mut mbr_0 = *cur_mbr;
                    let mut new_sig = 0 as OPJ_UINT32;
                    if mbr_0 != 0 {
                        //are there any samples that might be significant
                        let mut n: OPJ_INT32 = 0; //get 32 bits
                        n = 0i32; //address for decoded samples
                        while n < 8i32 {
                            let mut col_mask_0: OPJ_UINT32 = 0; //a mask to select a column
                            let mut inv_sig: OPJ_UINT32 = 0; // insignificant samples
                            let mut end: OPJ_INT32 = 0;
                            let mut j_0: OPJ_INT32 = 0;
                            let mut cwd_0 = frwd_fetch(&mut sigprop);
                            let mut cnt = 0 as OPJ_UINT32;
                            let mut dp_0 = decoded_data.offset(((y - 8i32) * stride) as isize);
                            dp_0 = dp_0.offset((i_3 + n) as isize);
                            col_mask_0 = (0xfu32) << (4i32 * n);
                            inv_sig = !*cur_sig_0.offset(0);
                            //find the last sample we operate on
                            end = if n + 4i32 + i_3 < width {
                                (n) + 4i32
                            } else {
                                (width) - i_3
                            };
                            j_0 = n;
                            while j_0 < end {
                                let mut sample_mask_0: OPJ_UINT32 = 0;
                                if col_mask_0 & mbr_0 != 0u32 {
                                    //scan mbr to find a new significant sample
                                    sample_mask_0 = 0x11111111u32 & col_mask_0; // LSB
                                    if mbr_0 & sample_mask_0 != 0 {
                                        assert!(*dp_0.offset(0) == 0u32);
                                        if cwd_0 & 1u32 != 0 {
                                            //consume bit and increment number of
                                            //consumed bits
                                            //if this sample has become significant
                                            // must propagate it to nearby samples
                                            let mut t_5: OPJ_UINT32 = 0; // new significant samples
                                            new_sig |= sample_mask_0; // propagation to neighbors
                                            t_5 = (0x32u32) << (j_0 * 4i32); // next row
                                            mbr_0 |= t_5 & inv_sig
                                        }
                                        cwd_0 >>= 1i32;
                                        cnt += 1;
                                    }
                                    sample_mask_0 = (sample_mask_0 as core::ffi::c_uint)
                                        .wrapping_add(sample_mask_0)
                                        as OPJ_UINT32;
                                    if mbr_0 & sample_mask_0 != 0 {
                                        assert!(*dp_0.offset(stride as isize) == 0u32);
                                        if cwd_0 & 1u32 != 0 {
                                            let mut t_6: OPJ_UINT32 = 0;
                                            new_sig |= sample_mask_0;
                                            t_6 = (0x74u32) << (j_0 * 4i32);
                                            mbr_0 |= t_6 & inv_sig
                                        }
                                        cwd_0 >>= 1i32;
                                        cnt += 1;
                                    }
                                    sample_mask_0 = (sample_mask_0 as core::ffi::c_uint)
                                        .wrapping_add(sample_mask_0)
                                        as OPJ_UINT32;
                                    if mbr_0 & sample_mask_0 != 0 {
                                        assert!(*dp_0.offset((2i32 * stride) as isize) == 0u32);
                                        if cwd_0 & 1u32 != 0 {
                                            let mut t_7: OPJ_UINT32 = 0;
                                            new_sig |= sample_mask_0;
                                            t_7 = (0xe8u32) << (j_0 * 4i32);
                                            mbr_0 |= t_7 & inv_sig
                                        }
                                        cwd_0 >>= 1i32;
                                        cnt += 1;
                                    }
                                    sample_mask_0 = (sample_mask_0 as core::ffi::c_uint)
                                        .wrapping_add(sample_mask_0)
                                        as OPJ_UINT32;
                                    if mbr_0 & sample_mask_0 != 0 {
                                        assert!(*dp_0.offset((3i32 * stride) as isize) == 0u32);
                                        if cwd_0 & 1u32 != 0 {
                                            let mut t_8: OPJ_UINT32 = 0;
                                            new_sig |= sample_mask_0;
                                            t_8 = (0xc0u32) << (j_0 * 4i32);
                                            mbr_0 |= t_8 & inv_sig
                                        }
                                        cwd_0 >>= 1i32;
                                        cnt += 1;
                                    }
                                }
                                //no samples need checking
                                j_0 += 1;
                                dp_0 = dp_0.offset(1);
                                col_mask_0 <<= 4i32
                            }
                            //obtain signs here
                            if new_sig & (0xffffu32) << (4i32 * n) != 0 {
                                //if any
                                let mut col_mask_1: OPJ_UINT32 = 0; // decoded samples address
                                let mut j_1: OPJ_INT32 = 0; //mask to select a column
                                let mut dp_1 = decoded_data.offset(((y - 8i32) * stride) as isize);
                                dp_1 = dp_1.offset((i_3 + n) as isize);
                                col_mask_1 = (0xfu32) << (4i32 * n);
                                j_1 = n;
                                while j_1 < end {
                                    let mut sample_mask_1: OPJ_UINT32 = 0;
                                    if col_mask_1 & new_sig != 0u32 {
                                        //scan 4 signs
                                        sample_mask_1 = 0x11111111u32 & col_mask_1;
                                        if new_sig & sample_mask_1 != 0 {
                                            assert!(*dp_1.offset(0) == 0u32);
                                            //consume bit and increment number
                                            //of consumed bits
                                            let fresh30 = &mut (*dp_1.offset(0)); //put value and sign
                                            *fresh30 |= (cwd_0 & 1u32) << 31i32 | val_15;
                                            cwd_0 >>= 1i32;
                                            cnt += 1;
                                        }
                                        sample_mask_1 = (sample_mask_1 as core::ffi::c_uint)
                                            .wrapping_add(sample_mask_1)
                                            as OPJ_UINT32;
                                        if new_sig & sample_mask_1 != 0 {
                                            assert!(*dp_1.offset(stride as isize) == 0u32);
                                            let fresh31 = &mut (*dp_1.offset(stride as isize));
                                            *fresh31 |= (cwd_0 & 1u32) << 31i32 | val_15;
                                            cwd_0 >>= 1i32;
                                            cnt += 1;
                                        }
                                        sample_mask_1 = (sample_mask_1 as core::ffi::c_uint)
                                            .wrapping_add(sample_mask_1)
                                            as OPJ_UINT32;
                                        if new_sig & sample_mask_1 != 0 {
                                            assert!(*dp_1.offset((2i32 * stride) as isize) == 0u32);
                                            let fresh32 =
                                                &mut (*dp_1.offset((2i32 * stride) as isize));
                                            *fresh32 |= (cwd_0 & 1u32) << 31i32 | val_15;
                                            cwd_0 >>= 1i32;
                                            cnt += 1;
                                        }
                                        sample_mask_1 = (sample_mask_1 as core::ffi::c_uint)
                                            .wrapping_add(sample_mask_1)
                                            as OPJ_UINT32;
                                        if new_sig & sample_mask_1 != 0 {
                                            assert!(*dp_1.offset((3i32 * stride) as isize) == 0u32);
                                            let fresh33 =
                                                &mut (*dp_1.offset((3i32 * stride) as isize));
                                            *fresh33 |= (cwd_0 & 1u32) << 31i32 | val_15;
                                            cwd_0 >>= 1i32;
                                            cnt += 1;
                                        }
                                    }
                                    //if non is significant
                                    j_1 += 1; //consume the bits from bitstrm
                                    dp_1 = dp_1.offset(1);
                                    col_mask_1 <<= 4i32
                                }
                            }
                            frwd_advance(&mut sigprop, cnt);
                            cnt = 0 as OPJ_UINT32;
                            //update the next 8 columns
                            if n == 4i32 {
                                //horizontally
                                let mut t_9 = new_sig >> 28i32;
                                t_9 |= (t_9 & 0xeu32) >> 1i32 | (t_9 & 7u32) << 1i32;
                                let fresh34 = &mut (*cur_mbr.offset(1));
                                *fresh34 |= t_9 & !*cur_sig_0.offset(1)
                            }
                            n += 4i32
                        }
                    }
                    //update the next stripe (vertically propagation)
                    new_sig |= *cur_sig_0.offset(0); //left and right neighbors
                    ux = (new_sig & 0x88888888u32) >> 3i32;
                    tx = ux | ux << 4i32 | ux >> 4i32;
                    if i_3 > 0i32 {
                        let fresh35 = &mut (*nxt_mbr.offset(-(1i32) as isize));
                        *fresh35 |= ux << 28i32 & !*nxt_sig.offset(-(1i32) as isize)
                    }
                    let fresh36 = &mut (*nxt_mbr.offset(0));
                    *fresh36 |= tx & !*nxt_sig.offset(0);
                    let fresh37 = &mut (*nxt_mbr.offset(1));
                    *fresh37 |= ux >> 28i32 & !*nxt_sig.offset(1);
                    i_3 += 8i32;
                    cur_sig_0 = cur_sig_0.offset(1);
                    cur_mbr = cur_mbr.offset(1);
                    nxt_sig = nxt_sig.offset(1);
                    nxt_mbr = nxt_mbr.offset(1)
                }
                //clear current sigma
                //mbr need not be cleared because it is overwritten
                cur_sig_0 = if y & 0x4i32 != 0 { sigma2 } else { sigma1 };
                memset(
                    cur_sig_0 as *mut core::ffi::c_void,
                    0i32,
                    (((width as OPJ_UINT32).wrapping_add(7u32) >> 3i32).wrapping_add(1u32) << 2i32)
                        as usize,
                );
            }
        }
    }
    //terminating
    if num_passes > 1u32 {
        let mut st: OPJ_INT32 = 0;
        let mut y_0: OPJ_INT32 = 0;
        if num_passes > 2u32 && (height & 3i32 == 1i32 || height & 3i32 == 2i32) {
            //do magref
            let mut cur_sig_1 = if height & 0x4i32 != 0 { sigma2 } else { sigma1 }; //reversed
            let mut dpp_0 = decoded_data.offset(((height & 0xfffffci32) * stride) as isize);
            let mut half_0 = (1u32) << p.wrapping_sub(2u32);
            let mut i_4: OPJ_INT32 = 0;
            i_4 = 0i32;
            while i_4 < width {
                let mut cwd_1 = rev_fetch_mrp(&mut magref);
                let fresh38 = cur_sig_1;
                cur_sig_1 = cur_sig_1.offset(1);
                let mut sig_1 = *fresh38;
                let mut col_mask_2 = 0xf as OPJ_UINT32;
                let mut dp_2 = dpp_0.offset(i_4 as isize);
                if sig_1 != 0 {
                    let mut j_2: core::ffi::c_int = 0;
                    j_2 = 0i32;
                    while j_2 < 8i32 {
                        if sig_1 & col_mask_2 != 0 {
                            let mut sample_mask_2 = 0x11111111u32 & col_mask_2;
                            if sig_1 & sample_mask_2 != 0 {
                                let mut sym_3: OPJ_UINT32 = 0;
                                assert!(*dp_2.offset(0) != 0u32);
                                sym_3 = cwd_1 & 1u32;
                                let fresh39 = &mut (*dp_2.offset(0));
                                *fresh39 ^= (1u32).wrapping_sub(sym_3) << p.wrapping_sub(1u32);
                                let fresh40 = &mut (*dp_2.offset(0));
                                *fresh40 |= half_0;
                                cwd_1 >>= 1i32
                            }
                            sample_mask_2 = (sample_mask_2 as core::ffi::c_uint)
                                .wrapping_add(sample_mask_2)
                                as OPJ_UINT32;
                            if sig_1 & sample_mask_2 != 0 {
                                let mut sym_4: OPJ_UINT32 = 0;
                                assert!(*dp_2.offset(stride as isize) != 0u32);
                                sym_4 = cwd_1 & 1u32;
                                let fresh41 = &mut (*dp_2.offset(stride as isize));
                                *fresh41 ^= (1u32).wrapping_sub(sym_4) << p.wrapping_sub(1u32);
                                let fresh42 = &mut (*dp_2.offset(stride as isize));
                                *fresh42 |= half_0;
                                cwd_1 >>= 1i32
                            }
                            sample_mask_2 = (sample_mask_2 as core::ffi::c_uint)
                                .wrapping_add(sample_mask_2)
                                as OPJ_UINT32;
                            if sig_1 & sample_mask_2 != 0 {
                                let mut sym_5: OPJ_UINT32 = 0;
                                assert!(*dp_2.offset((2i32 * stride) as isize) != 0u32);
                                sym_5 = cwd_1 & 1u32;
                                let fresh43 = &mut (*dp_2.offset((2i32 * stride) as isize));
                                *fresh43 ^= (1u32).wrapping_sub(sym_5) << p.wrapping_sub(1u32);
                                let fresh44 = &mut (*dp_2.offset((2i32 * stride) as isize));
                                *fresh44 |= half_0;
                                cwd_1 >>= 1i32
                            }
                            sample_mask_2 = (sample_mask_2 as core::ffi::c_uint)
                                .wrapping_add(sample_mask_2)
                                as OPJ_UINT32;
                            if sig_1 & sample_mask_2 != 0 {
                                let mut sym_6: OPJ_UINT32 = 0;
                                assert!(*dp_2.offset((3i32 * stride) as isize) != 0u32);
                                sym_6 = cwd_1 & 1u32;
                                let fresh45 = &mut (*dp_2.offset((3i32 * stride) as isize));
                                *fresh45 ^= (1u32).wrapping_sub(sym_6) << p.wrapping_sub(1u32);
                                let fresh46 = &mut (*dp_2.offset((3i32 * stride) as isize));
                                *fresh46 |= half_0;
                                cwd_1 >>= 1i32
                            }
                            sample_mask_2 = (sample_mask_2 as core::ffi::c_uint)
                                .wrapping_add(sample_mask_2)
                                as OPJ_UINT32
                        }
                        col_mask_2 <<= 4i32;
                        j_2 += 1;
                        dp_2 = dp_2.offset(1)
                    }
                }
                rev_advance_mrp(&mut magref, population_count(sig_1));
                i_4 += 8i32
            }
        }
        //do the last incomplete stripe
        // for cases of (height & 3) == 0 and 3
        // the should have been processed previously
        if height & 3i32 == 1i32 || height & 3i32 == 2i32 {
            //generate mbr of first stripe
            let mut sig_2 = if height & 0x4i32 != 0 { sigma2 } else { sigma1 };
            let mut mbr_1 = if height & 0x4i32 != 0 { mbr2 } else { mbr1 };
            //integrate horizontally
            let mut prev_1 = 0 as OPJ_UINT32;
            let mut i_5: OPJ_INT32 = 0;
            i_5 = 0i32;
            while i_5 < width {
                let mut t_10: OPJ_UINT32 = 0;
                let mut z_0: OPJ_UINT32 = 0;
                *mbr_1.offset(0) = *sig_2.offset(0);
                //remove already significance samples
                let fresh47 = &mut (*mbr_1.offset(0)); //for first column, left neighbors
                *fresh47 |= prev_1 >> 28i32; //left neighbors
                let fresh48 = &mut (*mbr_1.offset(0)); //left neighbors
                *fresh48 |= *sig_2.offset(0) << 4i32; //for last column, right neighbors
                let fresh49 = &mut (*mbr_1.offset(0));
                *fresh49 |= *sig_2.offset(0) >> 4i32;
                let fresh50 = &mut (*mbr_1.offset(0));
                *fresh50 |= *sig_2.offset(1) << 28i32;
                prev_1 = *sig_2.offset(0);
                t_10 = *mbr_1.offset(0);
                z_0 = *mbr_1.offset(0);
                z_0 |= (t_10 & 0x77777777u32) << 1i32;
                z_0 |= (t_10 & 0xeeeeeeeeu32) >> 1i32;
                *mbr_1.offset(0) = z_0 & !*sig_2.offset(0);
                i_5 += 8i32;
                mbr_1 = mbr_1.offset(1);
                sig_2 = sig_2.offset(1)
            }
        }
        st = height;
        st -= if height > 6i32 {
            ((height + 1i32) & 3i32) + 3i32
        } else {
            height
        };
        y_0 = st;
        while y_0 < height {
            let mut cur_sig_2 = std::ptr::null_mut::<OPJ_UINT32>();
            let mut cur_mbr_0 = std::ptr::null_mut::<OPJ_UINT32>();
            let mut nxt_sig_0 = std::ptr::null_mut::<OPJ_UINT32>();
            let mut nxt_mbr_0 = std::ptr::null_mut::<OPJ_UINT32>();
            let mut val_16: OPJ_UINT32 = 0;
            let mut i_6: OPJ_INT32 = 0;
            //integrate vertically
            //above neighbors
            //below neighbors
            let mut pattern = 0xffffffffu32; // a pattern needed samples
            if height - y_0 == 3i32 {
                pattern = 0x77777777u32
            } else if height - y_0 == 2i32 {
                pattern = 0x33333333u32
            } else if height - y_0 == 1i32 {
                pattern = 0x11111111u32
            }
            //add membership from the next stripe, obtained above
            if height - y_0 > 4i32 {
                let mut prev_2 = 0 as OPJ_UINT32; //for first column, left neighbors
                let mut i_7: OPJ_INT32 = 0; //left neighbors
                cur_sig_2 = if y_0 & 0x4i32 != 0 { sigma2 } else { sigma1 }; //left neighbors
                cur_mbr_0 = if y_0 & 0x4i32 != 0 { mbr2 } else { mbr1 }; //for last column, right neighbors
                nxt_sig_0 = if y_0 & 0x4i32 != 0 { sigma1 } else { sigma2 };
                i_7 = 0i32;
                while i_7 < width {
                    let mut t_11 = *nxt_sig_0.offset(0);
                    t_11 |= prev_2 >> 28i32;
                    t_11 |= *nxt_sig_0.offset(0) << 4i32;
                    t_11 |= *nxt_sig_0.offset(0) >> 4i32;
                    t_11 |= *nxt_sig_0.offset(1) << 28i32;
                    prev_2 = *nxt_sig_0.offset(0);
                    if stripe_causal == 0 {
                        let fresh51 = &mut (*cur_mbr_0.offset(0));
                        *fresh51 |= (t_11 & 0x11111111u32) << 3i32
                    }
                    //remove already significance samples
                    let fresh52 = &mut (*cur_mbr_0.offset(0));
                    *fresh52 &= !*cur_sig_2.offset(0);
                    i_7 += 8i32;
                    cur_mbr_0 = cur_mbr_0.offset(1);
                    cur_sig_2 = cur_sig_2.offset(1);
                    nxt_sig_0 = nxt_sig_0.offset(1)
                }
            }
            //find new locations and get signs
            cur_sig_2 = if y_0 & 0x4i32 != 0 { sigma2 } else { sigma1 }; //skip unneeded samples
            cur_mbr_0 = if y_0 & 0x4i32 != 0 { mbr2 } else { mbr1 };
            nxt_sig_0 = if y_0 & 0x4i32 != 0 { sigma1 } else { sigma2 };
            nxt_mbr_0 = if y_0 & 0x4i32 != 0 { mbr1 } else { mbr2 };
            val_16 = (3u32) << p.wrapping_sub(2u32);
            i_6 = 0i32;
            while i_6 < width {
                let mut mbr_2 = *cur_mbr_0 & pattern;
                let mut new_sig_0 = 0 as OPJ_UINT32;
                let mut ux_0: OPJ_UINT32 = 0;
                let mut tx_0: OPJ_UINT32 = 0;
                if mbr_2 != 0 {
                    let mut n_0: OPJ_INT32 = 0;
                    n_0 = 0i32;
                    while n_0 < 8i32 {
                        let mut col_mask_3: OPJ_UINT32 = 0;
                        let mut inv_sig_0: OPJ_UINT32 = 0;
                        let mut end_0: OPJ_INT32 = 0;
                        let mut j_3: OPJ_INT32 = 0;
                        let mut cwd_2 = frwd_fetch(&mut sigprop);
                        let mut cnt_0 = 0 as OPJ_UINT32;
                        let mut dp_3 = decoded_data.offset((y_0 * stride) as isize);
                        dp_3 = dp_3.offset((i_6 + n_0) as isize);
                        col_mask_3 = (0xfu32) << (4i32 * n_0);
                        inv_sig_0 = !*cur_sig_2.offset(0) & pattern;
                        end_0 = if n_0 + 4i32 + i_6 < width {
                            (n_0) + 4i32
                        } else {
                            (width) - i_6
                        };
                        j_3 = n_0;
                        while j_3 < end_0 {
                            let mut sample_mask_3: OPJ_UINT32 = 0;
                            if col_mask_3 & mbr_2 != 0u32 {
                                //scan 4 mbr
                                sample_mask_3 = 0x11111111u32 & col_mask_3;
                                if mbr_2 & sample_mask_3 != 0 {
                                    assert!(*dp_3.offset(0) == 0u32);
                                    if cwd_2 & 1u32 != 0 {
                                        let mut t_12: OPJ_UINT32 = 0;
                                        new_sig_0 |= sample_mask_3;
                                        t_12 = (0x32u32) << (j_3 * 4i32);
                                        mbr_2 |= t_12 & inv_sig_0
                                    }
                                    cwd_2 >>= 1i32;
                                    cnt_0 += 1;
                                }
                                sample_mask_3 = (sample_mask_3 as core::ffi::c_uint)
                                    .wrapping_add(sample_mask_3)
                                    as OPJ_UINT32;
                                if mbr_2 & sample_mask_3 != 0 {
                                    assert!(*dp_3.offset(stride as isize) == 0u32);
                                    if cwd_2 & 1u32 != 0 {
                                        let mut t_13: OPJ_UINT32 = 0;
                                        new_sig_0 |= sample_mask_3;
                                        t_13 = (0x74u32) << (j_3 * 4i32);
                                        mbr_2 |= t_13 & inv_sig_0
                                    }
                                    cwd_2 >>= 1i32;
                                    cnt_0 += 1;
                                }
                                sample_mask_3 = (sample_mask_3 as core::ffi::c_uint)
                                    .wrapping_add(sample_mask_3)
                                    as OPJ_UINT32;
                                if mbr_2 & sample_mask_3 != 0 {
                                    assert!(*dp_3.offset((2i32 * stride) as isize) == 0u32);
                                    if cwd_2 & 1u32 != 0 {
                                        let mut t_14: OPJ_UINT32 = 0;
                                        new_sig_0 |= sample_mask_3;
                                        t_14 = (0xe8u32) << (j_3 * 4i32);
                                        mbr_2 |= t_14 & inv_sig_0
                                    }
                                    cwd_2 >>= 1i32;
                                    cnt_0 += 1;
                                }
                                sample_mask_3 = (sample_mask_3 as core::ffi::c_uint)
                                    .wrapping_add(sample_mask_3)
                                    as OPJ_UINT32;
                                if mbr_2 & sample_mask_3 != 0 {
                                    assert!(*dp_3.offset((3i32 * stride) as isize) == 0u32);
                                    if cwd_2 & 1u32 != 0 {
                                        let mut t_15: OPJ_UINT32 = 0;
                                        new_sig_0 |= sample_mask_3;
                                        t_15 = (0xc0u32) << (j_3 * 4i32);
                                        mbr_2 |= t_15 & inv_sig_0
                                    }
                                    cwd_2 >>= 1i32;
                                    cnt_0 += 1;
                                }
                            }
                            j_3 += 1;
                            dp_3 = dp_3.offset(1);
                            col_mask_3 <<= 4i32
                        }
                        //signs here
                        if new_sig_0 & (0xffffu32) << (4i32 * n_0) != 0 {
                            let mut col_mask_4: OPJ_UINT32 = 0;
                            let mut j_4: OPJ_INT32 = 0;
                            let mut dp_4 = decoded_data.offset((y_0 * stride) as isize);
                            dp_4 = dp_4.offset((i_6 + n_0) as isize);
                            col_mask_4 = (0xfu32) << (4i32 * n_0);
                            j_4 = n_0;
                            while j_4 < end_0 {
                                let mut sample_mask_4: OPJ_UINT32 = 0;
                                if col_mask_4 & new_sig_0 != 0u32 {
                                    //scan 4 signs
                                    sample_mask_4 = 0x11111111u32 & col_mask_4;
                                    if new_sig_0 & sample_mask_4 != 0 {
                                        assert!(*dp_4.offset(0) == 0u32);
                                        let fresh53 = &mut (*dp_4.offset(0));
                                        *fresh53 |= (cwd_2 & 1u32) << 31i32 | val_16;
                                        cwd_2 >>= 1i32;
                                        cnt_0 += 1;
                                    }
                                    sample_mask_4 = (sample_mask_4 as core::ffi::c_uint)
                                        .wrapping_add(sample_mask_4)
                                        as OPJ_UINT32;
                                    if new_sig_0 & sample_mask_4 != 0 {
                                        assert!(*dp_4.offset(stride as isize) == 0u32);
                                        let fresh54 = &mut (*dp_4.offset(stride as isize));
                                        *fresh54 |= (cwd_2 & 1u32) << 31i32 | val_16;
                                        cwd_2 >>= 1i32;
                                        cnt_0 += 1;
                                    }
                                    sample_mask_4 = (sample_mask_4 as core::ffi::c_uint)
                                        .wrapping_add(sample_mask_4)
                                        as OPJ_UINT32;
                                    if new_sig_0 & sample_mask_4 != 0 {
                                        assert!(*dp_4.offset((2i32 * stride) as isize) == 0u32);
                                        let fresh55 = &mut (*dp_4.offset((2i32 * stride) as isize));
                                        *fresh55 |= (cwd_2 & 1u32) << 31i32 | val_16;
                                        cwd_2 >>= 1i32;
                                        cnt_0 += 1;
                                    }
                                    sample_mask_4 = (sample_mask_4 as core::ffi::c_uint)
                                        .wrapping_add(sample_mask_4)
                                        as OPJ_UINT32;
                                    if new_sig_0 & sample_mask_4 != 0 {
                                        assert!(*dp_4.offset((3i32 * stride) as isize) == 0u32);
                                        let fresh56 = &mut (*dp_4.offset((3i32 * stride) as isize));
                                        *fresh56 |= (cwd_2 & 1u32) << 31i32 | val_16;
                                        cwd_2 >>= 1i32;
                                        cnt_0 += 1;
                                    }
                                }
                                j_4 += 1;
                                dp_4 = dp_4.offset(1);
                                col_mask_4 <<= 4i32
                            }
                        }
                        frwd_advance(&mut sigprop, cnt_0);
                        cnt_0 = 0 as OPJ_UINT32;
                        //update next columns
                        if n_0 == 4i32 {
                            //horizontally
                            let mut t_16 = new_sig_0 >> 28i32;
                            t_16 |= (t_16 & 0xeu32) >> 1i32 | (t_16 & 7u32) << 1i32;
                            let fresh57 = &mut (*cur_mbr_0.offset(1));
                            *fresh57 |= t_16 & !*cur_sig_2.offset(1)
                        }
                        n_0 += 4i32
                    }
                }
                //propagate down (vertically propagation)
                new_sig_0 |= *cur_sig_2.offset(0);
                ux_0 = (new_sig_0 & 0x88888888u32) >> 3i32;
                tx_0 = ux_0 | ux_0 << 4i32 | ux_0 >> 4i32;
                if i_6 > 0i32 {
                    let fresh58 = &mut (*nxt_mbr_0.offset(-(1i32) as isize));
                    *fresh58 |= ux_0 << 28i32 & !*nxt_sig_0.offset(-(1i32) as isize)
                }
                let fresh59 = &mut (*nxt_mbr_0.offset(0));
                *fresh59 |= tx_0 & !*nxt_sig_0.offset(0);
                let fresh60 = &mut (*nxt_mbr_0.offset(1));
                *fresh60 |= ux_0 >> 28i32 & !*nxt_sig_0.offset(1);
                i_6 += 8i32;
                cur_sig_2 = cur_sig_2.offset(1);
                cur_mbr_0 = cur_mbr_0.offset(1);
                nxt_sig_0 = nxt_sig_0.offset(1);
                nxt_mbr_0 = nxt_mbr_0.offset(1)
            }
            y_0 += 4i32
        }
    }
    finalize_ht_coefficients(decoded_data, width, height, stride);
    Ok(())
}
