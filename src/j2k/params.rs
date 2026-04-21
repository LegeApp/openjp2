use super::J2KState;
use crate::cio::{opj_read_bytes_at, opj_write_bytes_at};
use crate::event::opj_event_mgr;
use crate::foundation::consts::event::{EVT_ERROR, EVT_WARNING};
use crate::openjpeg::{OPJ_BOOL, OPJ_INT32, OPJ_UINT32};
use crate::types::{opj_j2k, opj_tccp_t, opj_tcp_t};

/* *
 * Gets the size taken by writing a SPCod or SPCoc for the given tile and component.
 *
 * @param       p_j2k                   the J2K codec.
 * @param       p_tile_no               the tile index.
 * @param       p_comp_no               the component being outputted.
 *
 * @return      the number of bytes taken by the SPCod element.
 */
pub(crate) fn opj_j2k_get_SPCod_SPCoc_size(
    mut p_j2k: &mut opj_j2k,
    mut p_tile_no: OPJ_UINT32,
    mut p_comp_no: OPJ_UINT32,
) -> OPJ_UINT32 {
    assert!(p_tile_no < p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th));
    assert!(p_comp_no < p_j2k.private_image().numcomps);
    let l_tccp = &p_j2k.m_cp.tcps[p_tile_no as usize].tccps[p_comp_no as usize];
    if l_tccp.csty & 0x1u32 != 0 {
        (5u32).wrapping_add(l_tccp.numresolutions)
    } else {
        5u32
    }
}
/* *
 * Compare 2 a SPCod/ SPCoc elements, i.e. the coding style of a given component of a tile.
 *
 * @param       p_j2k            J2K codec.
 * @param       p_tile_no        Tile number
 * @param       p_first_comp_no  The 1st component number to compare.
 * @param       p_second_comp_no The 1st component number to compare.
 *
 * @return OPJ_TRUE if SPCdod are equals.
 */
pub(crate) fn opj_j2k_compare_SPCod_SPCoc(
    mut p_j2k: &mut opj_j2k,
    mut p_tile_no: OPJ_UINT32,
    mut p_first_comp_no: OPJ_UINT32,
    mut p_second_comp_no: OPJ_UINT32,
) -> OPJ_BOOL {
    let l_tcp = &p_j2k.m_cp.tcps[p_tile_no as usize];
    let l_tccp0 = &l_tcp.tccps[p_first_comp_no as usize];
    let l_tccp1 = &l_tcp.tccps[p_second_comp_no as usize];
    if l_tccp0.numresolutions != l_tccp1.numresolutions {
        return 0i32;
    }
    if l_tccp0.cblkw != l_tccp1.cblkw {
        return 0i32;
    }
    if l_tccp0.cblkh != l_tccp1.cblkh {
        return 0i32;
    }
    if l_tccp0.cblksty != l_tccp1.cblksty {
        return 0i32;
    }
    if l_tccp0.qmfbid != l_tccp1.qmfbid {
        return 0i32;
    }
    if l_tccp0.csty & 0x1u32 != l_tccp1.csty & 0x1u32 {
        return 0i32;
    }
    for i in 0..l_tccp0.numresolutions as usize {
        if l_tccp0.prcw[i] != l_tccp1.prcw[i] {
            return 0i32;
        }
        if l_tccp0.prch[i] != l_tccp1.prch[i] {
            return 0i32;
        }
    }
    1i32
}
/* *
 * Writes a SPCod or SPCoc element, i.e. the coding style of a given component of a tile.
 *
 * @param       p_j2k           J2K codec.
 * @param       p_tile_no       FIXME DOC
 * @param       p_comp_no       the component number to output.
 * @param       p_data          FIXME DOC
 * @param       p_header_size   FIXME DOC
 * @param       p_manager       the user event manager.
 *
 * @return FIXME DOC
*/
pub(crate) fn opj_j2k_write_SPCod_SPCoc(
    l_tccp: &opj_tccp_t,
    buf: &mut [u8],
    off: &mut usize,
    p_header_size: &mut OPJ_UINT32,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if *p_header_size < 5u32 {
        event_msg!(p_manager, EVT_ERROR, "Error writing SPCod SPCoc element\n",);
        return 0i32;
    }
    opj_write_bytes_at(buf, off, l_tccp.numresolutions.wrapping_sub(1u32), 1);
    opj_write_bytes_at(buf, off, l_tccp.cblkw.wrapping_sub(2u32), 1);
    opj_write_bytes_at(buf, off, l_tccp.cblkh.wrapping_sub(2u32), 1);
    opj_write_bytes_at(buf, off, l_tccp.cblksty, 1);
    opj_write_bytes_at(buf, off, l_tccp.qmfbid, 1);
    *p_header_size = (*p_header_size).wrapping_sub(5u32);
    if l_tccp.csty & 0x1u32 != 0 {
        if *p_header_size < l_tccp.numresolutions {
            event_msg!(p_manager, EVT_ERROR, "Error writing SPCod SPCoc element\n",);
            return 0i32;
        }
        for i in 0..l_tccp.numresolutions {
            opj_write_bytes_at(
                buf,
                off,
                l_tccp.prcw[i as usize].wrapping_add(l_tccp.prch[i as usize] << 4i32),
                1,
            );
        }
        *p_header_size = (*p_header_size).wrapping_sub(l_tccp.numresolutions);
    }
    1i32
}
/* *
 * Reads a SPCod or SPCoc element, i.e. the coding style of a given component of a tile.
 * @param       p_j2k           the jpeg2000 codec.
 * @param       compno          FIXME DOC
 * @param       p_header_data   the data contained in the COM box.
 * @param       p_header_size   the size of the data contained in the COM marker.
 * @param       p_manager       the user event manager.
*/
/// Reads a SPCod or SPCoc element into the given tccp.
///
/// `l_tccp` — target tile-component coding parameter
/// `buf` — header data slice
/// `off` — read offset (advanced by reads)
/// `p_header_size` — remaining header bytes (decremented)
/// `m_reduce` — decoder reduce parameter (for validation)
/// `p_manager` — event manager
///
/// Returns (OPJ_BOOL, bool) where the bool indicates whether an ERR state
/// should be set on the decoder (only for the m_reduce validation path).
pub(crate) fn opj_j2k_read_SPCod_SPCoc(
    l_tccp: &mut opj_tccp_t,
    buf: &[u8],
    off: &mut usize,
    p_header_size: &mut OPJ_UINT32,
    m_reduce: OPJ_UINT32,
    compno: OPJ_UINT32,
    p_manager: &mut opj_event_mgr,
) -> (OPJ_BOOL, bool) {
    if *p_header_size < 5u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading SPCod SPCoc element\n",);
        return (0i32, false);
    }
    // SPcod (D) / SPcoc (A) — numresolutions
    l_tccp.numresolutions = opj_read_bytes_at(buf, off, 1).wrapping_add(1);
    if l_tccp.numresolutions > 33u32 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Invalid value for numresolutions : %d, max value is set in openjpeg.h at %d\n",
            l_tccp.numresolutions,
            33i32,
        );
        return (0i32, false);
    }
    if m_reduce >= l_tccp.numresolutions {
        event_msg!(p_manager, EVT_ERROR,
                  "Error decoding component %d.\nThe number of resolutions to remove (%d) is greater or equal than the number of resolutions of this component (%d)\nModify the cp_reduce parameter.\n\n", compno,
                  m_reduce,
                  l_tccp.numresolutions);
        return (0i32, true); // caller should set ERR state
    }
    // SPcod (E) / SPcoc (B) — cblkw
    l_tccp.cblkw = opj_read_bytes_at(buf, off, 1).wrapping_add(2u32);
    // SPcod (F) / SPcoc (C) — cblkh
    l_tccp.cblkh = opj_read_bytes_at(buf, off, 1).wrapping_add(2u32);
    if l_tccp.cblkw > 10u32
        || l_tccp.cblkh > 10u32
        || l_tccp.cblkw.wrapping_add(l_tccp.cblkh) > 12u32
    {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Error reading SPCod SPCoc element, Invalid cblkw/cblkh combination\n",
        );
        return (0i32, false);
    }
    // SPcod (G) / SPcoc (D) — cblksty
    l_tccp.cblksty = opj_read_bytes_at(buf, off, 1);
    if l_tccp.cblksty & 0x80u32 != 0u32 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Error reading SPCod SPCoc element. Unsupported Mixed HT code-block style found\n",
        );
        return (0i32, false);
    }
    // SPcod (H) / SPcoc (E) — qmfbid
    l_tccp.qmfbid = opj_read_bytes_at(buf, off, 1);
    if l_tccp.qmfbid > 1u32 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Error reading SPCod SPCoc element, Invalid transformation found\n",
        );
        return (0i32, false);
    }
    *p_header_size = (*p_header_size).wrapping_sub(5u32);
    // Use custom precinct size?
    if l_tccp.csty & 0x1u32 != 0 {
        if *p_header_size < l_tccp.numresolutions {
            event_msg!(p_manager, EVT_ERROR, "Error reading SPCod SPCoc element\n",);
            return (0i32, false);
        }
        for i in 0..l_tccp.numresolutions {
            let l_tmp = opj_read_bytes_at(buf, off, 1);
            // Precinct exponent 0 is only allowed for lowest resolution level (Table A.21)
            if i != 0u32 && (l_tmp & 0xfu32 == 0u32 || l_tmp >> 4i32 == 0u32) {
                event_msg!(p_manager, EVT_ERROR, "Invalid precinct size\n",);
                return (0i32, false);
            }
            l_tccp.prcw[i as usize] = l_tmp & 0xfu32;
            l_tccp.prch[i as usize] = l_tmp >> 4i32;
        }
        *p_header_size = (*p_header_size).wrapping_sub(l_tccp.numresolutions);
    } else {
        // Set default size for the precinct width and height
        for i in 0..l_tccp.numresolutions as usize {
            l_tccp.prcw[i] = 15u32;
            l_tccp.prch[i] = 15u32;
        }
    }
    (1i32, false)
}
/* *
 * Copies the tile component parameters of all the component from the first tile component.
 *
 * @param               p_j2k           the J2k codec.
 */
pub(crate) fn opj_j2k_copy_tile_component_parameters(mut p_j2k: &mut opj_j2k) {
    let l_numcomps = p_j2k.private_image().numcomps;
    let l_tcp: &mut opj_tcp_t = if p_j2k.decoder().m_state == J2KState::TPH {
        &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize]
    } else {
        p_j2k.decoder_default_tcp_mut()
    };
    // Copy from first tccp to all others
    let numres = l_tcp.tccps[0].numresolutions;
    let l_prc_count = numres as usize;
    let tccps = &mut l_tcp.tccps[..l_numcomps as usize];
    let (first, rest) = tccps.split_first_mut().unwrap();
    for tccp in rest {
        tccp.numresolutions = first.numresolutions;
        tccp.cblkw = first.cblkw;
        tccp.cblkh = first.cblkh;
        tccp.cblksty = first.cblksty;
        tccp.qmfbid = first.qmfbid;
        tccp.prcw[..l_prc_count].copy_from_slice(&first.prcw[..l_prc_count]);
        tccp.prch[..l_prc_count].copy_from_slice(&first.prch[..l_prc_count]);
    }
}
/* *
 * Gets the size taken by writing SQcd or SQcc element, i.e. the quantization values of a band in the QCD or QCC.
 *
 * @param       p_tile_no               the tile index.
 * @param       p_comp_no               the component being outputted.
 * @param       p_j2k                   the J2K codec.
 *
 * @return      the number of bytes taken by the SPCod element.
 */
pub(crate) fn opj_j2k_get_SQcd_SQcc_size(
    mut p_j2k: &mut opj_j2k,
    mut p_tile_no: OPJ_UINT32,
    mut p_comp_no: OPJ_UINT32,
) -> OPJ_UINT32 {
    assert!(p_tile_no < p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th));
    assert!(p_comp_no < p_j2k.private_image().numcomps);
    let l_tccp = &p_j2k.m_cp.tcps[p_tile_no as usize].tccps[p_comp_no as usize];
    let l_num_bands = if l_tccp.qntsty == 1u32 {
        1u32
    } else {
        l_tccp.numresolutions.wrapping_mul(3u32).wrapping_sub(2u32)
    };
    if l_tccp.qntsty == 0u32 {
        (1u32).wrapping_add(l_num_bands)
    } else {
        (1u32).wrapping_add((2u32).wrapping_mul(l_num_bands))
    }
}
/* *
 * Compares 2 SQcd or SQcc element, i.e. the quantization values of a band in the QCD or QCC.
 *
 * @param       p_j2k                   J2K codec.
 * @param       p_tile_no               the tile to output.
 * @param       p_first_comp_no         the first component number to compare.
 * @param       p_second_comp_no        the second component number to compare.
 *
 * @return OPJ_TRUE if equals.
 */
pub(crate) fn opj_j2k_compare_SQcd_SQcc(
    mut p_j2k: &mut opj_j2k,
    mut p_tile_no: OPJ_UINT32,
    mut p_first_comp_no: OPJ_UINT32,
    mut p_second_comp_no: OPJ_UINT32,
) -> OPJ_BOOL {
    let l_tcp = &p_j2k.m_cp.tcps[p_tile_no as usize];
    let l_tccp0 = &l_tcp.tccps[p_first_comp_no as usize];
    let l_tccp1 = &l_tcp.tccps[p_second_comp_no as usize];
    if l_tccp0.qntsty != l_tccp1.qntsty {
        return 0i32;
    }
    if l_tccp0.numgbits != l_tccp1.numgbits {
        return 0i32;
    }
    let l_num_bands = if l_tccp0.qntsty == 1u32 {
        1u32
    } else {
        let nb0 = l_tccp0.numresolutions.wrapping_mul(3u32).wrapping_sub(2u32);
        let nb1 = l_tccp1.numresolutions.wrapping_mul(3u32).wrapping_sub(2u32);
        if nb0 != nb1 {
            return 0i32;
        }
        nb0
    };
    for band in 0..l_num_bands as usize {
        if l_tccp0.stepsizes[band].expn != l_tccp1.stepsizes[band].expn {
            return 0i32;
        }
    }
    if l_tccp0.qntsty != 0u32 {
        for band in 0..l_num_bands as usize {
            if l_tccp0.stepsizes[band].mant != l_tccp1.stepsizes[band].mant {
                return 0i32;
            }
        }
    }
    1i32
}
/* *
 * Writes a SQcd or SQcc element, i.e. the quantization values of a band in the QCD or QCC.
 *
 * @param       p_tile_no               the tile to output.
 * @param       p_comp_no               the component number to output.
 * @param       p_data                  the data buffer.
 * @param       p_header_size   pointer to the size of the data buffer, it is changed by the function.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
 *
*/
pub(crate) fn opj_j2k_write_SQcd_SQcc(
    l_tccp: &opj_tccp_t,
    buf: &mut [u8],
    off: &mut usize,
    p_header_size: &mut OPJ_UINT32,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let l_num_bands = if l_tccp.qntsty == 1u32 {
        1u32
    } else {
        l_tccp.numresolutions.wrapping_mul(3u32).wrapping_sub(2u32)
    };
    if l_tccp.qntsty == 0u32 {
        let l_header_size = (1u32).wrapping_add(l_num_bands);
        if *p_header_size < l_header_size {
            event_msg!(p_manager, EVT_ERROR, "Error writing SQcd SQcc element\n",);
            return 0i32;
        }
        opj_write_bytes_at(
            buf,
            off,
            l_tccp.qntsty.wrapping_add(l_tccp.numgbits << 5i32),
            1,
        );
        for band_no in 0..l_num_bands {
            let l_expn = l_tccp.stepsizes[band_no as usize].expn as OPJ_UINT32;
            opj_write_bytes_at(buf, off, l_expn << 3i32, 1);
        }
        *p_header_size = (*p_header_size).wrapping_sub(l_header_size);
    } else {
        let l_header_size = (1u32).wrapping_add((2u32).wrapping_mul(l_num_bands));
        if *p_header_size < l_header_size {
            event_msg!(p_manager, EVT_ERROR, "Error writing SQcd SQcc element\n",);
            return 0i32;
        }
        opj_write_bytes_at(
            buf,
            off,
            l_tccp.qntsty.wrapping_add(l_tccp.numgbits << 5i32),
            1,
        );
        for band_no in 0..l_num_bands {
            let l_expn = l_tccp.stepsizes[band_no as usize].expn as OPJ_UINT32;
            let l_mant = l_tccp.stepsizes[band_no as usize].mant as OPJ_UINT32;
            opj_write_bytes_at(buf, off, (l_expn << 11i32).wrapping_add(l_mant), 2);
        }
        *p_header_size = (*p_header_size).wrapping_sub(l_header_size);
    }
    1i32
}
/* *
 * Reads a SQcd or SQcc element, i.e. the quantization values of a band in the QCD or QCC.
 *
 * @param       p_j2k           J2K codec.
 * @param       compno          the component number to output.
 * @param       p_header_data   the data buffer.
 * @param       p_header_size   pointer to the size of the data buffer, it is changed by the function.
 * @param       p_manager       the user event manager.
 *
*/
pub(crate) fn opj_j2k_read_SQcd_SQcc(
    l_tccp: &mut opj_tccp_t,
    buf: &[u8],
    off: &mut usize,
    p_header_size: &mut OPJ_UINT32,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if *p_header_size < 1u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading SQcd or SQcc element\n",);
        return 0i32;
    }
    *p_header_size = (*p_header_size).wrapping_sub(1u32);
    let l_tmp = opj_read_bytes_at(buf, off, 1);
    l_tccp.qntsty = l_tmp & 0x1fu32;
    l_tccp.numgbits = l_tmp >> 5i32;
    let l_num_band;
    if l_tccp.qntsty == 1u32 {
        l_num_band = 1u32;
    } else {
        l_num_band = if l_tccp.qntsty == 0u32 {
            *p_header_size
        } else {
            (*p_header_size).wrapping_div(2u32)
        };
        if l_num_band > (3i32 * 33i32 - 2i32) as u32 {
            event_msg!(p_manager, EVT_WARNING,
                      "While reading CCP_QNTSTY element inside QCD or QCC marker segment, number of subbands (%d) is greater to OPJ_J2K_MAXBANDS (%d). So we limit the number of elements stored to OPJ_J2K_MAXBANDS (%d) and skip the rest. \n", l_num_band,
                      3i32 * 33i32 - 2i32,
                      3i32 * 33i32 - 2i32);
        }
    }
    if l_tccp.qntsty == 0u32 {
        for band_no in 0..l_num_band {
            let l_tmp = opj_read_bytes_at(buf, off, 1);
            if band_no < (3i32 * 33i32 - 2i32) as u32 {
                l_tccp.stepsizes[band_no as usize].expn = (l_tmp >> 3i32) as OPJ_INT32;
                l_tccp.stepsizes[band_no as usize].mant = 0i32;
            }
        }
        if *p_header_size < l_num_band {
            return 0i32;
        }
        *p_header_size = (*p_header_size).wrapping_sub(l_num_band);
    } else {
        for band_no in 0..l_num_band {
            let l_tmp = opj_read_bytes_at(buf, off, 2);
            if band_no < (3i32 * 33i32 - 2i32) as u32 {
                l_tccp.stepsizes[band_no as usize].expn = (l_tmp >> 11i32) as OPJ_INT32;
                l_tccp.stepsizes[band_no as usize].mant = (l_tmp & 0x7ffu32) as OPJ_INT32;
            }
        }
        if *p_header_size < 2 * l_num_band {
            return 0i32;
        }
        *p_header_size = (*p_header_size).wrapping_sub((2u32).wrapping_mul(l_num_band));
    }
    // If scalar_derived -> compute other stepsizes
    if l_tccp.qntsty == 1u32 {
        for band_no in 1..(3u32 * 33u32 - 2u32) {
            l_tccp.stepsizes[band_no as usize].expn = if l_tccp.stepsizes[0].expn
                - band_no.wrapping_sub(1u32).wrapping_div(3u32) as OPJ_INT32
                > 0i32
            {
                l_tccp.stepsizes[0].expn
                    - band_no.wrapping_sub(1u32).wrapping_div(3u32) as OPJ_INT32
            } else {
                0i32
            };
            l_tccp.stepsizes[band_no as usize].mant = l_tccp.stepsizes[0].mant;
        }
    }
    1i32
}
/* *
 * Copies the tile quantization parameters of all the component from the first tile component.
 *
 * @param               p_j2k           the J2k codec.
 */
pub(crate) fn opj_j2k_copy_tile_quantization_parameters(mut p_j2k: &mut opj_j2k) {
    let l_numcomps = p_j2k.private_image().numcomps;
    let l_tcp: &mut opj_tcp_t = if p_j2k.decoder().m_state == J2KState::TPH {
        &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize]
    } else {
        p_j2k.decoder_default_tcp_mut()
    };
    let l_stepsize_count = (3 * 33 - 2) as usize;
    let tccps = &mut l_tcp.tccps[..l_numcomps as usize];
    let (first, rest) = tccps.split_first_mut().unwrap();
    for tccp in rest {
        tccp.qntsty = first.qntsty;
        tccp.numgbits = first.numgbits;
        tccp.stepsizes[..l_stepsize_count].copy_from_slice(&first.stepsizes[..l_stepsize_count]);
    }
}
