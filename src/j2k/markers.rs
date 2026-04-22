use super::*;

use crate::pi::{opj_get_encoding_packet_count, opj_pi_update_encoding_parameters};

/* *
 * Checks the progression order changes values. Tells of the poc given as input are valid.
 * A nice message is outputted at errors.
 *
 * @param       p_pocs                  the progression order changes.
 * @param       tileno                  the tile number of interest
 * @param       p_nb_pocs               the number of progression order changes.
 * @param       p_nb_resolutions        the number of resolutions.
 * @param       numcomps                the number of components
 * @param       numlayers               the number of layers.
 * @param       p_manager               the user event manager.
 *
 * @return      true if the pocs are valid.
 */
pub(super) fn opj_j2k_check_poc_val(
    p_pocs: &[opj_poc_t],
    tileno: OPJ_UINT32,
    p_nb_pocs: OPJ_UINT32,
    p_nb_resolutions: OPJ_UINT32,
    p_num_comps: OPJ_UINT32,
    p_num_layers: OPJ_UINT32,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let step_c = 1u32;
    let step_r = p_num_comps.wrapping_mul(step_c);
    let step_l = p_nb_resolutions.wrapping_mul(step_r);
    assert!(p_nb_pocs > 0u32);
    let len = match (step_l as usize).checked_mul(p_num_layers as usize) {
        Some(v) => v,
        None => {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough memory for checking the poc values.\n",
            );
            return 0i32;
        }
    };
    let mut packet_array = vec![0u32; len];
    // Iterate through all the pocs that match our tile of interest.
    for i in 0..p_nb_pocs as usize {
        let poc = &p_pocs[i];
        if tileno.wrapping_add(1u32) == poc.tile {
            let mut index = step_r.wrapping_mul(poc.resno0);
            for _resno in poc.resno0..opj_uint_min(poc.resno1, p_nb_resolutions) {
                let mut res_index = index.wrapping_add(poc.compno0.wrapping_mul(step_c));
                for _compno in poc.compno0..opj_uint_min(poc.compno1, p_num_comps) {
                    // The layer index always starts at zero for every progression.
                    let mut comp_index = res_index;
                    for _layno in 0..opj_uint_min(poc.layno1, p_num_layers) {
                        packet_array[comp_index as usize] = 1u32;
                        comp_index = comp_index.wrapping_add(step_l);
                    }
                    res_index = res_index.wrapping_add(step_c);
                }
                index = index.wrapping_add(step_r);
            }
        }
    }
    // Check that every packet slot was covered.
    let loss = packet_array.iter().any(|&v| v != 1u32);
    if loss {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Missing packets possible loss of data\n",
        );
    }
    (!loss) as core::ffi::c_int
}

/* *
 * Gets the number of tile parts used for the given change of progression (if any) and the given tile.
 *
 * @param               cp                      the coding parameters.
 * @param               pino            the offset of the given poc (i.e. its position in the coding parameter).
 * @param               tileno          the given tile.
 *
 * @return              the number of tile parts.
 */
/* ----------------------------------------------------------------------- */
pub(super) fn opj_j2k_get_num_tp(
    mut cp: *mut opj_cp_t,
    mut pino: OPJ_UINT32,
    mut tileno: OPJ_UINT32,
) -> OPJ_UINT32 {
    unsafe {
        let mut i: OPJ_INT32 = 0;
        let mut tpnum = 1 as OPJ_UINT32;
        let mut tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_current_poc = std::ptr::null_mut::<opj_poc_t>();
        /*  preconditions */

        assert!(tileno < (*cp).tw.wrapping_mul((*cp).th));
        assert!(pino < (&(*cp).tcps)[tileno as usize].numpocs.wrapping_add(1u32));
        /* get the given tile coding parameter */
        tcp = &mut (&mut (*cp).tcps)[tileno as usize] as *mut opj_tcp_t;
        assert!(!tcp.is_null());
        l_current_poc = &mut *(*tcp).pocs.as_mut_ptr().offset(pino as isize) as *mut opj_poc_t;
        assert!(!l_current_poc.is_null());
        /* get the progression order as a character string */
        let prog = opj_j2k_convert_progression_order((*tcp).prg);
        assert!(prog != ProgressionOrder::Unknown);
        if (*cp).m_specific_param.enc().m_tp_on {
            for step in prog.get_order() {
                match step {
                    ProgressionStep::Component => {
                        /* component wise */
                        tpnum = (tpnum as core::ffi::c_uint).wrapping_mul((*l_current_poc).compE)
                            as OPJ_UINT32
                    }
                    ProgressionStep::Resolution => {
                        /* resolution wise */
                        tpnum = (tpnum as core::ffi::c_uint).wrapping_mul((*l_current_poc).resE)
                            as OPJ_UINT32
                    }
                    ProgressionStep::Precinct => {
                        /* precinct wise */
                        tpnum = (tpnum as core::ffi::c_uint).wrapping_mul((*l_current_poc).prcE)
                            as OPJ_UINT32
                    }
                    ProgressionStep::Layer => {
                        /* layer wise */
                        tpnum = (tpnum as core::ffi::c_uint).wrapping_mul((*l_current_poc).layE)
                            as OPJ_UINT32
                    }
                    ProgressionStep::Unknown => {}
                }
                /* would we split here ? */
                if (*cp).m_specific_param.enc().m_tp_flag == *step as u8 {
                    (*cp).m_specific_param.enc_mut().m_tp_pos = i;
                    break;
                }
            }
        } else {
            tpnum = 1 as OPJ_UINT32
        }
        tpnum
    }
}

/* *
 * Calculates the total number of tile parts needed by the encoder to
 * encode such an image. If not enough memory is available, then the function return false.
 *
 * @param       p_nb_tiles      pointer that will hold the number of tile parts.
 * @param       cp                      the coding parameters for the image.
 * @param       image           the image to encode.
 * @param       p_j2k                   the p_j2k encoder.
 * @param       p_manager       the user event manager.
 *
 * @return true if the function was successful, false else.
 */
pub(super) fn opj_j2k_calculate_tp(
    mut cp: *mut opj_cp_t,
    mut p_nb_tiles: *mut OPJ_UINT32,
    mut image: &mut opj_image,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut pino: OPJ_UINT32 = 0;
        let mut tileno: OPJ_UINT32 = 0;
        let mut l_nb_tiles: OPJ_UINT32 = 0;
        let mut tcp = std::ptr::null_mut::<opj_tcp_t>();
        /* preconditions */

        assert!(!p_nb_tiles.is_null());
        assert!(!cp.is_null());
        l_nb_tiles = (*cp).tw.wrapping_mul((*cp).th);
        *p_nb_tiles = 0 as OPJ_UINT32;
        tcp = (*cp).tcps.as_mut_ptr();
        /* TODO mergeV2: check this part which use cstr_info */
        tileno = 0 as OPJ_UINT32;
        while tileno < l_nb_tiles {
            let mut cur_totnum_tp = 0 as OPJ_UINT32;
            opj_pi_update_encoding_parameters(image, cp, tileno);
            pino = 0 as OPJ_UINT32;
            while pino <= (*tcp).numpocs {
                let mut tp_num = opj_j2k_get_num_tp(cp, pino, tileno);
                *p_nb_tiles = (*p_nb_tiles).wrapping_add(tp_num);
                cur_totnum_tp =
                    (cur_totnum_tp as core::ffi::c_uint).wrapping_add(tp_num) as OPJ_UINT32;
                pino += 1;
            }
            (*tcp).m_nb_tile_parts = cur_totnum_tp;
            tcp = tcp.offset(1);
            tileno += 1;
        }
        1i32
    }
}

/*
 * -----------------------------------------------------------------------
 * -----------------------------------------------------------------------
 * -----------------------------------------------------------------------
 */
/* *
 * Writes the SOC marker (Start Of Codestream)
 *
 * @param       p_stream                        the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager       the user event manager.
*/
pub(super) fn opj_j2k_write_soc(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* 2 bytes will be written */
    let mut l_start_stream = std::ptr::null_mut::<OPJ_BYTE>();
    /* preconditions */

    l_start_stream = p_j2k.encoder().m_header_tile_data.as_mut_ptr();
    /* write SOC identifier */
    opj_write_bytes(l_start_stream, J2KMarker::SOC.as_u32(), 2 as OPJ_UINT32);
    if opj_stream_write_data(p_stream, l_start_stream, 2 as OPJ_SIZE_T, p_manager) != 2 {
        return 0i32;
    }
    /* UniPG>> */
    /* USE_JPWL */
    /* <<UniPG */
    1i32
}

/* *
 * Reads a SOC marker (Start of Codestream)
 * @param       p_j2k           the jpeg2000 file codec.
 * @param       p_stream        XXX needs data
 * @param       p_manager       the user event manager.
*/
/* *
 * Reads a SOC marker (Start of Codestream)
 * @param       p_j2k           the jpeg2000 file codec.
 * @param       p_stream        FIXME DOC
 * @param       p_manager       the user event manager.
*/
pub(super) fn opj_j2k_read_soc(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_data: [OPJ_BYTE; 2] = [0; 2];
    // opj_stream_read_data still takes raw pointer (Stream API)
    if opj_stream_read_data(p_stream, l_data.as_mut_ptr(), 2, p_manager) != 2 {
        return 0i32;
    }
    let l_marker = J2KMarker::from_buffer(l_data.as_mut_ptr());
    if l_marker != J2KMarker::SOC {
        return 0i32;
    }
    p_j2k.decoder().m_state = J2KState::MHSIZ;
    let cstr_index = p_j2k
        .cstr_index_owned_mut()
        .expect("cstr_index must be initialized");
    cstr_index.raw.main_head_start = opj_stream_tell(p_stream) - 2i64;
    event_msg!(
        p_manager,
        EVT_INFO,
        "Start to read j2k main header (%ld).\n",
        cstr_index.raw.main_head_start,
    );
    let main_head_start = cstr_index.raw.main_head_start;
    if 0i32 == opj_j2k_add_mhmarker(p_j2k, J2KMarker::SOC, main_head_start, 2u32) {
        event_msg!(p_manager, EVT_ERROR, "Not enough memory to add mh marker\n",);
        return 0i32;
    }
    1i32
}

/* *
 * Writes the SIZ marker (image and tile size)
 *
 * @param       p_j2k           J2K codec.
 * @param       p_stream        the stream to write data to.
 * @param       p_manager       the user event manager.
*/
pub(super) fn opj_j2k_write_siz(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    // Read image fields before borrowing encoder
    let (numcomps, x0, y0, x1, y1) = {
        let img = p_j2k.private_image();
        (img.numcomps, img.x0, img.y0, img.x1, img.y1)
    };
    let (rsiz, tdx, tdy, tx0, ty0) = {
        let cp = &p_j2k.m_cp;
        (cp.rsiz, cp.tdx, cp.tdy, cp.tx0, cp.ty0)
    };
    // Collect per-component data from image.comps (still a raw pointer)
    let comp_data: Vec<(OPJ_UINT32, OPJ_UINT32, OPJ_UINT32, OPJ_UINT32)> = unsafe {
        let img = p_j2k.private_image();
        (0..numcomps)
            .map(|i| {
                let comp = &*img.comps.offset(i as isize);
                (comp.prec, comp.sgnd, comp.dx, comp.dy)
            })
            .collect()
    };
    let l_size_len = (40u32).wrapping_add((3u32).wrapping_mul(numcomps));
    let enc = p_j2k.encoder();
    if l_size_len > enc.m_header_tile_data_size {
        enc.m_header_tile_data.resize(l_size_len as usize, 0);
        enc.m_header_tile_data_size = l_size_len;
    }
    {
        let buf = &mut enc.m_header_tile_data;
        let mut off = 0usize;
        opj_write_bytes_at(buf, &mut off, J2KMarker::SIZ.as_u32(), 2);
        opj_write_bytes_at(buf, &mut off, l_size_len.wrapping_sub(2u32), 2);
        opj_write_bytes_at(buf, &mut off, rsiz as OPJ_UINT32, 2);
        opj_write_bytes_at(buf, &mut off, x1, 4);
        opj_write_bytes_at(buf, &mut off, y1, 4);
        opj_write_bytes_at(buf, &mut off, x0, 4);
        opj_write_bytes_at(buf, &mut off, y0, 4);
        opj_write_bytes_at(buf, &mut off, tdx, 4);
        opj_write_bytes_at(buf, &mut off, tdy, 4);
        opj_write_bytes_at(buf, &mut off, tx0, 4);
        opj_write_bytes_at(buf, &mut off, ty0, 4);
        opj_write_bytes_at(buf, &mut off, numcomps, 2);
        for &(prec, sgnd, dx, dy) in &comp_data {
            opj_write_bytes_at(
                buf,
                &mut off,
                prec.wrapping_sub(1u32).wrapping_add(sgnd << 7i32),
                1,
            );
            opj_write_bytes_at(buf, &mut off, dx, 1);
            opj_write_bytes_at(buf, &mut off, dy, 1);
        }
    }
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_header_tile_data.as_mut_ptr(),
        l_size_len as OPJ_SIZE_T,
        p_manager,
    ) != l_size_len as usize
    {
        return 0i32;
    }
    1i32
}
// ── SIZ marker: typed payload and decomposed phases ──────────────────────

/// Parsed per-component data from the SIZ marker.
#[derive(Debug, Clone)]
struct SizComponent {
    prec: u32,
    sgnd: u32,
    dx: u32,
    dy: u32,
}

/// Typed representation of a fully parsed SIZ marker payload.
#[derive(Debug, Clone)]
struct SizMarker {
    rsiz: u16,
    x1: u32,
    y1: u32,
    x0: u32,
    y0: u32,
    tdx: u32,
    tdy: u32,
    tx0: u32,
    ty0: u32,
    components: Vec<SizComponent>,
}

/// Phase 1: Pure parsing – extracts a `SizMarker` from raw bytes.
/// No codec/image mutation happens here.
fn parse_siz_payload(buf: &[u8]) -> Result<SizMarker, &'static str> {
    if buf.len() < 36 {
        return Err("Error with SIZ marker size\n");
    }
    let remaining = buf.len() - 36;
    if remaining % 3 != 0 {
        return Err("Error with SIZ marker size\n");
    }
    let expected_comps = remaining / 3;

    let mut off = 0usize;
    let rsiz = opj_read_bytes_at(buf, &mut off, 2) as u16;
    let x1 = opj_read_bytes_at(buf, &mut off, 4);
    let y1 = opj_read_bytes_at(buf, &mut off, 4);
    let x0 = opj_read_bytes_at(buf, &mut off, 4);
    let y0 = opj_read_bytes_at(buf, &mut off, 4);
    let tdx = opj_read_bytes_at(buf, &mut off, 4);
    let tdy = opj_read_bytes_at(buf, &mut off, 4);
    let tx0 = opj_read_bytes_at(buf, &mut off, 4);
    let ty0 = opj_read_bytes_at(buf, &mut off, 4);
    let numcomps_raw = opj_read_bytes_at(buf, &mut off, 2);

    if numcomps_raw >= 16385 {
        return Err("Error with SIZ marker: number of component is illegal\n");
    }
    if numcomps_raw as usize != expected_comps {
        return Err("Error with SIZ marker: number of component is not compatible with the remaining number of parameters\n");
    }

    let mut components = Vec::with_capacity(numcomps_raw as usize);
    for _ in 0..numcomps_raw {
        let ssiz = opj_read_bytes_at(buf, &mut off, 1);
        let dx = opj_read_bytes_at(buf, &mut off, 1);
        let dy = opj_read_bytes_at(buf, &mut off, 1);
        components.push(SizComponent {
            prec: (ssiz & 0x7f) + 1,
            sgnd: ssiz >> 7,
            dx,
            dy,
        });
    }

    Ok(SizMarker {
        rsiz,
        x1,
        y1,
        x0,
        y0,
        tdx,
        tdy,
        tx0,
        ty0,
        components,
    })
}

/// Phase 2: Semantic validation on the parsed SIZ marker.
/// Checks against codec state (IHDR consistency, etc.) but does not mutate anything.
fn validate_siz_marker(
    siz: &SizMarker,
    j2k: &opj_j2k,
    p_manager: &mut opj_event_mgr,
) -> Result<(), ()> {
    if siz.x0 >= siz.x1 || siz.y0 >= siz.y1 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Error with SIZ marker: negative or zero image size (%ld x %ld)\n",
            siz.x1 as OPJ_INT64 - siz.x0 as i64,
            siz.y1 as OPJ_INT64 - siz.y0 as i64,
        );
        return Err(());
    }
    if siz.tdx == 0 || siz.tdy == 0 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Error with SIZ marker: invalid tile size (tdx: %d, tdy: %d)\n",
            siz.tdx,
            siz.tdy,
        );
        return Err(());
    }
    let l_tx1 = opj_uint_adds(siz.tx0, siz.tdx);
    let l_ty1 = opj_uint_adds(siz.ty0, siz.tdy);
    if siz.tx0 > siz.x0 || siz.ty0 > siz.y0 || l_tx1 <= siz.x0 || l_ty1 <= siz.y0 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Error with SIZ marker: illegal tile offset\n",
        );
        return Err(());
    }
    if j2k.dump_state == 0 {
        let siz_w = siz.x1.wrapping_sub(siz.x0);
        let siz_h = siz.y1.wrapping_sub(siz.y0);
        if j2k.ihdr_w > 0 && j2k.ihdr_h > 0 && (j2k.ihdr_w != siz_w || j2k.ihdr_h != siz_h) {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Error with SIZ marker: IHDR w(%u) h(%u) vs. SIZ w(%u) h(%u)\n",
                j2k.ihdr_w,
                j2k.ihdr_h,
                siz_w,
                siz_h,
            );
            return Err(());
        }
    }
    // Per-component validation
    for (i, c) in siz.components.iter().enumerate() {
        if c.dx < 1 || c.dx > 255 || c.dy < 1 || c.dy > 255 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Invalid values for comp = %d : dx=%u dy=%u (should be between 1 and 255 according to the JPEG2000 norm)\n",
                i,
                c.dx,
                c.dy,
            );
            return Err(());
        }
        if c.prec > 31 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Invalid values for comp = %d : prec=%u (should be between 1 and 38 according to the JPEG2000 norm. OpenJpeg only supports up to 31)\n",
                i,
                c.prec,
            );
            return Err(());
        }
    }
    // Tile count overflow check
    let tw = opj_uint_ceildiv(siz.x1 - siz.tx0, siz.tdx);
    let th = opj_uint_ceildiv(siz.y1 - siz.ty0, siz.tdy);
    if tw == 0 || th == 0 || tw > 65535u32 / th {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Invalid number of tiles : %u x %u (maximum fixed by jpeg2000 norm is 65535 tiles)\n",
            tw,
            th,
        );
        return Err(());
    }
    Ok(())
}

/// Phase 2b: Emit warnings for per-component BPC consistency (non-fatal).
fn warn_siz_bpc_consistency(
    siz: &SizMarker,
    allow_different_bit_depth_sign: bool,
    dump_state: u32,
    p_manager: &mut opj_event_mgr,
) {
    if dump_state != 0 || siz.components.is_empty() {
        return;
    }
    let prec0 = siz.components[0].prec;
    let sgnd0 = siz.components[0].sgnd;
    if allow_different_bit_depth_sign {
        return;
    }
    for (i, c) in siz.components.iter().enumerate().skip(1) {
        if c.prec != prec0 || c.sgnd != sgnd0 {
            event_msg!(
                p_manager,
                EVT_WARNING,
                "Despite JP2 BPC!=255, precision and/or sgnd values for comp[%d] is different than comp[0]:\n        [0] prec(%d) sgnd(%d) [%d] prec(%d) sgnd(%d)\n",
                i,
                prec0,
                sgnd0,
                i,
                c.prec,
                c.sgnd,
            );
        }
    }
}

/// Phase 3: Apply SIZ header fields to codec/image top-level state.
fn apply_siz_image_header(j2k: &mut opj_j2k, siz: &SizMarker) {
    j2k.m_cp.rsiz = siz.rsiz as OPJ_UINT16;
    j2k.m_cp.tdx = siz.tdx;
    j2k.m_cp.tdy = siz.tdy;
    j2k.m_cp.tx0 = siz.tx0;
    j2k.m_cp.ty0 = siz.ty0;

    let img = j2k.private_image_mut();
    img.x0 = siz.x0;
    img.y0 = siz.y0;
    img.x1 = siz.x1;
    img.y1 = siz.y1;
    img.numcomps = siz.components.len() as OPJ_UINT32;
}

/// Phase 4: Allocate image components.
fn alloc_siz_components(
    j2k: &mut opj_j2k,
    numcomps: u32,
    p_manager: &mut opj_event_mgr,
) -> Result<(), ()> {
    let img = j2k.private_image_mut();
    if !img.alloc_comps(numcomps) {
        img.comps = std::ptr::null_mut::<opj_image_comp_t>();
        img.numcomps = 0;
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Not enough memory to take in charge SIZ marker\n",
        );
        return Err(());
    }
    Ok(())
}

/// Phase 5: Write per-component headers from parsed SIZ into allocated image comps.
/// Uses the safe `comps_mut()` API — no direct pointer arithmetic.
fn apply_siz_component_headers(
    j2k: &mut opj_j2k,
    siz: &SizMarker,
    p_manager: &mut opj_event_mgr,
) -> Result<(), ()> {
    let m_reduce = j2k.m_cp.m_specific_param.dec().m_reduce;
    let comps = match j2k.private_image_mut().comps_mut() {
        Some(c) => c,
        None => {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "SIZ: image components not allocated\n",
            );
            return Err(());
        }
    };
    if comps.len() != siz.components.len() {
        event_msg!(p_manager, EVT_ERROR, "SIZ: component count mismatch\n",);
        return Err(());
    }
    for (dst, src) in comps.iter_mut().zip(&siz.components) {
        dst.prec = src.prec;
        dst.sgnd = src.sgnd;
        dst.dx = src.dx;
        dst.dy = src.dy;
        dst.resno_decoded = 0;
        dst.factor = m_reduce;
    }
    Ok(())
}

/// Phase 6: Initialize decoder runtime state from SIZ (tiles, tcps, tccps, mct/mcc records).
fn init_decoder_from_siz(j2k: &mut opj_j2k, siz: &SizMarker) {
    let numcomps = siz.components.len() as u32;

    // Compute tile grid
    j2k.m_cp.tw = opj_uint_ceildiv(siz.x1 - siz.tx0, siz.tdx);
    j2k.m_cp.th = opj_uint_ceildiv(siz.y1 - siz.ty0, siz.tdy);
    let tw = j2k.m_cp.tw;
    let th = j2k.m_cp.th;
    let l_nb_tiles = tw * th;

    // Define which tiles will be decoded
    let dec = j2k.decoder();
    if dec.m_discard_tiles {
        dec.m_start_tile_x = dec
            .m_start_tile_x
            .wrapping_sub(siz.tx0)
            .wrapping_div(siz.tdx);
        dec.m_start_tile_y = dec
            .m_start_tile_y
            .wrapping_sub(siz.ty0)
            .wrapping_div(siz.tdy);
        dec.m_end_tile_x = opj_uint_ceildiv(dec.m_end_tile_x - siz.tx0, siz.tdx);
        dec.m_end_tile_y = opj_uint_ceildiv(dec.m_end_tile_y - siz.ty0, siz.tdy);
    } else {
        dec.m_start_tile_x = 0;
        dec.m_start_tile_y = 0;
        dec.m_end_tile_x = tw;
        dec.m_end_tile_y = th;
    }

    // Allocate per-tile tcp structures
    j2k.m_cp.tcps = (0..l_nb_tiles as usize)
        .map(|_| opj_tcp::default())
        .collect();

    // Default tcp setup
    let default_tcp = j2k
        .decoder()
        .m_default_tcp
        .as_mut()
        .expect("decoder default_tcp");
    default_tcp.tccps = (0..numcomps as usize)
        .map(|_| opj_tccp::default())
        .collect();
    default_tcp.m_mct_records = alloc::vec![opj_mct_data_t::default(); 10];
    default_tcp.m_nb_max_mct_records = 10;
    default_tcp.m_mcc_records = alloc::vec![opj_simple_mcc_decorrelation_data_t::default(); 10];
    default_tcp.m_nb_max_mcc_records = 10;

    // Initialize per-tile tccps
    for i in 0..l_nb_tiles as usize {
        j2k.m_cp.tcps[i].tccps = (0..numcomps as usize)
            .map(|_| opj_tccp::default())
            .collect();
    }
}

/// Phase 7: Compute default DC level shifts from image component precision.
/// Uses the safe `comps()` API — no direct pointer arithmetic.
fn init_default_dc_shifts(j2k: &mut opj_j2k) {
    let numcomps = j2k.private_image().numcomps as usize;
    // Collect component info first to avoid overlapping borrows
    let comp_info: Vec<(u32, u32)> = match j2k.private_image().comps() {
        Some(comps) => comps.iter().map(|c| (c.sgnd, c.prec)).collect(),
        None => return,
    };
    let tccps = &mut j2k.decoder_default_tcp_mut().tccps;
    for (i, &(sgnd, prec)) in comp_info.iter().enumerate().take(numcomps) {
        if sgnd == 0 {
            tccps[i].m_dc_level_shift = 1i32 << prec.wrapping_sub(1);
        }
    }
}

/// Phase 8: State transition and final header update.
fn finalize_siz(j2k: &mut opj_j2k) {
    j2k.decoder().m_state = J2KState::MH;
    let l_cp = &j2k.m_cp as *const opj_cp;
    // SAFETY: l_cp borrows j2k.m_cp immutably while private_image_mut borrows
    // the image mutably — they don't alias since m_cp and m_private_image are
    // distinct fields. We use a raw pointer to satisfy the borrow checker.
    let l_cp = unsafe { &*l_cp };
    opj_image_comp_header_update(j2k.private_image_mut(), l_cp);
}

// ── SIZ marker entry point (thin coordinator) ────────────────────────────

/* *
 * Reads a SIZ marker (image and tile size)
 * @param       p_j2k           the jpeg2000 file codec.
 * @param       p_header_data   the data contained in the SIZ box.
 * @param       p_header_size   the size of the data contained in the SIZ marker.
 * @param       p_manager       the user event manager.
*/
pub(super) fn opj_j2k_read_siz(
    p_j2k: &mut opj_j2k,
    p_header_data: *mut OPJ_BYTE,
    p_header_size: OPJ_UINT32,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());

    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };

    // Phase 1: Parse
    let siz = match parse_siz_payload(buf) {
        Ok(s) => s,
        Err(msg) => {
            event_msg!(p_manager, EVT_ERROR, "{}", msg);
            return 0i32;
        }
    };

    // Phase 2: Validate (needs read-only codec state for IHDR check)
    if validate_siz_marker(&siz, p_j2k, p_manager).is_err() {
        return 0i32;
    }

    // Phase 2b: BPC consistency warnings
    warn_siz_bpc_consistency(
        &siz,
        p_j2k.m_cp.allow_different_bit_depth_sign,
        p_j2k.dump_state,
        p_manager,
    );

    // Phase 3: Apply top-level header
    apply_siz_image_header(p_j2k, &siz);

    // Phase 4: Allocate components
    let numcomps = siz.components.len() as u32;
    if alloc_siz_components(p_j2k, numcomps, p_manager).is_err() {
        return 0i32;
    }

    // Phase 5: Fill per-component headers (safe — uses comps_mut())
    if apply_siz_component_headers(p_j2k, &siz, p_manager).is_err() {
        return 0i32;
    }

    // Phase 6: Decoder/tile/tcp initialization
    init_decoder_from_siz(p_j2k, &siz);

    // Phase 7: Default DC level shifts (safe — uses comps())
    init_default_dc_shifts(p_j2k);

    // Phase 8: State transition + header update
    finalize_siz(p_j2k);

    1i32
}

/* *
 * Writes the COM marker (comment)
 *
 * @param       p_stream                        the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager       the user event manager.
*/
pub(super) fn opj_j2k_write_com(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let comment_bytes: Vec<u8> = match p_j2k.m_cp.comment {
        Some(ref c) => c.as_bytes().to_vec(),
        None => {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Missing codestream comment for COM marker\n",
            );
            return 0i32;
        }
    };
    let l_comment_size = comment_bytes.len() as OPJ_UINT32;
    let l_total_com_size = l_comment_size.wrapping_add(6u32);
    if l_total_com_size > p_j2k.encoder().m_header_tile_data_size {
        let enc = p_j2k.encoder();
        enc.m_header_tile_data.resize(l_total_com_size as usize, 0);
        enc.m_header_tile_data_size = l_total_com_size;
        if enc.m_header_tile_data.is_empty() && l_total_com_size != 0 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough memory to write the COM marker\n",
            );
            return 0i32;
        }
    }
    {
        let buf = &mut p_j2k.encoder().m_header_tile_data;
        let mut off = 0usize;
        opj_write_bytes_at(buf, &mut off, J2KMarker::COM.as_u32(), 2);
        opj_write_bytes_at(buf, &mut off, l_total_com_size.wrapping_sub(2u32), 2);
        opj_write_bytes_at(buf, &mut off, 1u32, 2);
        buf[off..off + comment_bytes.len()].copy_from_slice(&comment_bytes);
    }
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_header_tile_data.as_ptr(),
        l_total_com_size as OPJ_SIZE_T,
        p_manager,
    ) != l_total_com_size as usize
    {
        return 0i32;
    }
    1i32
}

/* *
 * Reads a COM marker (comments)
 * @param       p_j2k           the jpeg2000 file codec.
 * @param       p_header_data   the data contained in the COM box.
 * @param       p_header_size   the size of the data contained in the COM marker.
 * @param       p_manager       the user event manager.
*/
/* *
 * Reads a COM marker (comments)
 * @param       p_j2k           the jpeg2000 file codec.
 * @param       p_header_data   the data contained in the COM box.
 * @param       p_header_size   the size of the data contained in the COM marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_com(
    mut _p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut _p_header_size: OPJ_UINT32,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* preconditions */

    assert!(!p_header_data.is_null());
    1i32
}

/* *
 * Writes the COD marker (Coding style default)
 *
 * @param       p_stream                        the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager       the user event manager.
*/
pub(super) fn opj_j2k_write_cod(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let tile_no = p_j2k.m_current_tile_number;
    let l_code_size = (9u32).wrapping_add(opj_j2k_get_SPCod_SPCoc_size(p_j2k, tile_no, 0u32));
    let mut l_remaining_size = l_code_size;
    if l_code_size > p_j2k.encoder().m_header_tile_data_size {
        let enc = p_j2k.encoder();
        enc.m_header_tile_data.resize(l_code_size as usize, 0);
        enc.m_header_tile_data_size = l_code_size;
        if enc.m_header_tile_data.is_empty() && l_code_size != 0 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough memory to write COD marker\n",
            );
            return 0i32;
        }
    }
    {
        // Read tcp fields before borrowing encoder
        let tcp = &p_j2k.m_cp.tcps[tile_no as usize];
        let csty = tcp.csty;
        let prg = tcp.prg as OPJ_UINT32;
        let numlayers = tcp.numlayers;
        let mct = tcp.mct;
        let l_tccp = &tcp.tccps[0];
        let buf = match &mut p_j2k.m_specific_param {
            J2kSpecificParam::Encoder(e) => &mut e.m_header_tile_data,
            _ => panic!("expected encoder"),
        };
        let mut off = 0usize;
        opj_write_bytes_at(buf, &mut off, J2KMarker::COD.as_u32(), 2);
        opj_write_bytes_at(buf, &mut off, l_code_size.wrapping_sub(2u32), 2);
        opj_write_bytes_at(buf, &mut off, csty, 1);
        opj_write_bytes_at(buf, &mut off, prg, 1);
        opj_write_bytes_at(buf, &mut off, numlayers, 2);
        opj_write_bytes_at(buf, &mut off, mct, 1);
        l_remaining_size = l_remaining_size.wrapping_sub(9u32);
        if opj_j2k_write_SPCod_SPCoc(l_tccp, buf, &mut off, &mut l_remaining_size, p_manager) == 0 {
            event_msg!(p_manager, EVT_ERROR, "Error writing COD marker\n",);
            return 0i32;
        }
    }
    if l_remaining_size != 0u32 {
        event_msg!(p_manager, EVT_ERROR, "Error writing COD marker\n",);
        return 0i32;
    }
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_header_tile_data.as_ptr(),
        l_code_size as OPJ_SIZE_T,
        p_manager,
    ) != l_code_size as usize
    {
        return 0i32;
    }
    1i32
}

/* *
 * Reads a COD marker (Coding style defaults)
 * @param       p_header_data   the data contained in the COD box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the COD marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_cod(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    let numcomps = p_j2k.private_image().numcomps;
    let m_reduce = p_j2k.m_cp.m_specific_param.dec().m_reduce;
    let m_layer = p_j2k.m_cp.m_specific_param.dec().m_layer;

    // Create a safe slice from the header data
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;

    let l_tcp = p_j2k.decoder_default_tcp_mut();
    l_tcp.cod = true;

    if p_header_size < 5u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading COD marker\n",);
        return 0i32;
    }
    // Scod
    l_tcp.csty = opj_read_bytes_at(buf, &mut off, 1);
    if l_tcp.csty & !((0x1i32 | 0x2i32 | 0x4i32) as OPJ_UINT32) != 0u32 {
        event_msg!(p_manager, EVT_ERROR, "Unknown Scod value in COD marker\n",);
        return 0i32;
    }
    // SGcod (A) — progression order
    let l_tmp = opj_read_bytes_at(buf, &mut off, 1);
    l_tcp.prg = l_tmp as OPJ_PROG_ORDER;
    if l_tcp.prg as core::ffi::c_int > OPJ_CPRL as core::ffi::c_int {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Unknown progression order in COD marker\n",
        );
        l_tcp.prg = OPJ_PROG_UNKNOWN;
    }
    // SGcod (B) — numlayers
    l_tcp.numlayers = opj_read_bytes_at(buf, &mut off, 2);
    if l_tcp.numlayers < 1u32 || l_tcp.numlayers > 65535u32 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Invalid number of layers in COD marker : %d not in range [1-65535]\n",
            l_tcp.numlayers,
        );
        return 0i32;
    }
    if m_layer != 0 {
        l_tcp.num_layers_to_decode = m_layer;
    } else {
        l_tcp.num_layers_to_decode = l_tcp.numlayers;
    }
    // SGcod (C) — mct
    l_tcp.mct = opj_read_bytes_at(buf, &mut off, 1);
    if l_tcp.mct > 1u32 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Invalid multiple component transformation\n",
        );
        return 0i32;
    }
    p_header_size = p_header_size.wrapping_sub(5u32);

    // Set csty on all tccps
    let csty_val = l_tcp.csty & 0x1u32;
    for i in 0..numcomps as usize {
        l_tcp.tccps[i].csty = csty_val;
    }

    // Now call read_SPCod_SPCoc with the first tccp
    let l_tccp = &mut l_tcp.tccps[0];
    let (result, set_err) = opj_j2k_read_SPCod_SPCoc(
        l_tccp,
        buf,
        &mut off,
        &mut p_header_size,
        m_reduce,
        0,
        p_manager,
    );
    if set_err {
        p_j2k.decoder().m_state |= J2KState::ERR;
    }
    if result == 0 {
        event_msg!(p_manager, EVT_ERROR, "Error reading COD marker\n",);
        return 0i32;
    }
    if p_header_size != 0u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading COD marker\n",);
        return 0i32;
    }
    opj_j2k_copy_tile_component_parameters(p_j2k);
    1i32
}

/* *
 * Writes the COC marker (Coding style component)
 *
 * @param       p_j2k       J2K codec.
 * @param       p_comp_no   the index of the component to output.
 * @param       p_stream    the stream to write data to.
 * @param       p_manager   the user event manager.
*/
pub(super) fn opj_j2k_write_coc(
    mut p_j2k: &mut opj_j2k,
    mut p_comp_no: OPJ_UINT32,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_coc_size: OPJ_UINT32 = 0;
    let mut l_remaining_size: OPJ_UINT32 = 0;
    let mut l_comp_room: OPJ_UINT32 = 0;
    /* preconditions */

    l_comp_room = if p_j2k.private_image().numcomps <= 256u32 {
        1i32
    } else {
        2i32
    } as OPJ_UINT32;
    l_coc_size = (5u32)
        .wrapping_add(l_comp_room)
        .wrapping_add(opj_j2k_get_SPCod_SPCoc_size(
            p_j2k,
            p_j2k.m_current_tile_number,
            p_comp_no,
        ));
    if l_coc_size > p_j2k.encoder().m_header_tile_data_size {
        let enc = p_j2k.encoder();
        enc.m_header_tile_data.resize(l_coc_size as usize, 0);
        enc.m_header_tile_data_size = l_coc_size;
        if enc.m_header_tile_data.is_empty() && l_coc_size != 0 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough memory to write COC marker\n",
            );
            return 0i32;
        }
    }
    let header_tile_ptr = {
        let enc = p_j2k.encoder();
        enc.m_header_tile_data.as_mut_ptr()
    };
    opj_j2k_write_coc_in_memory(
        p_j2k,
        p_comp_no,
        header_tile_ptr,
        &mut l_remaining_size,
        p_manager,
    );
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_header_tile_data.as_ptr(),
        l_coc_size as OPJ_SIZE_T,
        p_manager,
    ) != l_coc_size as usize
    {
        return 0i32;
    }
    1i32
}

/* *
 * Compares 2 COC markers (Coding style component)
 *
 * @param       p_j2k            J2K codec.
 * @param       p_first_comp_no  the index of the first component to compare.
 * @param       p_second_comp_no the index of the second component to compare.
 *
 * @return      OPJ_TRUE if equals
 */
pub(super) fn opj_j2k_compare_coc(
    mut p_j2k: &mut opj_j2k,
    mut p_first_comp_no: OPJ_UINT32,
    mut p_second_comp_no: OPJ_UINT32,
) -> OPJ_BOOL {
    let l_tcp = &p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize];
    if l_tcp.tccps[p_first_comp_no as usize].csty != l_tcp.tccps[p_second_comp_no as usize].csty {
        return 0i32;
    }
    opj_j2k_compare_SPCod_SPCoc(
        p_j2k,
        p_j2k.m_current_tile_number,
        p_first_comp_no,
        p_second_comp_no,
    )
}

/* *
 * Writes the COC marker (Coding style component)
 *
 * @param       p_j2k                   J2K codec.
 * @param       p_comp_no               the index of the component to output.
 * @param       p_data          FIXME DOC
 * @param       p_data_written  FIXME DOC
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_coc_in_memory(
    mut p_j2k: &mut opj_j2k,
    mut p_comp_no: OPJ_UINT32,
    mut p_data: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) {
    unsafe {
        let tile_no = p_j2k.m_current_tile_number;
        let numcomps = p_j2k.private_image().numcomps;
        let l_comp_room = if numcomps <= 256u32 { 1u32 } else { 2u32 };
        let l_coc_size = (5u32)
            .wrapping_add(l_comp_room)
            .wrapping_add(opj_j2k_get_SPCod_SPCoc_size(p_j2k, tile_no, p_comp_no));
        let mut l_remaining_size = l_coc_size;
        // Create a slice from the raw pointer for safe byte writing
        let buf = std::slice::from_raw_parts_mut(p_data, l_coc_size as usize);
        let mut off = 0usize;
        let tcp = &p_j2k.m_cp.tcps[tile_no as usize];
        let csty = tcp.tccps[p_comp_no as usize].csty;
        let l_tccp = &tcp.tccps[p_comp_no as usize];
        opj_write_bytes_at(buf, &mut off, J2KMarker::COC.as_u32(), 2);
        opj_write_bytes_at(buf, &mut off, l_coc_size.wrapping_sub(2u32), 2);
        opj_write_bytes_at(buf, &mut off, p_comp_no, l_comp_room as usize);
        opj_write_bytes_at(buf, &mut off, csty, 1);
        l_remaining_size = l_remaining_size.wrapping_sub((5u32).wrapping_add(l_comp_room));
        opj_j2k_write_SPCod_SPCoc(l_tccp, buf, &mut off, &mut l_remaining_size, p_manager);
        *p_data_written = l_coc_size;
    }
}

/* *
 * Gets the maximum size taken by a coc.
 *
 * @param       p_j2k   the jpeg2000 codec to use.
 */
pub(super) fn opj_j2k_get_max_coc_size(mut p_j2k: &mut opj_j2k) -> OPJ_UINT32 {
    let mut i: OPJ_UINT32 = 0;
    let mut j: OPJ_UINT32 = 0;
    let mut l_nb_comp: OPJ_UINT32 = 0;
    let mut l_nb_tiles: OPJ_UINT32 = 0;
    let mut l_max = 0 as OPJ_UINT32;
    /* preconditions */
    l_nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th);
    l_nb_comp = p_j2k.private_image().numcomps;
    i = 0 as OPJ_UINT32;
    while i < l_nb_tiles {
        j = 0 as OPJ_UINT32;
        while j < l_nb_comp {
            l_max = opj_uint_max(l_max, opj_j2k_get_SPCod_SPCoc_size(p_j2k, i, j));
            j += 1;
        }
        i += 1;
    }
    (6u32).wrapping_add(l_max)
}

/* *
 * Reads a COC marker (Coding Style Component)
 * @param       p_header_data   the data contained in the COC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the COC marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a COC marker (Coding Style Component)
 * @param       p_header_data   the data contained in the COC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the COC marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_coc(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    let numcomps = p_j2k.private_image().numcomps;
    let m_reduce = p_j2k.m_cp.m_specific_param.dec().m_reduce;

    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;

    let l_comp_room = if numcomps <= 256u32 { 1u32 } else { 2u32 };
    if p_header_size < l_comp_room.wrapping_add(1u32) {
        event_msg!(p_manager, EVT_ERROR, "Error reading COC marker\n",);
        return 0i32;
    }
    p_header_size = p_header_size.wrapping_sub(l_comp_room.wrapping_add(1u32));

    // Ccoc
    let l_comp_no = opj_read_bytes_at(buf, &mut off, l_comp_room as usize);
    if l_comp_no >= numcomps {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Error reading COC marker (bad number of components)\n",
        );
        return 0i32;
    }

    let l_tcp = p_j2k.decoder_default_tcp_mut();
    // Scoc
    l_tcp.tccps[l_comp_no as usize].csty = opj_read_bytes_at(buf, &mut off, 1);

    let l_tccp = &mut l_tcp.tccps[l_comp_no as usize];
    let (result, set_err) = opj_j2k_read_SPCod_SPCoc(
        l_tccp,
        buf,
        &mut off,
        &mut p_header_size,
        m_reduce,
        l_comp_no,
        p_manager,
    );
    if set_err {
        p_j2k.decoder().m_state |= J2KState::ERR;
    }
    if result == 0 {
        event_msg!(p_manager, EVT_ERROR, "Error reading COC marker\n",);
        return 0i32;
    }
    if p_header_size != 0u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading COC marker\n",);
        return 0i32;
    }
    1i32
}
/* *
 * Writes the QCD marker (quantization default)
 *
 * @param       p_j2k                   J2K codec.
 * @param       p_stream                the stream to write data to.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_qcd(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let l_qcd_size = (4u32).wrapping_add(opj_j2k_get_SQcd_SQcc_size(
        p_j2k,
        p_j2k.m_current_tile_number,
        0u32,
    ));
    let mut l_remaining_size = l_qcd_size;
    if l_qcd_size > p_j2k.encoder().m_header_tile_data_size {
        let enc = p_j2k.encoder();
        enc.m_header_tile_data.resize(l_qcd_size as usize, 0);
        enc.m_header_tile_data_size = l_qcd_size;
        if enc.m_header_tile_data.is_empty() && l_qcd_size != 0 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough memory to write QCD marker\n",
            );
            return 0i32;
        }
    }
    {
        let tile_no = p_j2k.m_current_tile_number;
        let l_tccp = &p_j2k.m_cp.tcps[tile_no as usize].tccps[0];
        let buf = match &mut p_j2k.m_specific_param {
            J2kSpecificParam::Encoder(e) => &mut e.m_header_tile_data,
            _ => panic!("expected encoder"),
        };
        let mut off = 0usize;
        opj_write_bytes_at(buf, &mut off, J2KMarker::QCD.as_u32(), 2);
        opj_write_bytes_at(buf, &mut off, l_qcd_size.wrapping_sub(2u32), 2);
        l_remaining_size = l_remaining_size.wrapping_sub(4u32);
        if opj_j2k_write_SQcd_SQcc(l_tccp, buf, &mut off, &mut l_remaining_size, p_manager) == 0 {
            event_msg!(p_manager, EVT_ERROR, "Error writing QCD marker\n",);
            return 0i32;
        }
    }
    if l_remaining_size != 0u32 {
        event_msg!(p_manager, EVT_ERROR, "Error writing QCD marker\n",);
        return 0i32;
    }
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_header_tile_data.as_ptr(),
        l_qcd_size as OPJ_SIZE_T,
        p_manager,
    ) != l_qcd_size as usize
    {
        return 0i32;
    }
    1i32
}
/* *
 * Reads a QCD marker (Quantization defaults)
 * @param       p_header_data   the data contained in the QCD box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the QCD marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a QCD marker (Quantization defaults)
 * @param       p_header_data   the data contained in the QCD box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the QCD marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_qcd(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;

    let l_tcp = p_j2k.decoder_default_tcp_mut();
    let l_tccp = &mut l_tcp.tccps[0];
    if opj_j2k_read_SQcd_SQcc(l_tccp, buf, &mut off, &mut p_header_size, p_manager) == 0 {
        event_msg!(p_manager, EVT_ERROR, "Error reading QCD marker\n",);
        return 0i32;
    }
    if p_header_size != 0u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading QCD marker\n",);
        return 0i32;
    }
    opj_j2k_copy_tile_quantization_parameters(p_j2k);
    1i32
}

/* *
 * Writes the QCC marker (quantization component)
 *
 * @param       p_comp_no       the index of the component to output.
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_qcc(
    mut p_j2k: &mut opj_j2k,
    mut p_comp_no: OPJ_UINT32,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_qcc_size: OPJ_UINT32 = 0;
    let mut l_remaining_size: OPJ_UINT32 = 0;
    /* preconditions */

    l_qcc_size = (5u32).wrapping_add(opj_j2k_get_SQcd_SQcc_size(
        p_j2k,
        p_j2k.m_current_tile_number,
        p_comp_no,
    ));
    l_qcc_size = (l_qcc_size as core::ffi::c_uint).wrapping_add(if p_j2k.private_image().numcomps
        <= 256u32
    {
        0i32
    } else {
        1i32
    } as core::ffi::c_uint) as OPJ_UINT32;
    l_remaining_size = l_qcc_size;
    if l_qcc_size > p_j2k.encoder().m_header_tile_data_size {
        let enc = p_j2k.encoder();
        enc.m_header_tile_data.resize(l_qcc_size as usize, 0);
        enc.m_header_tile_data_size = l_qcc_size;
        if enc.m_header_tile_data.is_empty() && l_qcc_size != 0 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough memory to write QCC marker\n",
            );
            return 0i32;
        }
    }
    let header_tile_ptr = {
        let enc = p_j2k.encoder();
        enc.m_header_tile_data.as_mut_ptr()
    };
    opj_j2k_write_qcc_in_memory(
        p_j2k,
        p_comp_no,
        header_tile_ptr,
        &mut l_remaining_size,
        p_manager,
    );
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_header_tile_data.as_ptr(),
        l_qcc_size as OPJ_SIZE_T,
        p_manager,
    ) != l_qcc_size as usize
    {
        return 0i32;
    }
    1i32
}
/* *
 * Compare QCC markers (quantization component)
 *
 * @param       p_j2k                 J2K codec.
 * @param       p_first_comp_no       the index of the first component to compare.
 * @param       p_second_comp_no      the index of the second component to compare.
 *
 * @return OPJ_TRUE if equals.
 */
pub(super) fn opj_j2k_compare_qcc(
    mut p_j2k: &mut opj_j2k,
    mut p_first_comp_no: OPJ_UINT32,
    mut p_second_comp_no: OPJ_UINT32,
) -> OPJ_BOOL {
    opj_j2k_compare_SQcd_SQcc(
        p_j2k,
        p_j2k.m_current_tile_number,
        p_first_comp_no,
        p_second_comp_no,
    )
}

/* *
 * Writes the QCC marker (quantization component)
 *
 * @param       p_j2k           J2K codec.
 * @param       p_comp_no       the index of the component to output.
 * @param       p_data          FIXME DOC
 * @param       p_data_written  the stream to write data to.
 * @param       p_manager       the user event manager.
*/
pub(super) fn opj_j2k_write_qcc_in_memory(
    mut p_j2k: &mut opj_j2k,
    mut p_comp_no: OPJ_UINT32,
    mut p_data: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) {
    unsafe {
        let mut l_qcc_size: OPJ_UINT32 = 0;
        let mut l_remaining_size: OPJ_UINT32 = 0;
        /* preconditions */
        /* L_QCC */
        l_qcc_size = (6u32).wrapping_add(opj_j2k_get_SQcd_SQcc_size(
            p_j2k,
            p_j2k.m_current_tile_number,
            p_comp_no,
        ));
        l_remaining_size = l_qcc_size;
        // Create a slice from the raw pointer for safe byte writing
        let buf = std::slice::from_raw_parts_mut(p_data, l_qcc_size as usize);
        let mut off = 0usize;
        opj_write_bytes_at(buf, &mut off, J2KMarker::QCC.as_u32(), 2);
        if p_j2k.private_image().numcomps <= 256u32 {
            l_qcc_size = l_qcc_size.wrapping_sub(1);
            opj_write_bytes_at(buf, &mut off, l_qcc_size.wrapping_sub(2u32), 2);
            opj_write_bytes_at(buf, &mut off, p_comp_no, 1);
            l_remaining_size = l_remaining_size.wrapping_sub(6u32);
        } else {
            opj_write_bytes_at(buf, &mut off, l_qcc_size.wrapping_sub(2u32), 2);
            opj_write_bytes_at(buf, &mut off, p_comp_no, 2);
            l_remaining_size = l_remaining_size.wrapping_sub(6u32);
        }
        let tile_no = p_j2k.m_current_tile_number;
        let l_tccp = &p_j2k.m_cp.tcps[tile_no as usize].tccps[p_comp_no as usize];
        opj_j2k_write_SQcd_SQcc(l_tccp, buf, &mut off, &mut l_remaining_size, p_manager);
        *p_data_written = l_qcc_size;
    }
}

/* *
 * Gets the maximum size taken by a qcc.
 */
pub(super) fn opj_j2k_get_max_qcc_size(mut p_j2k: &mut opj_j2k) -> OPJ_UINT32 {
    opj_j2k_get_max_coc_size(p_j2k)
}

/* *
 * Reads a QCC marker (Quantization component)
 * @param       p_header_data   the data contained in the QCC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the QCC marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a QCC marker (Quantization component)
 * @param       p_header_data   the data contained in the QCC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the QCC marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_qcc(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    let numcomps = p_j2k.private_image().numcomps;
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;

    let l_comp_no;
    if numcomps <= 256u32 {
        if p_header_size < 1u32 {
            event_msg!(p_manager, EVT_ERROR, "Error reading QCC marker\n",);
            return 0i32;
        }
        l_comp_no = opj_read_bytes_at(buf, &mut off, 1);
        p_header_size = p_header_size.wrapping_sub(1);
    } else {
        if p_header_size < 2u32 {
            event_msg!(p_manager, EVT_ERROR, "Error reading QCC marker\n",);
            return 0i32;
        }
        l_comp_no = opj_read_bytes_at(buf, &mut off, 2);
        p_header_size = p_header_size.wrapping_sub(2u32);
    }
    if l_comp_no >= numcomps {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Invalid component number: %d, regarding the number of components %d\n",
            l_comp_no,
            numcomps,
        );
        return 0i32;
    }
    let l_tcp = p_j2k.decoder_default_tcp_mut();
    let l_tccp = &mut l_tcp.tccps[l_comp_no as usize];
    if opj_j2k_read_SQcd_SQcc(l_tccp, buf, &mut off, &mut p_header_size, p_manager) == 0 {
        event_msg!(p_manager, EVT_ERROR, "Error reading QCC marker\n",);
        return 0i32;
    }
    if p_header_size != 0u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading QCC marker\n",);
        return 0i32;
    }
    1i32
}
/* *
 * Writes the POC marker (Progression Order Change)
 *
 * @param       p_stream                                the stream to write data to.
 * @param       p_j2k                           J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_poc(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_nb_comp: OPJ_UINT32 = 0;
        let mut l_nb_poc: OPJ_UINT32 = 0;
        let mut l_poc_size: OPJ_UINT32 = 0;
        let mut l_written_size = 0 as OPJ_UINT32;
        let mut l_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_poc_room: OPJ_UINT32 = 0;
        /* preconditions */

        l_tcp = &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize] as *mut opj_tcp_t;
        l_nb_comp = p_j2k.private_image().numcomps;
        l_nb_poc = (1u32).wrapping_add((*l_tcp).numpocs);
        if l_nb_comp <= 256u32 {
            l_poc_room = 1 as OPJ_UINT32
        } else {
            l_poc_room = 2 as OPJ_UINT32
        }
        l_poc_size = (4u32).wrapping_add(
            (5u32)
                .wrapping_add((2u32).wrapping_mul(l_poc_room))
                .wrapping_mul(l_nb_poc),
        );
        if l_poc_size > p_j2k.encoder().m_header_tile_data_size {
            let enc = p_j2k.encoder();
            enc.m_header_tile_data.resize(l_poc_size as usize, 0);
            enc.m_header_tile_data_size = l_poc_size;
            if enc.m_header_tile_data.is_empty() && l_poc_size != 0 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Not enough memory to write POC marker\n",
                );
                return 0i32;
            }
        }
        let header_tile_ptr = {
            let enc = p_j2k.encoder();
            enc.m_header_tile_data.as_mut_ptr()
        };
        opj_j2k_write_poc_in_memory(p_j2k, header_tile_ptr, &mut l_written_size, p_manager);
        if opj_stream_write_data(
            p_stream,
            p_j2k.encoder().m_header_tile_data.as_ptr(),
            l_poc_size as OPJ_SIZE_T,
            p_manager,
        ) != l_poc_size as usize
        {
            return 0i32;
        }
        1i32
    }
}
/* *
 * Writes the POC marker (Progression Order Change)
 *
 * @param       p_j2k          J2K codec.
 * @param       p_data         FIXME DOC
 * @param       p_data_written the stream to write data to.
 * @param       p_manager      the user event manager.
 */
pub(super) fn opj_j2k_write_poc_in_memory(
    mut p_j2k: &mut opj_j2k,
    mut p_data: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut _p_manager: &mut opj_event_mgr,
) {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut l_current_data = std::ptr::null_mut::<OPJ_BYTE>();
        let mut l_nb_comp: OPJ_UINT32 = 0;
        let mut l_nb_poc: OPJ_UINT32 = 0;
        let mut l_poc_size: OPJ_UINT32 = 0;
        let mut l_image = std::ptr::null_mut::<opj_image_t>();
        let mut l_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_tccp = std::ptr::null_mut::<opj_tccp_t>();
        let mut l_current_poc = std::ptr::null_mut::<opj_poc_t>();
        let mut l_poc_room: OPJ_UINT32 = 0;
        /* preconditions */
        /* Lpoc */
        l_tcp = &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize] as *mut opj_tcp_t; /* LYEpoc_i */
        l_tccp = &mut (&mut (*l_tcp).tccps)[0] as *mut opj_tccp_t; /* REpoc_i */
        l_image = p_j2k.private_image_ptr(); /* CEpoc_i */
        l_nb_comp = (*l_image).numcomps; /* Ppoc_i */
        l_nb_poc = (1u32).wrapping_add((*l_tcp).numpocs);
        if l_nb_comp <= 256u32 {
            l_poc_room = 1 as OPJ_UINT32
        } else {
            l_poc_room = 2 as OPJ_UINT32
        }
        l_poc_size = (4u32).wrapping_add(
            (5u32)
                .wrapping_add((2u32).wrapping_mul(l_poc_room))
                .wrapping_mul(l_nb_poc),
        );
        l_current_data = p_data;
        opj_write_bytes(l_current_data, J2KMarker::POC.as_u32(), 2 as OPJ_UINT32);
        l_current_data = l_current_data.offset(2);
        opj_write_bytes(
            l_current_data,
            l_poc_size.wrapping_sub(2u32),
            2 as OPJ_UINT32,
        );
        l_current_data = l_current_data.offset(2);
        l_current_poc = (*l_tcp).pocs.as_mut_ptr();
        i = 0 as OPJ_UINT32;
        while i < l_nb_poc {
            opj_write_bytes(l_current_data, (*l_current_poc).resno0, 1 as OPJ_UINT32);
            l_current_data = l_current_data.offset(1);
            opj_write_bytes(l_current_data, (*l_current_poc).compno0, l_poc_room);
            l_current_data = l_current_data.offset(l_poc_room as isize);
            opj_write_bytes(l_current_data, (*l_current_poc).layno1, 2 as OPJ_UINT32);
            l_current_data = l_current_data.offset(2);
            opj_write_bytes(l_current_data, (*l_current_poc).resno1, 1 as OPJ_UINT32);
            l_current_data = l_current_data.offset(1);
            opj_write_bytes(l_current_data, (*l_current_poc).compno1, l_poc_room);
            l_current_data = l_current_data.offset(l_poc_room as isize);
            opj_write_bytes(
                l_current_data,
                (*l_current_poc).prg as OPJ_UINT32,
                1 as OPJ_UINT32,
            );
            l_current_data = l_current_data.offset(1);
            /* change the value of the max layer according to the actual number of layers in the file, components and resolutions*/
            (*l_current_poc).layno1 = opj_int_min(
                (*l_current_poc).layno1 as OPJ_INT32,
                (*l_tcp).numlayers as OPJ_INT32,
            ) as OPJ_UINT32;
            (*l_current_poc).resno1 = opj_int_min(
                (*l_current_poc).resno1 as OPJ_INT32,
                (*l_tccp).numresolutions as OPJ_INT32,
            ) as OPJ_UINT32;
            (*l_current_poc).compno1 = opj_int_min(
                (*l_current_poc).compno1 as OPJ_INT32,
                l_nb_comp as OPJ_INT32,
            ) as OPJ_UINT32;
            l_current_poc = l_current_poc.offset(1);
            i += 1;
        }
        *p_data_written = l_poc_size;
    }
}
/* *
 * Gets the maximum size taken by the writing of a POC.
 */
pub(super) fn opj_j2k_get_max_poc_size(mut p_j2k: &mut opj_j2k) -> OPJ_UINT32 {
    let l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw) as usize;
    let l_max_poc = p_j2k.m_cp.tcps[..l_nb_tiles]
        .iter()
        .map(|tcp| tcp.numpocs)
        .max()
        .unwrap_or(0)
        .wrapping_add(1);
    (4u32).wrapping_add((9u32).wrapping_mul(l_max_poc))
}
/* *
 * Gets the maximum size taken by the toc headers of all the tile parts of any given tile.
 */
pub(super) fn opj_j2k_get_max_toc_size(mut p_j2k: &mut opj_j2k) -> OPJ_UINT32 {
    let l_nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th) as usize;
    let l_max = p_j2k.m_cp.tcps[..l_nb_tiles]
        .iter()
        .map(|tcp| tcp.m_nb_tile_parts)
        .max()
        .unwrap_or(0);
    (12u32).wrapping_mul(l_max)
}
/* *
 * Gets the maximum size taken by the headers of the SOT.
 *
 * @param       p_j2k   the jpeg2000 codec to use.
 */
pub(super) fn opj_j2k_get_specific_header_sizes(mut p_j2k: &mut opj_j2k) -> OPJ_UINT32 {
    let mut l_nb_bytes = 0u32;
    let l_nb_comps = p_j2k.private_image().numcomps.wrapping_sub(1u32);
    l_nb_bytes = l_nb_bytes.wrapping_add(opj_j2k_get_max_toc_size(p_j2k));
    if !(p_j2k.m_cp.rsiz as core::ffi::c_int >= 0x3i32
        && p_j2k.m_cp.rsiz as core::ffi::c_int <= 0x6i32)
    {
        let l_coc_bytes = opj_j2k_get_max_coc_size(p_j2k);
        l_nb_bytes = l_nb_bytes.wrapping_add(l_nb_comps.wrapping_mul(l_coc_bytes));
        let l_qcc_bytes = opj_j2k_get_max_qcc_size(p_j2k);
        l_nb_bytes = l_nb_bytes.wrapping_add(l_nb_comps.wrapping_mul(l_qcc_bytes));
    }
    l_nb_bytes = l_nb_bytes.wrapping_add(opj_j2k_get_max_poc_size(p_j2k));
    if p_j2k.encoder().m_PLT != 0 {
        let l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw);
        let mut l_max_packet_count = 0u32;
        // opj_get_encoding_packet_count still takes raw pointers (pi/opj_pi.rs)
        let l_cp: *const opj_cp_t = &p_j2k.m_cp;
        let l_img: *const opj_image_t = p_j2k.private_image_ptr();
        for i in 0..l_nb_tiles {
            l_max_packet_count = opj_uint_max(
                l_max_packet_count,
                opj_get_encoding_packet_count(l_img, l_cp, i),
            );
        }
        p_j2k.encoder().m_reserved_bytes_for_PLT =
            (6u32).wrapping_mul(opj_uint_ceildiv(l_max_packet_count, 16382u32));
        l_nb_bytes = l_nb_bytes.wrapping_add((5u32).wrapping_mul(l_max_packet_count));
        p_j2k.encoder().m_reserved_bytes_for_PLT = p_j2k
            .encoder()
            .m_reserved_bytes_for_PLT
            .wrapping_add(l_nb_bytes);
        p_j2k.encoder().m_reserved_bytes_for_PLT =
            p_j2k.encoder().m_reserved_bytes_for_PLT.wrapping_add(1u32);
        l_nb_bytes = l_nb_bytes.wrapping_add(p_j2k.encoder().m_reserved_bytes_for_PLT);
    }
    l_nb_bytes
}
/* *
 * Reads a POC marker (Progression Order Change)
 *
 * @param       p_header_data   the data contained in the POC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the POC marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a POC marker (Progression Order Change)
 *
 * @param       p_header_data   the data contained in the POC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the POC marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_poc(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    let l_nb_comp = p_j2k.private_image().numcomps;
    let l_comp_room = if l_nb_comp <= 256u32 { 1u32 } else { 2u32 };
    let l_chunk_size = (5u32).wrapping_add((2u32).wrapping_mul(l_comp_room));
    let l_current_poc_nb = p_header_size.wrapping_div(l_chunk_size);
    let l_current_poc_remaining = p_header_size.wrapping_rem(l_chunk_size);
    if l_current_poc_nb <= 0u32 || l_current_poc_remaining != 0u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading POC marker\n",);
        return 0i32;
    }

    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;

    let l_tcp = p_j2k.decoder_default_tcp_mut();
    let l_old_poc_nb = if l_tcp.POC {
        l_tcp.numpocs.wrapping_add(1u32)
    } else {
        0u32
    };
    let l_total_poc_nb = l_current_poc_nb.wrapping_add(l_old_poc_nb);
    if l_total_poc_nb >= 32u32 {
        event_msg!(p_manager, EVT_ERROR, "Too many POCs %d\n", l_total_poc_nb,);
        return 0i32;
    }
    l_tcp.POC = true;
    let numlayers = l_tcp.numlayers;
    for i in l_old_poc_nb..l_total_poc_nb {
        let poc = &mut l_tcp.pocs[i as usize];
        poc.resno0 = opj_read_bytes_at(buf, &mut off, 1);
        poc.compno0 = opj_read_bytes_at(buf, &mut off, l_comp_room as usize);
        poc.layno1 = opj_read_bytes_at(buf, &mut off, 2);
        poc.layno1 = opj_uint_min(poc.layno1, numlayers);
        poc.resno1 = opj_read_bytes_at(buf, &mut off, 1);
        poc.compno1 = opj_read_bytes_at(buf, &mut off, l_comp_room as usize);
        let l_tmp = opj_read_bytes_at(buf, &mut off, 1);
        poc.prg = l_tmp as OPJ_PROG_ORDER;
        poc.compno1 = opj_uint_min(poc.compno1, l_nb_comp);
    }
    l_tcp.numpocs = l_total_poc_nb.wrapping_sub(1u32);
    1i32
}
/* *
 * Reads a CRG marker (Component registration)
 *
 * @param       p_header_data   the data contained in the TLM box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the TLM marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a CRG marker (Component registration)
 *
 * @param       p_header_data   the data contained in the TLM box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the TLM marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_crg(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_nb_comp: OPJ_UINT32 = 0;
    /* preconditions */

    assert!(!p_header_data.is_null());
    l_nb_comp = p_j2k.private_image().numcomps;
    if p_header_size != l_nb_comp.wrapping_mul(4u32) {
        event_msg!(p_manager, EVT_ERROR, "Error reading CRG marker\n",);
        return 0i32;
    }
    /* Do not care of this at the moment since only local variables are set here */
    /*
    for
            (i = 0; i < l_nb_comp; ++i)
    {
            opj_read_bytes(p_header_data,&l_Xcrg_i,2);                              // Xcrg_i
            p_header_data+=2;
            opj_read_bytes(p_header_data,&l_Ycrg_i,2);                              // Xcrg_i
            p_header_data+=2;
    }
    */
    1i32
}
/* *
 * Reads a TLM marker (Tile Length Marker)
 *
 * @param       p_header_data   the data contained in the TLM box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the TLM marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a TLM marker (Tile Length Marker)
 *
 * @param       p_header_data   the data contained in the TLM box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the TLM marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_tlm(
    mut _p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    if p_header_size < 2u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading TLM marker\n",);
        return 0i32;
    }
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;
    let l_Ztlm = opj_read_bytes_at(buf, &mut off, 1);
    let l_Stlm = opj_read_bytes_at(buf, &mut off, 1);
    let _ = l_Ztlm; // currently unused
    let l_ST = l_Stlm >> 4i32 & 0x3u32;
    let l_SP = l_Stlm >> 6i32 & 0x1u32;
    let l_Ptlm_size = l_SP.wrapping_add(1u32).wrapping_mul(2u32);
    let l_quotient = l_Ptlm_size.wrapping_add(l_ST);
    let l_tot_num_tp_remaining = p_header_size.wrapping_sub(2u32).wrapping_rem(l_quotient);
    if l_tot_num_tp_remaining != 0u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading TLM marker\n",);
        return 0i32;
    }
    1i32
}
/* *
 * Reads a PLM marker (Packet length, main header marker)
 *
 * @param       p_header_data   the data contained in the TLM box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the TLM marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a PLM marker (Packet length, main header marker)
 *
 * @param       p_header_data   the data contained in the TLM box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the TLM marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_plm(
    mut _p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* preconditions */

    assert!(!p_header_data.is_null());
    if p_header_size < 1u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading PLM marker\n",);
        return 0i32;
    }
    /* Do not care of this at the moment since only local variables are set here */
    /*
    opj_read_bytes(p_header_data,&l_Zplm,1);                                        // Zplm
    ++p_header_data;
    --p_header_size;

    while
            (p_header_size > 0)
    {
            opj_read_bytes(p_header_data,&l_Nplm,1);                                // Nplm
            ++p_header_data;
            p_header_size -= (1+l_Nplm);
            if
                    (p_header_size < 0)
            {
                    event_msg!(p_manager, EVT_ERROR, "Error reading PLM marker\n");
                    return false;
            }
            for
                    (i = 0; i < l_Nplm; ++i)
            {
                    opj_read_bytes(p_header_data,&l_tmp,1);                         // Iplm_ij
                    ++p_header_data;
                    // take only the last seven bytes
                    l_packet_len |= (l_tmp & 0x7f);
                    if
                            (l_tmp & 0x80)
                    {
                            l_packet_len <<= 7;
                    }
                    else
                    {
            // store packet length and proceed to next packet
                            l_packet_len = 0;
                    }
            }
            if
                    (l_packet_len != 0)
            {
                    event_msg!(p_manager, EVT_ERROR, "Error reading PLM marker\n");
                    return false;
            }
    }
    */
    1i32
}

/* *
 * Reads a PLT marker (Packet length, tile-part header)
 *
 * @param       p_header_data   the data contained in the PLT box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the PLT marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a PLT marker (Packet length, tile-part header)
 *
 * @param       p_header_data   the data contained in the PLT box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the PLT marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_plt(
    mut _p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    if p_header_size < 1u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading PLT marker\n",);
        return 0i32;
    }
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;
    let _l_Zplt = opj_read_bytes_at(buf, &mut off, 1);
    let mut l_packet_len = 0u32;
    while off < p_header_size as usize {
        let l_tmp = opj_read_bytes_at(buf, &mut off, 1);
        l_packet_len |= l_tmp & 0x7fu32;
        if l_tmp & 0x80u32 != 0 {
            l_packet_len <<= 7i32;
        } else {
            l_packet_len = 0u32;
        }
    }
    if l_packet_len != 0u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading PLT marker\n",);
        return 0i32;
    }
    1i32
}
/* *
 * Reads a PPM marker (Packed headers, main header)
 *
 * @param       p_header_data   the data contained in the POC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the POC marker.
 * @param       p_manager               the user event manager.
 */
/* *
 * Reads a PPM marker (Packed packet headers, main header)
 *
 * @param       p_header_data   the data contained in the POC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the POC marker.
 * @param       p_manager               the user event manager.
 */
pub(super) fn opj_j2k_read_ppm(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    if p_header_size < 2u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading PPM marker\n",);
        return 0i32;
    }
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;

    let l_cp = &mut p_j2k.m_cp;
    l_cp.ppm = true;
    let l_Z_ppm = opj_read_bytes_at(buf, &mut off, 1);
    p_header_size = p_header_size.wrapping_sub(1);

    // Check allocation needed
    if l_cp.ppm_markers.is_empty() || l_cp.ppm_markers.len() as u32 <= l_Z_ppm {
        let l_new_count = l_Z_ppm.wrapping_add(1u32);
        l_cp.ppm_markers
            .resize(l_new_count as usize, opj_ppx::default());
    }
    if !l_cp.ppm_markers[l_Z_ppm as usize].m_data.is_empty() {
        event_msg!(p_manager, EVT_ERROR, "Zppm %u already read\n", l_Z_ppm,);
        return 0i32;
    }
    l_cp.ppm_markers[l_Z_ppm as usize].m_data_size = p_header_size;
    if p_header_size != 0 {
        // Copy remaining header data into ppm_markers using safe slice copy
        l_cp.ppm_markers[l_Z_ppm as usize].m_data = buf[off..off + p_header_size as usize].to_vec();
    } else {
        l_cp.ppm_markers[l_Z_ppm as usize].m_data = alloc::vec![];
    }
    1i32
}
/* *
 * Merges all PPM markers read (Packed headers, main header)
 *
 * @param       p_cp      main coding parameters.
 * @param       p_manager the user event manager.
 */
/* *
 * Merges all PPM markers read (Packed headers, main header)
 *
 * @param       p_cp      main coding parameters.
 * @param       p_manager the user event manager.
 */
pub(super) fn opj_j2k_merge_ppm(p_cp: &mut opj_cp_t, p_manager: &mut opj_event_mgr) -> OPJ_BOOL {
    let mut l_ppm_data_size: OPJ_UINT32 = 0;
    let mut l_N_ppm_remaining: OPJ_UINT32 = 0;
    /* preconditions */

    assert!(p_cp.ppm_buffer.is_empty());
    if !p_cp.ppm {
        return 1i32;
    }

    // --- Pass 1: compute total ppm_data_size ---
    l_ppm_data_size = 0u32;
    l_N_ppm_remaining = 0u32;
    for marker in p_cp.ppm_markers.iter() {
        if !marker.m_data.is_empty() {
            /* standard doesn't seem to require contiguous Zppm */
            let mut l_N_ppm: OPJ_UINT32;
            let data = &marker.m_data[..];
            let mut pos: usize = 0;
            let mut l_data_size = marker.m_data_size;
            if l_N_ppm_remaining >= l_data_size {
                l_N_ppm_remaining -= l_data_size;
                l_data_size = 0u32;
            } else {
                pos += l_N_ppm_remaining as usize;
                l_data_size -= l_N_ppm_remaining;
                l_N_ppm_remaining = 0u32;
            }
            if l_data_size > 0u32 {
                loop {
                    /* read Nppm */
                    if l_data_size < 4u32 {
                        /* clean up to be done on l_cp destruction */
                        event_msg!(p_manager, EVT_ERROR, "Not enough bytes to read Nppm\n",);
                        return 0i32;
                    }
                    l_N_ppm = u32::from_be_bytes([
                        data[pos],
                        data[pos + 1],
                        data[pos + 2],
                        data[pos + 3],
                    ]);
                    pos += 4;
                    l_data_size -= 4;

                    if l_ppm_data_size > u32::MAX - l_N_ppm {
                        event_msg!(p_manager, EVT_ERROR, "Too large value for Nppm\n",);
                        return 0i32;
                    }
                    l_ppm_data_size += l_N_ppm;
                    if l_data_size >= l_N_ppm {
                        l_data_size -= l_N_ppm;
                        pos += l_N_ppm as usize;
                    } else {
                        l_N_ppm_remaining = l_N_ppm - l_data_size;
                        l_data_size = 0u32;
                    }
                    if l_data_size == 0u32 {
                        break;
                    }
                }
            }
        }
    }
    if l_N_ppm_remaining != 0u32 {
        /* clean up to be done on l_cp destruction */
        event_msg!(p_manager, EVT_ERROR, "Corrupted PPM markers\n",);
        return 0i32;
    }
    p_cp.ppm_buffer = alloc::vec![0u8; l_ppm_data_size as usize];
    p_cp.ppm_len = l_ppm_data_size;

    // --- Pass 2: copy data ---
    l_ppm_data_size = 0u32;
    l_N_ppm_remaining = 0u32;
    for marker in p_cp.ppm_markers.iter_mut() {
        if !marker.m_data.is_empty() {
            /* standard doesn't seem to require contiguous Zppm */
            let mut l_N_ppm: OPJ_UINT32;
            let mut pos: usize = 0;
            let mut l_data_size = marker.m_data_size;
            if l_N_ppm_remaining >= l_data_size {
                let dst_off = l_ppm_data_size as usize;
                let len = l_data_size as usize;
                p_cp.ppm_buffer[dst_off..dst_off + len]
                    .copy_from_slice(&marker.m_data[pos..pos + len]);
                l_ppm_data_size += l_data_size;
                l_N_ppm_remaining -= l_data_size;
                l_data_size = 0u32;
            } else {
                let dst_off = l_ppm_data_size as usize;
                let len = l_N_ppm_remaining as usize;
                p_cp.ppm_buffer[dst_off..dst_off + len]
                    .copy_from_slice(&marker.m_data[pos..pos + len]);
                l_ppm_data_size += l_N_ppm_remaining;
                pos += l_N_ppm_remaining as usize;
                l_data_size -= l_N_ppm_remaining;
                l_N_ppm_remaining = 0u32;
            }
            if l_data_size > 0u32 {
                loop {
                    /* read Nppm */
                    if l_data_size < 4u32 {
                        /* clean up to be done on l_cp destruction */
                        event_msg!(p_manager, EVT_ERROR, "Not enough bytes to read Nppm\n",);
                        return 0i32;
                    }
                    l_N_ppm = u32::from_be_bytes([
                        marker.m_data[pos],
                        marker.m_data[pos + 1],
                        marker.m_data[pos + 2],
                        marker.m_data[pos + 3],
                    ]);
                    pos += 4;
                    l_data_size -= 4;
                    if l_data_size >= l_N_ppm {
                        let dst_off = l_ppm_data_size as usize;
                        let len = l_N_ppm as usize;
                        p_cp.ppm_buffer[dst_off..dst_off + len]
                            .copy_from_slice(&marker.m_data[pos..pos + len]);
                        l_ppm_data_size += l_N_ppm;
                        l_data_size -= l_N_ppm;
                        pos += l_N_ppm as usize;
                    } else {
                        let dst_off = l_ppm_data_size as usize;
                        let len = l_data_size as usize;
                        p_cp.ppm_buffer[dst_off..dst_off + len]
                            .copy_from_slice(&marker.m_data[pos..pos + len]);
                        l_ppm_data_size += l_data_size;
                        l_N_ppm_remaining = l_N_ppm - l_data_size;
                        l_data_size = 0u32;
                    }
                    if l_data_size == 0u32 {
                        break;
                    }
                }
            }
            marker.m_data.clear();
            marker.m_data_size = 0u32;
        }
    }
    // NB: downstream code reads through these raw pointers
    p_cp.ppm_data = p_cp.ppm_buffer.as_mut_ptr();
    p_cp.ppm_data_size = p_cp.ppm_len;
    p_cp.ppm_markers.clear();
    1i32
}
/* *
 * Reads a PPT marker (Packed packet headers, tile-part header)
 *
 * @param       p_header_data   the data contained in the PPT box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the PPT marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a PPT marker (Packed packet headers, tile-part header)
 *
 * @param       p_header_data   the data contained in the PPT box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the PPT marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_ppt(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    if p_header_size < 2u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading PPT marker\n",);
        return 0i32;
    }
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;

    if p_j2k.m_cp.ppm {
        event_msg!(p_manager, EVT_ERROR,
                  "Error reading PPT marker: packet header have been previously found in the main header (PPM marker).\n");
        return 0i32;
    }
    let l_tcp = &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize];
    l_tcp.ppt = true;
    let l_Z_ppt = opj_read_bytes_at(buf, &mut off, 1);
    p_header_size = p_header_size.wrapping_sub(1);

    // Check allocation needed
    if l_tcp.ppt_markers.is_empty() || l_tcp.ppt_markers.len() as u32 <= l_Z_ppt {
        let l_new_count = l_Z_ppt.wrapping_add(1u32);
        l_tcp
            .ppt_markers
            .resize(l_new_count as usize, opj_ppx::default());
    }
    if !l_tcp.ppt_markers[l_Z_ppt as usize].m_data.is_empty() {
        event_msg!(p_manager, EVT_ERROR, "Zppt %u already read\n", l_Z_ppt,);
        return 0i32;
    }
    l_tcp.ppt_markers[l_Z_ppt as usize].m_data_size = p_header_size;
    if p_header_size != 0 {
        l_tcp.ppt_markers[l_Z_ppt as usize].m_data =
            buf[off..off + p_header_size as usize].to_vec();
    } else {
        l_tcp.ppt_markers[l_Z_ppt as usize].m_data = alloc::vec![];
    }
    1i32
}
/* *
 * Merges all PPT markers read (Packed headers, tile-part header)
 *
 * @param       p_tcp   the tile.
 * @param       p_manager               the user event manager.
 */
/* *
 * Merges all PPT markers read (Packed packet headers, tile-part header)
 *
 * @param       p_tcp   the tile.
 * @param       p_manager               the user event manager.
 */
pub(super) fn opj_j2k_merge_ppt(p_tcp: &mut opj_tcp_t, p_manager: &mut opj_event_mgr) -> OPJ_BOOL {
    /* preconditions */
    if !p_tcp.ppt_buffer.is_empty() {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "opj_j2k_merge_ppt() has already been called\n",
        );
        return 0i32;
    }
    if !p_tcp.ppt {
        return 1i32;
    }
    /* can't overflow, max 256 markers of max 65536 bytes */
    let l_ppt_data_size: OPJ_UINT32 = p_tcp.ppt_markers.iter().map(|m| m.m_data_size).sum();
    p_tcp.ppt_buffer = alloc::vec![0u8; l_ppt_data_size as usize];
    p_tcp.ppt_len = l_ppt_data_size;
    let mut offset: usize = 0;
    for marker in p_tcp.ppt_markers.iter_mut() {
        if !marker.m_data.is_empty() {
            /* standard doesn't seem to require contiguous Zppt */
            let len = marker.m_data_size as usize;
            p_tcp.ppt_buffer[offset..offset + len].copy_from_slice(&marker.m_data[..len]);
            offset += len;
            marker.m_data.clear();
            marker.m_data_size = 0u32;
        }
    }
    p_tcp.ppt_markers.clear();
    // NB: downstream code reads through these raw pointers
    p_tcp.ppt_data = p_tcp.ppt_buffer.as_mut_ptr();
    p_tcp.ppt_data_size = p_tcp.ppt_len;
    1i32
}
/* *
 * Writes the TLM marker (Tile Length Marker)
 *
 * @param       p_stream                                the stream to write data to.
 * @param       p_j2k                           J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_tlm(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if p_j2k.encoder().m_total_tile_parts > 10921u32 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "A maximum of 10921 tile-parts are supported currently when writing TLM marker\n",
        );
        return 0i32;
    }
    let size_per_tile_part;
    if p_j2k.encoder().m_total_tile_parts <= 255u32 {
        size_per_tile_part = 5u32;
        p_j2k.encoder().m_Ttlmi_is_byte = 1i32;
    } else {
        size_per_tile_part = 6u32;
        p_j2k.encoder().m_Ttlmi_is_byte = 0i32;
    }
    let l_tlm_size =
        (6u32).wrapping_add(size_per_tile_part.wrapping_mul(p_j2k.encoder().m_total_tile_parts));
    if l_tlm_size > p_j2k.encoder().m_header_tile_data_size {
        let enc = p_j2k.encoder();
        enc.m_header_tile_data.resize(l_tlm_size as usize, 0);
        enc.m_header_tile_data_size = l_tlm_size;
        if enc.m_header_tile_data.is_empty() && l_tlm_size != 0 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough memory to write TLM marker\n",
            );
            return 0i32;
        }
    }
    p_j2k.encoder().m_header_tile_data.fill(0);
    p_j2k.encoder().m_tlm_start = opj_stream_tell(p_stream);
    {
        let buf = match &mut p_j2k.m_specific_param {
            J2kSpecificParam::Encoder(e) => &mut e.m_header_tile_data,
            _ => panic!("expected encoder"),
        };
        let mut off = 0usize;
        opj_write_bytes_at(buf, &mut off, J2KMarker::TLM.as_u32(), 2);
        opj_write_bytes_at(buf, &mut off, l_tlm_size.wrapping_sub(2u32), 2);
        opj_write_bytes_at(buf, &mut off, 0u32, 1);
        let stlm = if size_per_tile_part == 5u32 {
            0x50u32
        } else {
            0x60u32
        };
        opj_write_bytes_at(buf, &mut off, stlm, 1);
    }
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_header_tile_data.as_ptr(),
        l_tlm_size as OPJ_SIZE_T,
        p_manager,
    ) != l_tlm_size as usize
    {
        return 0i32;
    }
    1i32
}
/* *
 * Writes the SOT marker (Start of tile-part)
 *
 * @param       p_j2k            J2K codec.
 * @param       p_data           Output buffer
 * @param       total_data_size  Output buffer size
 * @param       p_data_written   Number of bytes written into stream
 * @param       p_stream         the stream to write data to.
 * @param       p_manager        the user event manager.
*/
pub(super) fn opj_j2k_write_sot(
    mut p_j2k: &mut opj_j2k,
    mut p_data: *mut OPJ_BYTE,
    mut total_data_size: OPJ_UINT32,
    mut p_data_written: *mut OPJ_UINT32,
    mut _p_stream: &Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if total_data_size < 12u32 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Not enough bytes in output buffer to write SOT marker\n",
        );
        return 0i32;
    }
    unsafe {
        let buf = std::slice::from_raw_parts_mut(p_data, 12);
        let mut off = 0usize;
        let tile_no = p_j2k.m_current_tile_number;
        let tile_part_no = p_j2k.encoder().m_current_tile_part_number;
        let nb_tile_parts = p_j2k.m_cp.tcps[tile_no as usize].m_nb_tile_parts;
        opj_write_bytes_at(buf, &mut off, J2KMarker::SOT.as_u32(), 2);
        opj_write_bytes_at(buf, &mut off, 10u32, 2);
        opj_write_bytes_at(buf, &mut off, tile_no, 2);
        off += 4; // skip Psot (filled later)
        opj_write_bytes_at(buf, &mut off, tile_part_no, 1);
        opj_write_bytes_at(buf, &mut off, nb_tile_parts, 1);
        *p_data_written = 12u32;
    }
    1i32
}
/* *
 * Reads values from a SOT marker (Start of tile-part)
 *
 * the j2k decoder state is not affected. No side effects, no checks except for p_header_size.
 *
 * @param       p_header_data   the data contained in the SOT marker.
 * @param       p_header_size   the size of the data contained in the SOT marker.
 * @param       p_tile_no       Isot.
 * @param       p_tot_len       Psot.
 * @param       p_current_part  TPsot.
 * @param       p_num_parts     TNsot.
 * @param       p_manager       the user event manager.
 */
pub(super) fn opj_j2k_get_sot_values(
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    p_tile_no: &mut OPJ_UINT32,
    p_tot_len: &mut OPJ_UINT32,
    p_current_part: &mut OPJ_UINT32,
    p_num_parts: &mut OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    if p_header_size != 8u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading SOT marker\n",);
        return 0i32;
    }
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, 8) };
    let mut off = 0usize;
    *p_tile_no = opj_read_bytes_at(buf, &mut off, 2);
    *p_tot_len = opj_read_bytes_at(buf, &mut off, 4);
    *p_current_part = opj_read_bytes_at(buf, &mut off, 1);
    *p_num_parts = opj_read_bytes_at(buf, &mut off, 1);
    1i32
}
/* *
 * Reads a SOT marker (Start of tile-part)
 *
 * @param       p_header_data   the data contained in the SOT marker.
 * @param       p_j2k           the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the PPT marker.
 * @param       p_manager       the user event manager.
*/
pub(super) fn opj_j2k_read_sot(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_cp = std::ptr::null_mut::<opj_cp_t>();
        let mut l_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_tot_len: OPJ_UINT32 = 0;
        let mut l_num_parts = 0 as OPJ_UINT32;
        let mut l_current_part: OPJ_UINT32 = 0;
        let mut l_tile_x: OPJ_UINT32 = 0;
        let mut l_tile_y: OPJ_UINT32 = 0;
        /* preconditions */

        if opj_j2k_get_sot_values(
            p_header_data,
            p_header_size,
            &mut p_j2k.m_current_tile_number,
            &mut l_tot_len,
            &mut l_current_part,
            &mut l_num_parts,
            p_manager,
        ) == 0
        {
            event_msg!(p_manager, EVT_ERROR, "Error reading SOT marker\n",);
            return 0i32;
        }
        l_cp = &mut p_j2k.m_cp;
        /* testcase 2.pdf.SIGFPE.706.1112 */
        if p_j2k.m_current_tile_number >= (*l_cp).tw.wrapping_mul((*l_cp).th) {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Invalid tile number %d\n",
                p_j2k.m_current_tile_number,
            );
            return 0i32;
        }
        l_tcp = &mut (&mut (*l_cp).tcps)[p_j2k.m_current_tile_number as usize] as *mut opj_tcp_t;
        l_tile_x = p_j2k.m_current_tile_number.wrapping_rem((*l_cp).tw);
        l_tile_y = p_j2k.m_current_tile_number.wrapping_div((*l_cp).tw);
        if p_j2k.decoder().m_tile_ind_to_dec < 0i32
            || p_j2k.m_current_tile_number == p_j2k.decoder().m_tile_ind_to_dec as OPJ_UINT32
        {
            /* Do only this check if we decode all tile part headers, or if */
            /* we decode one precise tile. Otherwise the m_current_tile_part_number */
            /* might not be valid */
            /* Fixes issue with id_000020,sig_06,src_001958,op_flip4,pos_149 */
            /* of https://github.com/uclouvain/openjpeg/issues/939 */
            /* We must avoid reading twice the same tile part number for a given tile */
            /* so as to avoid various issues, like opj_j2k_merge_ppt being called */
            /* several times. */
            /* ISO 15444-1 A.4.2 Start of tile-part (SOT) mandates that tile parts */
            /* should appear in increasing order. */
            if (*l_tcp).m_current_tile_part_number + 1i32 != l_current_part as OPJ_INT32 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Invalid tile part index for tile number %d. Got %d, expected %d\n",
                    p_j2k.m_current_tile_number,
                    l_current_part,
                    (*l_tcp).m_current_tile_part_number + 1i32,
                );
                return 0i32;
            }
        }
        (*l_tcp).m_current_tile_part_number = l_current_part as OPJ_INT32;
        /* USE_JPWL */
        /* look for the tile in the list of already processed tile (in parts). */
        /* Optimization possible here with a more complex data structure and with the removing of tiles */
        /* since the time taken by this function can only grow at the time */
        /* PSot should be equal to zero or >=14 or <= 2^32-1 */
        if l_tot_len != 0u32 && l_tot_len < 14u32 {
            if l_tot_len == 12u32 {
                /* MSD: Special case for the PHR data which are read by kakadu*/
                event_msg!(
                    p_manager,
                    EVT_WARNING,
                    "Empty SOT marker detected: Psot=%d.\n",
                    l_tot_len,
                );
            } else {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Psot value is not correct regards to the JPEG2000 norm: %d.\n",
                    l_tot_len,
                );
                return 0i32;
            }
        }
        /* USE_JPWL */
        /* Ref A.4.2: Psot could be equal zero if it is the last tile-part of the codestream.*/
        if l_tot_len == 0 {
            event_msg!(p_manager, EVT_INFO,
                      "Psot value of the current tile-part is equal to zero, we assuming it is the last tile-part of the codestream.\n");
            p_j2k.decoder().m_last_tile_part = 1i32
        }
        if (*l_tcp).m_nb_tile_parts != 0u32 && l_current_part >= (*l_tcp).m_nb_tile_parts {
            /* Fixes https://bugs.chromium.org/p/oss-fuzz/issues/detail?id=2851 */
            event_msg!(p_manager, EVT_ERROR,
                      "In SOT marker, TPSot (%d) is not valid regards to the previous number of tile-part (%d), giving up\n", l_current_part,
                      (*l_tcp).m_nb_tile_parts);
            p_j2k.decoder().m_last_tile_part = 1i32;
            return 0i32;
        }
        if l_num_parts != 0u32 {
            /* Number of tile-part header is provided by this tile-part header */
            l_num_parts = (l_num_parts as core::ffi::c_uint)
                .wrapping_add(p_j2k.decoder().m_nb_tile_parts_correction as _)
                as OPJ_UINT32;
            /* Useful to manage the case of textGBR.jp2 file because two values of TNSot are allowed: the correct numbers of
             * tile-parts for that tile and zero (A.4.2 of 15444-1 : 2002). */
            if (*l_tcp).m_nb_tile_parts != 0 && l_current_part >= (*l_tcp).m_nb_tile_parts {
                event_msg!(p_manager, EVT_ERROR,
                            "In SOT marker, TPSot (%d) is not valid regards to the current number of tile-part (%d), giving up\n",
                            l_current_part, (*l_tcp).m_nb_tile_parts);
                p_j2k.decoder().m_last_tile_part = 1i32;
                return 0i32;
            }
            if l_current_part >= l_num_parts {
                /* testcase 451.pdf.SIGSEGV.ce9.3723 */
                event_msg!(p_manager, EVT_ERROR,
                          "In SOT marker, TPSot (%d) is not valid regards to the current number of tile-part (header) (%d), giving up\n",
                          l_current_part, l_num_parts);
                p_j2k.decoder().m_last_tile_part = 1i32;
                return 0i32;
            }
            (*l_tcp).m_nb_tile_parts = l_num_parts
        }
        /* If know the number of tile part header we will check if we didn't read the last*/
        if (*l_tcp).m_nb_tile_parts != 0
            && (*l_tcp).m_nb_tile_parts == l_current_part.wrapping_add(1u32)
        {
            p_j2k.decoder().m_can_decode = true;
            /* Process the last tile-part header*/
        }
        if p_j2k.decoder().m_last_tile_part == 0 {
            /* Keep the size of data to skip after this marker */
            p_j2k.decoder().m_sot_length = l_tot_len.wrapping_sub(12u32)
        /* SOT_marker_size = 12 */
        } else {
            /* FIXME: need to be computed from the number of bytes remaining in the codestream */
            p_j2k.decoder().m_sot_length = 0 as OPJ_UINT32
        }
        p_j2k.decoder().m_state = J2KState::TPH;
        /* Check if the current tile is outside the area we want decode or not corresponding to the tile index*/
        if p_j2k.decoder().m_tile_ind_to_dec == -(1i32) {
            p_j2k.decoder().m_skip_data = l_tile_x < p_j2k.decoder().m_start_tile_x
                || l_tile_x >= p_j2k.decoder().m_end_tile_x
                || l_tile_y < p_j2k.decoder().m_start_tile_y
                || l_tile_y >= p_j2k.decoder().m_end_tile_y;
        } else {
            assert!(p_j2k.decoder().m_tile_ind_to_dec >= 0i32);
            p_j2k.decoder().m_skip_data =
                p_j2k.m_current_tile_number != p_j2k.decoder().m_tile_ind_to_dec as OPJ_UINT32;
        }
        /* Index */
        let cstr_index = p_j2k.cstr_index_ptr();
        if !cstr_index.is_null() {
            assert!(!(*cstr_index).tile_index.is_null());
            let tileno = p_j2k.m_current_tile_number as usize;
            let l_num_parts_usize = l_num_parts as usize;
            (*(*cstr_index)
                .tile_index
                .offset(p_j2k.m_current_tile_number as isize))
            .tileno = p_j2k.m_current_tile_number;
            (*(*cstr_index)
                .tile_index
                .offset(p_j2k.m_current_tile_number as isize))
            .current_tpsno = l_current_part;
            if l_num_parts != 0u32 {
                (*(*cstr_index)
                    .tile_index
                    .offset(p_j2k.m_current_tile_number as isize))
                .nb_tps = l_num_parts;
                (*(*cstr_index)
                    .tile_index
                    .offset(p_j2k.m_current_tile_number as isize))
                .current_nb_tps = l_num_parts;
                let Some(owned) = p_j2k.cstr_index_owned_mut() else {
                    return 0i32;
                };
                if tileno >= owned.tile_tp_indices.len() {
                    return 0i32;
                }
                owned.tile_tp_indices[tileno] =
                    vec![core::mem::zeroed::<opj_tp_index_t>(); l_num_parts_usize];
                (*(*cstr_index)
                    .tile_index
                    .offset(p_j2k.m_current_tile_number as isize))
                .tp_index = owned.tile_tp_indices[tileno].as_mut_ptr();
            } else {
                if (*(*cstr_index)
                    .tile_index
                    .offset(p_j2k.m_current_tile_number as isize))
                .tp_index
                .is_null()
                {
                    (*(*cstr_index)
                        .tile_index
                        .offset(p_j2k.m_current_tile_number as isize))
                    .current_nb_tps = 10 as OPJ_UINT32;
                    let Some(owned) = p_j2k.cstr_index_owned_mut() else {
                        return 0i32;
                    };
                    if tileno >= owned.tile_tp_indices.len() {
                        return 0i32;
                    }
                    owned.tile_tp_indices[tileno] = vec![core::mem::zeroed::<opj_tp_index_t>(); 10];
                    (*(*cstr_index)
                        .tile_index
                        .offset(p_j2k.m_current_tile_number as isize))
                    .tp_index = owned.tile_tp_indices[tileno].as_mut_ptr();
                }
                if l_current_part
                    >= (*(*cstr_index)
                        .tile_index
                        .offset(p_j2k.m_current_tile_number as isize))
                    .current_nb_tps
                {
                    (*(*cstr_index)
                        .tile_index
                        .offset(p_j2k.m_current_tile_number as isize))
                    .current_nb_tps = l_current_part.wrapping_add(1u32);
                    let tile_offset = p_j2k.m_current_tile_number as isize;
                    let new_len =
                        (*(*cstr_index).tile_index.offset(tile_offset)).current_nb_tps as usize;
                    let Some(owned) = p_j2k.cstr_index_owned_mut() else {
                        return 0i32;
                    };
                    if tileno >= owned.tile_tp_indices.len() {
                        return 0i32;
                    }
                    if owned.tile_tp_indices[tileno].len() < new_len {
                        owned.tile_tp_indices[tileno]
                            .resize(new_len, core::mem::zeroed::<opj_tp_index_t>());
                    }
                    (*(*cstr_index).tile_index.offset(tile_offset)).tp_index =
                        owned.tile_tp_indices[tileno].as_mut_ptr();
                }
            }
        }
        1i32
    }
}
/* *
 * Write one or more PLT markers in the provided buffer
 */
pub(super) fn opj_j2k_write_plt_in_memory(
    mut _p_j2k: &mut opj_j2k,
    mut marker_info: *mut opj_tcd_marker_info_t,
    mut p_data: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut Zplt = 0 as OPJ_BYTE;
        let mut Lplt: OPJ_UINT16 = 0;
        let mut p_data_start = p_data;
        let mut p_data_Lplt = p_data.offset(2);
        let mut i: OPJ_UINT32 = 0;
        opj_write_bytes(p_data, J2KMarker::PLT.as_u32(), 2 as OPJ_UINT32);
        p_data = p_data.offset(2);
        /* Reserve space for Lplt */
        p_data = p_data.offset(2);
        opj_write_bytes(p_data, Zplt as OPJ_UINT32, 1 as OPJ_UINT32);
        p_data = p_data.offset(1);
        Lplt = 3 as OPJ_UINT16;
        i = 0 as OPJ_UINT32;
        while i < (*marker_info).packet_count {
            let mut var_bytes: [OPJ_BYTE; 5] = [0; 5];
            let mut var_bytes_size = 0 as OPJ_UINT8;
            let mut packet_size = (&(*marker_info).packet_sizes)[i as usize];
            /* Packet size written in variable-length way, starting with LSB */
            var_bytes[var_bytes_size as usize] = (packet_size & 0x7fu32) as OPJ_BYTE;
            var_bytes_size = var_bytes_size.wrapping_add(1);
            packet_size >>= 7i32;
            while packet_size > 0u32 {
                var_bytes[var_bytes_size as usize] = (packet_size & 0x7fu32 | 0x80u32) as OPJ_BYTE;
                var_bytes_size = var_bytes_size.wrapping_add(1);
                packet_size >>= 7i32
            }
            /* Check if that can fit in the current PLT marker. If not, finish */
            /* current one, and start a new one */
            if Lplt as core::ffi::c_int + var_bytes_size as core::ffi::c_int > 65535i32 {
                if Zplt as core::ffi::c_int == 255i32 {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "More than 255 PLT markers would be needed for current tile-part !\n",
                    );
                    return 0i32;
                }
                /* Patch Lplt */
                opj_write_bytes(p_data_Lplt, Lplt as OPJ_UINT32, 2 as OPJ_UINT32);
                /* Start new segment */
                opj_write_bytes(p_data, J2KMarker::PLT.as_u32(), 2 as OPJ_UINT32);
                p_data = p_data.offset(2);
                /* Reserve space for Lplt */
                p_data_Lplt = p_data;
                p_data = p_data.offset(2);
                Zplt = Zplt.wrapping_add(1);
                opj_write_bytes(p_data, Zplt as OPJ_UINT32, 1 as OPJ_UINT32);
                p_data = p_data.offset(1);
                Lplt = 3 as OPJ_UINT16
            }
            Lplt = (Lplt as core::ffi::c_int + var_bytes_size as core::ffi::c_int) as OPJ_UINT16;
            /* Serialize variable-length packet size, starting with MSB */
            while var_bytes_size as core::ffi::c_int > 0i32 {
                opj_write_bytes(
                    p_data,
                    var_bytes[(var_bytes_size as core::ffi::c_int - 1i32) as usize] as OPJ_UINT32,
                    1 as OPJ_UINT32,
                );
                p_data = p_data.offset(1);
                var_bytes_size = var_bytes_size.wrapping_sub(1)
            }
            i += 1;
        }
        *p_data_written = p_data.offset_from(p_data_start) as OPJ_UINT32;
        /* Patch Lplt */
        opj_write_bytes(p_data_Lplt, Lplt as OPJ_UINT32, 2 as OPJ_UINT32);
        1i32
    }
}
/* *
 * Writes the SOD marker (Start of data)
 *
 * This also writes optional PLT markers (before SOD)
 *
 * @param       p_j2k               J2K codec.
 * @param       p_data              FIXME DOC
 * @param       p_data_written      FIXME DOC
 * @param       total_data_size   FIXME DOC
 * @param       p_stream            the stream to write data to.
 * @param       p_manager           the user event manager.
*/
pub(super) fn opj_j2k_write_sod(
    mut p_j2k: &mut opj_j2k,
    mut p_data: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut total_data_size: OPJ_UINT32,
    mut _p_stream: &Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_cstr_info = std::ptr::null_mut::<opj_codestream_info_t>();
        let mut l_remaining_data: OPJ_UINT32 = 0;
        let mut marker_info = std::ptr::null_mut::<opj_tcd_marker_info_t>();
        /* preconditions */

        if total_data_size < 4u32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough bytes in output buffer to write SOD marker\n",
            );
            return 0i32;
        }
        opj_write_bytes(p_data, J2KMarker::SOD.as_u32(), 2 as OPJ_UINT32);
        /* make room for the EOF marker */
        l_remaining_data = total_data_size.wrapping_sub(4u32);
        /* update tile coder */
        p_j2k.m_tcd.tp_num = p_j2k.encoder().m_current_poc_tile_part_number;
        p_j2k.m_tcd.cur_tp_num = p_j2k.encoder().m_current_tile_part_number;
        if p_j2k.encoder().m_current_tile_part_number == 0u32 {
            p_j2k.m_tcd.tcd_image.tiles.packno = 0 as OPJ_UINT32
        }
        *p_data_written = 0 as OPJ_UINT32;
        if p_j2k.encoder().m_PLT != 0 {
            marker_info = opj_tcd_marker_info_create(p_j2k.encoder().m_PLT);
            if marker_info.is_null() {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Cannot encode tile: opj_tcd_marker_info_create() failed\n",
                );
                return 0i32;
            }
        }
        if l_remaining_data < p_j2k.encoder().m_reserved_bytes_for_PLT {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough bytes in output buffer to write SOD marker\n",
            );
            opj_tcd_marker_info_destroy(marker_info);
            return 0i32;
        }
        l_remaining_data = (l_remaining_data as core::ffi::c_uint)
            .wrapping_sub(p_j2k.encoder().m_reserved_bytes_for_PLT)
            as OPJ_UINT32;
        if opj_tcd_encode_tile(
            &mut p_j2k.m_tcd,
            p_j2k.m_current_tile_number,
            p_data.offset(2),
            p_data_written,
            l_remaining_data,
            l_cstr_info,
            marker_info,
            p_manager,
        ) == 0
        {
            event_msg!(p_manager, EVT_ERROR, "Cannot encode tile\n",);
            opj_tcd_marker_info_destroy(marker_info);
            return 0i32;
        }
        /* For SOD */
        *p_data_written = (*p_data_written as core::ffi::c_uint).wrapping_add(2u32) as OPJ_UINT32;
        if p_j2k.encoder().m_PLT != 0 {
            let mut l_data_written_PLT = 0 as OPJ_UINT32;
            let mut plt_buf = alloc::vec![0u8; p_j2k.encoder().m_reserved_bytes_for_PLT as usize];
            let p_PLT_buffer = plt_buf.as_mut_ptr();
            if opj_j2k_write_plt_in_memory(
                p_j2k,
                marker_info,
                p_PLT_buffer,
                &mut l_data_written_PLT,
                p_manager,
            ) == 0
            {
                opj_tcd_marker_info_destroy(marker_info);
                return 0i32;
            }
            assert!(l_data_written_PLT <= p_j2k.encoder().m_reserved_bytes_for_PLT);
            /* Move PLT marker(s) before SOD */
            memmove(
                p_data.offset(l_data_written_PLT as isize) as *mut core::ffi::c_void,
                p_data as *const core::ffi::c_void,
                *p_data_written as usize,
            );
            memcpy(
                p_data as *mut core::ffi::c_void,
                p_PLT_buffer as *const core::ffi::c_void,
                l_data_written_PLT as usize,
            );
            *p_data_written = (*p_data_written as core::ffi::c_uint)
                .wrapping_add(l_data_written_PLT) as OPJ_UINT32
        }
        opj_tcd_marker_info_destroy(marker_info);
        1i32
    }
}
/* *
 * Reads a SOD marker (Start Of Data)
 *
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_stream                FIXME DOC
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_sod(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_current_read_size: OPJ_SIZE_T = 0;
        let mut l_cstr_index = std::ptr::null_mut::<opj_codestream_index_t>();
        let mut l_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_tile_len = std::ptr::null_mut::<OPJ_UINT32>();
        let mut l_sot_length_pb_detected = 0i32;
        /* preconditions */

        l_tcp = &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize] as *mut opj_tcp_t;
        if p_j2k.decoder().m_last_tile_part != 0 {
            /* opj_stream_get_number_byte_left returns OPJ_OFF_T
            // but we are in the last tile part,
            // so its result will fit on OPJ_UINT32 unless we find
            // a file with a single tile part of more than 4 GB...*/
            p_j2k.decoder().m_sot_length =
                (opj_stream_get_number_byte_left(p_stream) - 2i64) as OPJ_UINT32
        } else if p_j2k.decoder().m_sot_length >= 2u32 {
            p_j2k.decoder().m_sot_length =
                (p_j2k.decoder().m_sot_length as core::ffi::c_uint).wrapping_sub(2u32) as OPJ_UINT32
        }
        l_tile_len = &mut (*l_tcp).m_data_size;
        /* Check to avoid pass the limit of OPJ_UINT32 */
        /* Patch to support new PHR data */
        if p_j2k.decoder().m_sot_length != 0 {
            /* If we are here, we'll try to read the data after allocation */
            /* Check enough bytes left in stream before allocation */
            if p_j2k.decoder().m_sot_length as OPJ_OFF_T > opj_stream_get_number_byte_left(p_stream)
            {
                if p_j2k.m_cp.strict != 0 {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Tile part length size inconsistent with stream length\n",
                    );
                    return 0i32;
                } else {
                    event_msg!(
                        p_manager,
                        EVT_WARNING,
                        "Tile part length size inconsistent with stream length\n",
                    );
                }
            }
            if p_j2k.decoder().m_sot_length
                > (2147483647u32)
                    .wrapping_mul(2u32)
                    .wrapping_add(1u32)
                    .wrapping_sub(2u32)
            {
                event_msg!(
          p_manager,
          EVT_ERROR,
          "p_j2k->m_specific_param.m_decoder.m_sot_length > UINT_MAX - OPJ_COMMON_CBLK_DATA_EXTRA"
        );
                return 0i32;
            }
            /* Add a margin of OPJ_COMMON_CBLK_DATA_EXTRA to the allocation we */
            /* do so that opj_mqc_init_dec_common() can safely add a synthetic */
            /* 0xFFFF marker. */
            let sot_len = p_j2k.decoder().m_sot_length;
            let needed = (*l_tile_len as usize)
                .wrapping_add(sot_len as usize)
                .wrapping_add(2usize);
            if (*l_tcp).m_data.len() < needed {
                (*l_tcp).m_data.resize(needed, 0);
            }
            if (*l_tcp).m_data.is_empty() && needed != 0 {
                event_msg!(p_manager, EVT_ERROR, "Not enough memory to decode tile\n",);
                return 0i32;
            }
        } else {
            l_sot_length_pb_detected = 1i32
        }
        /* Index */
        l_cstr_index = p_j2k.cstr_index_ptr();
        if !l_cstr_index.is_null() {
            let mut l_current_pos = opj_stream_tell(p_stream) - 2i64;
            let mut l_current_tile_part = (*(*l_cstr_index)
                .tile_index
                .offset(p_j2k.m_current_tile_number as isize))
            .current_tpsno;
            (*(*(*l_cstr_index)
                .tile_index
                .offset(p_j2k.m_current_tile_number as isize))
            .tp_index
            .offset(l_current_tile_part as isize))
            .end_header = l_current_pos;
            (*(*(*l_cstr_index)
                .tile_index
                .offset(p_j2k.m_current_tile_number as isize))
            .tp_index
            .offset(l_current_tile_part as isize))
            .end_pos = l_current_pos + p_j2k.decoder().m_sot_length as i64 + 2i64;
            let sot_len_plus_2 = p_j2k.decoder().m_sot_length.wrapping_add(2u32);
            if 0i32
                == opj_j2k_add_tlmarker(
                    p_j2k,
                    p_j2k.m_current_tile_number,
                    J2KMarker::SOD,
                    l_current_pos,
                    sot_len_plus_2,
                )
            {
                event_msg!(p_manager, EVT_ERROR, "Not enough memory to add tl marker\n",);
                return 0i32;
            }
            /*l_cstr_index->packno = 0;*/
        }
        /* Patch to support new PHR data */
        if l_sot_length_pb_detected == 0 {
            l_current_read_size = opj_stream_read_data(
                p_stream,
                (*l_tcp).m_data.as_mut_ptr().add(*l_tile_len as usize),
                p_j2k.decoder().m_sot_length as OPJ_SIZE_T,
                p_manager,
            )
        } else {
            l_current_read_size = 0 as OPJ_SIZE_T
        }
        if l_current_read_size != p_j2k.decoder().m_sot_length as usize {
            p_j2k.decoder().m_state = J2KState::NEOC
        } else {
            p_j2k.decoder().m_state = J2KState::TPHSOT
        }
        *l_tile_len = (*l_tile_len as core::ffi::c_uint)
            .wrapping_add(l_current_read_size as OPJ_UINT32) as OPJ_UINT32;
        1i32
    }
}
/* *
 * Writes the RGN marker (Region Of Interest)
 *
 * @param       p_tile_no               the tile to output
 * @param       p_comp_no               the component to output
 * @param       nb_comps                the number of components
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_rgn(
    mut p_j2k: &mut opj_j2k,
    mut p_tile_no: OPJ_UINT32,
    mut p_comp_no: OPJ_UINT32,
    mut nb_comps: OPJ_UINT32,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let l_comp_room = if nb_comps <= 256u32 { 1u32 } else { 2u32 };
    let l_rgn_size = (6u32).wrapping_add(l_comp_room);
    let roishift =
        p_j2k.m_cp.tcps[p_tile_no as usize].tccps[p_comp_no as usize].roishift as OPJ_UINT32;
    {
        let buf = match &mut p_j2k.m_specific_param {
            J2kSpecificParam::Encoder(e) => &mut e.m_header_tile_data,
            _ => panic!("expected encoder"),
        };
        let mut off = 0usize;
        opj_write_bytes_at(buf, &mut off, J2KMarker::RGN.as_u32(), 2);
        opj_write_bytes_at(buf, &mut off, l_rgn_size.wrapping_sub(2u32), 2);
        opj_write_bytes_at(buf, &mut off, p_comp_no, l_comp_room as usize);
        opj_write_bytes_at(buf, &mut off, 0u32, 1);
        opj_write_bytes_at(buf, &mut off, roishift, 1);
    }
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_header_tile_data.as_ptr(),
        l_rgn_size as OPJ_SIZE_T,
        p_manager,
    ) != l_rgn_size as usize
    {
        return 0i32;
    }
    1i32
}
/* *
 * Writes the EOC marker (End of Codestream)
 *
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_eoc(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    {
        let buf = match &mut p_j2k.m_specific_param {
            J2kSpecificParam::Encoder(e) => &mut e.m_header_tile_data,
            _ => panic!("expected encoder"),
        };
        let mut off = 0usize;
        opj_write_bytes_at(buf, &mut off, J2KMarker::EOC.as_u32(), 2);
    }
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_header_tile_data.as_ptr(),
        2 as OPJ_SIZE_T,
        p_manager,
    ) != 2
    {
        return 0i32;
    }
    if opj_stream_flush(p_stream, p_manager) == 0 {
        return 0i32;
    }
    1i32
}
/* *
 * Reads a RGN marker (Region Of Interest)
 *
 * @param       p_header_data   the data contained in the POC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the POC marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a RGN marker (Region Of Interest)
 *
 * @param       p_header_data   the data contained in the POC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the POC marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_rgn(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    let l_nb_comp = p_j2k.private_image().numcomps;
    let l_comp_room = if l_nb_comp <= 256u32 { 1u32 } else { 2u32 };
    if p_header_size != (2u32).wrapping_add(l_comp_room) {
        event_msg!(p_manager, EVT_ERROR, "Error reading RGN marker\n",);
        return 0i32;
    }
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;

    let l_comp_no = opj_read_bytes_at(buf, &mut off, l_comp_room as usize);
    let _l_roi_sty = opj_read_bytes_at(buf, &mut off, 1);
    if l_comp_no >= l_nb_comp {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "bad component number in RGN (%d when there are only %d)\n",
            l_comp_no,
            l_nb_comp,
        );
        return 0i32;
    }
    // SPrgn
    let l_tcp = p_j2k.decoder_default_tcp_mut();
    l_tcp.tccps[l_comp_no as usize].roishift = opj_read_bytes_at(buf, &mut off, 1) as OPJ_INT32;
    1i32
}
pub(super) fn opj_j2k_get_tp_stride(p_tcp: &opj_tcp_t) -> OPJ_FLOAT32 {
    p_tcp.m_nb_tile_parts.wrapping_sub(1u32).wrapping_mul(14u32) as OPJ_FLOAT32
}

pub(super) fn opj_j2k_get_default_stride(_p_tcp: &opj_tcp_t) -> OPJ_FLOAT32 {
    0 as OPJ_FLOAT32
}

/* *
 * Updates the rates of the tcp.
 *
 * @param       p_stream                                the stream to write data to.
 * @param       p_j2k                           J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_update_rates(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    // Read image fields first (immutable borrow)
    let l_image = p_j2k.private_image();
    let first_comp = unsafe { &*l_image.comps };
    let l_bits_empty = (8u32)
        .wrapping_mul(first_comp.dx)
        .wrapping_mul(first_comp.dy);
    let l_size_pixel = l_image.numcomps.wrapping_mul(first_comp.prec);
    let l_numcomps = l_image.numcomps;
    let img_x0 = l_image.x0;
    let img_y0 = l_image.y0;
    let img_x1 = l_image.x1;
    let img_y1 = l_image.y1;

    let l_sot_remove = opj_stream_tell(p_stream) as OPJ_FLOAT32
        / p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw) as OPJ_FLOAT32;
    let l_tp_stride_func: fn(&opj_tcp_t) -> OPJ_FLOAT32 =
        if p_j2k.m_cp.m_specific_param.enc().m_tp_on {
            opj_j2k_get_tp_stride
        } else {
            opj_j2k_get_default_stride
        };
    let cp_th = p_j2k.m_cp.th;
    let cp_tw = p_j2k.m_cp.tw;
    let cp_tx0 = p_j2k.m_cp.tx0;
    let cp_ty0 = p_j2k.m_cp.ty0;
    let cp_tdx = p_j2k.m_cp.tdx;
    let cp_tdy = p_j2k.m_cp.tdy;

    let mut tcp_idx = 0usize;
    for i in 0..cp_th {
        for j in 0..cp_tw {
            let l_tcp = &mut p_j2k.m_cp.tcps[tcp_idx];
            let l_offset = l_tp_stride_func(l_tcp) / l_tcp.numlayers as OPJ_FLOAT32;
            let l_x0 = opj_int_max(
                cp_tx0.wrapping_add(j.wrapping_mul(cp_tdx)) as OPJ_INT32,
                img_x0 as OPJ_INT32,
            );
            let l_y0 = opj_int_max(
                cp_ty0.wrapping_add(i.wrapping_mul(cp_tdy)) as OPJ_INT32,
                img_y0 as OPJ_INT32,
            );
            let l_x1 = opj_int_min(
                cp_tx0.wrapping_add(j.wrapping_add(1u32).wrapping_mul(cp_tdx)) as OPJ_INT32,
                img_x1 as OPJ_INT32,
            );
            let l_y1 = opj_int_min(
                cp_ty0.wrapping_add(i.wrapping_add(1u32).wrapping_mul(cp_tdy)) as OPJ_INT32,
                img_y1 as OPJ_INT32,
            );
            for k in 0..l_tcp.numlayers as usize {
                if l_tcp.rates[k] > 0.0f32 {
                    l_tcp.rates[k] = (l_size_pixel as OPJ_FLOAT64
                        * (l_x1 - l_x0) as OPJ_UINT32 as core::ffi::c_double
                        * (l_y1 - l_y0) as OPJ_UINT32 as core::ffi::c_double
                        / (l_tcp.rates[k] * l_bits_empty as OPJ_FLOAT32) as core::ffi::c_double)
                        as OPJ_FLOAT32
                        - l_offset;
                }
            }
            tcp_idx += 1;
        }
    }
    tcp_idx = 0;
    for _i in 0..cp_th {
        for _j in 0..cp_tw {
            let l_tcp = &mut p_j2k.m_cp.tcps[tcp_idx];
            let l_last_res = l_tcp.numlayers.wrapping_sub(1u32) as usize;
            if l_tcp.rates[0] > 0.0f32 {
                l_tcp.rates[0] -= l_sot_remove;
                if l_tcp.rates[0] < 30.0f32 {
                    l_tcp.rates[0] = 30.0f32;
                }
            }
            for k in 1..l_last_res {
                if l_tcp.rates[k] > 0.0f32 {
                    l_tcp.rates[k] -= l_sot_remove;
                    if l_tcp.rates[k] < l_tcp.rates[k - 1] + 10.0f32 {
                        l_tcp.rates[k] = l_tcp.rates[k - 1] + 20.0f32;
                    }
                }
            }
            if l_last_res > 0 && l_tcp.rates[l_last_res] > 0.0f32 {
                l_tcp.rates[l_last_res] -= l_sot_remove + 2.0f32;
                if l_tcp.rates[l_last_res] < l_tcp.rates[l_last_res - 1] + 10.0f32 {
                    l_tcp.rates[l_last_res] = l_tcp.rates[l_last_res - 1] + 20.0f32;
                }
            }
            tcp_idx += 1;
        }
    }
    // Tile size computation — image.comps is still raw pointer
    let mut l_tile_size = 0u64;
    for i in 0..l_numcomps as isize {
        let comp = unsafe { &*p_j2k.private_image().comps.offset(i) };
        l_tile_size += opj_uint_ceildiv(cp_tdx, comp.dx) as u64
            * opj_uint_ceildiv(cp_tdy, comp.dy) as u64
            * comp.prec as u64;
    }
    l_tile_size = (l_tile_size as f64 * 1.4 / 8.0) as u64;
    l_tile_size += 500;
    l_tile_size += opj_j2k_get_specific_header_sizes(p_j2k) as u64;
    if l_tile_size > u32::MAX as u64 {
        l_tile_size = u32::MAX as u64;
    }
    p_j2k.encoder().m_encoded_tile_size = l_tile_size as OPJ_UINT32;
    {
        let enc = p_j2k.encoder();
        enc.m_encoded_tile_data
            .resize(enc.m_encoded_tile_size as usize, 0);
        if enc.m_encoded_tile_data.is_empty() && enc.m_encoded_tile_size != 0 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough memory to allocate m_encoded_tile_data. %u MB required\n",
                l_tile_size.wrapping_div(1024u64).wrapping_div(1024u64) as OPJ_UINT32,
            );
            return 0i32;
        }
    }
    if p_j2k.encoder().m_TLM != 0 {
        let enc = p_j2k.encoder();
        let need = (6u32).wrapping_mul(enc.m_total_tile_parts) as usize;
        enc.m_tlm_sot_offsets_buffer.resize(need, 0);
        if enc.m_tlm_sot_offsets_buffer.is_empty() && need != 0 {
            return 0i32;
        }
        enc.m_tlm_sot_offsets_current = 0;
    }
    1i32
}
/* *
 * Gets the offset of the header.
 *
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_get_end_header(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let cstr_index = p_j2k
        .cstr_index_owned_mut()
        .expect("cstr_index must be initialized");
    cstr_index.raw.main_head_end = opj_stream_tell(p_stream);
    1i32
}
/* *
 * Writes the CBD-MCT-MCC-MCO markers (Multi components transform)
 *
 * @param       p_stream                        the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager       the user event manager.
*/
pub(super) fn opj_j2k_write_mct_data_group(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if opj_j2k_write_cbd(p_j2k, p_stream, p_manager) == 0 {
        return 0i32;
    }
    let tile_idx = p_j2k.m_current_tile_number as usize;
    let nb_mct = p_j2k.m_cp.tcps[tile_idx].m_nb_mct_records as usize;
    for i in 0..nb_mct {
        let l_mct_record = &mut p_j2k.m_cp.tcps[tile_idx].m_mct_records[i] as *mut opj_mct_data_t;
        if opj_j2k_write_mct_record(p_j2k, l_mct_record, p_stream, p_manager) == 0 {
            return 0i32;
        }
    }
    let nb_mcc = p_j2k.m_cp.tcps[tile_idx].m_nb_mcc_records as usize;
    for i in 0..nb_mcc {
        let l_mcc_record = &mut p_j2k.m_cp.tcps[tile_idx].m_mcc_records[i]
            as *mut opj_simple_mcc_decorrelation_data_t;
        if opj_j2k_write_mcc_record(p_j2k, l_mcc_record, p_stream, p_manager) == 0 {
            return 0i32;
        }
    }
    if opj_j2k_write_mco(p_j2k, p_stream, p_manager) == 0 {
        return 0i32;
    }
    1i32
}
/* *
 * Writes COC marker for each component.
 *
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_all_coc(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut compno: OPJ_UINT32 = 0;
    /* preconditions */

    compno = 1 as OPJ_UINT32;
    while compno < p_j2k.private_image().numcomps {
        /* cod is first component of first tile */
        if opj_j2k_compare_coc(p_j2k, 0 as OPJ_UINT32, compno) == 0
            && opj_j2k_write_coc(p_j2k, compno, p_stream, p_manager) == 0
        {
            return 0i32;
        }
        compno += 1;
    }
    1i32
}
/* *
 * Writes QCC marker for each component.
 *
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_all_qcc(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut compno: OPJ_UINT32 = 0;
    /* preconditions */

    compno = 1 as OPJ_UINT32;
    while compno < p_j2k.private_image().numcomps {
        /* qcd is first component of first tile */
        if opj_j2k_compare_qcc(p_j2k, 0 as OPJ_UINT32, compno) == 0
            && opj_j2k_write_qcc(p_j2k, compno, p_stream, p_manager) == 0
        {
            return 0i32;
        }
        compno += 1;
    }
    1i32
}
/* *
 * Writes regions of interests.
 *
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_regions(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let l_nb_comps = p_j2k.private_image().numcomps;
    for compno in 0..l_nb_comps {
        if p_j2k.m_cp.tcps[0].tccps[compno as usize].roishift != 0
            && opj_j2k_write_rgn(p_j2k, 0u32, compno, l_nb_comps, p_stream, p_manager) == 0
        {
            return 0i32;
        }
    }
    1i32
}
/* *
 * Writes EPC ????
 *
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_epc(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if let Some(cstr_index) = p_j2k.cstr_index_owned_mut() {
        cstr_index.raw.codestream_size = opj_stream_tell(p_stream) as OPJ_UINT64;
        cstr_index.raw.codestream_size -= cstr_index.raw.main_head_start as OPJ_UINT64;
    }
    1i32
}
/* *
 * Reads an unknown marker
 *
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_stream                the stream object to read from.
 * @param       output_marker           FIXME DOC
 * @param       p_manager               the user event manager.
 *
 * @return      true                    if the marker could be deduced.
*/
pub(super) fn opj_j2k_read_unk(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut output_marker: &mut J2KMarker,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_unknown_marker: OPJ_UINT32 = 0;
    let mut l_size_unk = 2 as OPJ_UINT32;
    let mut l_marker_handler = J2KMarker::UNK(0);
    /* preconditions*/

    event_msg!(p_manager, EVT_WARNING, "Unknown marker\n",);
    loop {
        /* Try to read 2 bytes (the next marker ID) from stream and copy them into the buffer*/
        if opj_stream_read_data(
            p_stream,
            p_j2k.decoder().m_header_data.as_mut_ptr(),
            2 as OPJ_SIZE_T,
            p_manager,
        ) != 2
        {
            event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
            return 0i32;
        }
        /* read 2 bytes as the new marker ID*/
        opj_read_bytes(
            p_j2k.decoder().m_header_data.as_ptr(),
            &mut l_unknown_marker,
            2 as OPJ_UINT32,
        );
        if l_unknown_marker < 0xff00u32 {
            continue;
        }
        /* Get the marker handler from the marker ID*/
        l_marker_handler = J2KMarker::from(l_unknown_marker);
        if p_j2k.decoder().m_state & l_marker_handler.states() == J2KState::NONE {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Marker is not compliant with its position\n",
            );
            return 0i32;
        } else if !l_marker_handler.is_unknown() {
            /* Add the marker to the codestream index*/
            if l_marker_handler != J2KMarker::SOT {
                let mut res = opj_j2k_add_mhmarker(
                    p_j2k,
                    J2KMarker::UNK(0),
                    (opj_stream_tell(p_stream) as OPJ_UINT32).wrapping_sub(l_size_unk) as OPJ_OFF_T,
                    l_size_unk,
                );
                if res == 0i32 {
                    event_msg!(p_manager, EVT_ERROR, "Not enough memory to add mh marker\n",);
                    return 0i32;
                }
            }
            break;
        /* next marker is known and well located */
        } else {
            l_size_unk = (l_size_unk as core::ffi::c_uint).wrapping_add(2u32) as OPJ_UINT32
        }
    }
    *output_marker = l_marker_handler;
    1i32
}
/* *
 * Writes the MCT marker (Multiple Component Transform)
 *
 * @param       p_j2k           J2K codec.
 * @param       p_mct_record    FIXME DOC
 * @param       p_stream        the stream to write data to.
 * @param       p_manager       the user event manager.
*/
pub(super) fn opj_j2k_write_mct_record(
    mut p_j2k: &mut opj_j2k,
    mut p_mct_record: *mut opj_mct_data_t,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    // Extract fields from raw pointer in a single pinpoint unsafe
    let (m_data_size, m_index, m_array_type, m_element_type, m_data_slice) = unsafe {
        let rec = &*p_mct_record;
        (
            rec.m_data_size,
            rec.m_index,
            rec.m_array_type as u32,
            rec.m_element_type as u32,
            rec.m_data.as_slice(),
        )
    };
    let l_mct_size = (10u32).wrapping_add(m_data_size);
    if l_mct_size > p_j2k.encoder().m_header_tile_data_size {
        let enc = p_j2k.encoder();
        enc.m_header_tile_data.resize(l_mct_size as usize, 0);
        enc.m_header_tile_data_size = l_mct_size;
        if enc.m_header_tile_data.is_empty() && l_mct_size != 0 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Not enough memory to write MCT marker\n",
            );
            return 0i32;
        }
    }
    {
        let buf = match &mut p_j2k.m_specific_param {
            J2kSpecificParam::Encoder(e) => &mut e.m_header_tile_data,
            _ => panic!("expected encoder"),
        };
        let mut off = 0usize;
        opj_write_bytes_at(buf, &mut off, J2KMarker::MCT.as_u32(), 2);
        opj_write_bytes_at(buf, &mut off, l_mct_size.wrapping_sub(2u32), 2);
        opj_write_bytes_at(buf, &mut off, 0u32, 2);
        let l_tmp = (m_index & 0xffu32) | (m_array_type << 8i32) | (m_element_type << 10i32);
        opj_write_bytes_at(buf, &mut off, l_tmp, 2);
        opj_write_bytes_at(buf, &mut off, 0u32, 2);
        buf[off..off + m_data_size as usize].copy_from_slice(&m_data_slice[..m_data_size as usize]);
    }
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_header_tile_data.as_ptr(),
        l_mct_size as OPJ_SIZE_T,
        p_manager,
    ) != l_mct_size as usize
    {
        return 0i32;
    }
    1i32
}
/* *
 * Reads a MCT marker (Multiple Component Transform)
 *
 * @param       p_header_data   the data contained in the MCT box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the MCT marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a MCT marker (Multiple Component Transform)
 *
 * @param       p_header_data   the data contained in the MCT box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the MCT marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_mct(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;

    let l_tcp = p_j2k.decoder_default_tcp_mut();

    if p_header_size < 2u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading MCT marker\n",);
        return 0i32;
    }
    // Zmct
    let l_zmct = opj_read_bytes_at(buf, &mut off, 2);
    if l_zmct != 0u32 {
        event_msg!(
            p_manager,
            EVT_WARNING,
            "Cannot take in charge mct data within multiple MCT records\n",
        );
        return 1i32;
    }
    if p_header_size <= 6u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading MCT marker\n",);
        return 0i32;
    }
    // Imct
    let l_tmp = opj_read_bytes_at(buf, &mut off, 2);
    let l_indix = l_tmp & 0xffu32;

    // Find existing mct record or create new one
    let mut found_idx = None;
    for i in 0..l_tcp.m_nb_mct_records as usize {
        if l_tcp.m_mct_records[i].m_index == l_indix {
            found_idx = Some(i);
            break;
        }
    }

    let mct_idx = if let Some(idx) = found_idx {
        idx
    } else {
        // NOT FOUND — grow if needed, then use next slot
        if l_tcp.m_nb_mct_records == l_tcp.m_nb_max_mct_records {
            let old_base = l_tcp.m_mct_records.as_mut_ptr();
            l_tcp.m_nb_max_mct_records = l_tcp.m_nb_max_mct_records.wrapping_add(10u32);
            l_tcp.m_mct_records.resize(
                l_tcp.m_nb_max_mct_records as usize,
                opj_mct_data_t::default(),
            );
            let new_base = l_tcp.m_mct_records.as_mut_ptr();
            // Update m_mcc_records[].m_offset_array and m_decorrelation_array
            // to point to the new addresses (pointer rebase)
            if new_base != old_base {
                unsafe {
                    for i in 0..l_tcp.m_nb_mcc_records as usize {
                        let l_mcc = &mut l_tcp.m_mcc_records[i];
                        if !l_mcc.m_decorrelation_array.is_null() {
                            l_mcc.m_decorrelation_array = new_base
                                .offset(l_mcc.m_decorrelation_array.offset_from(old_base) as isize);
                        }
                        if !l_mcc.m_offset_array.is_null() {
                            l_mcc.m_offset_array = new_base
                                .offset(l_mcc.m_offset_array.offset_from(old_base) as isize);
                        }
                    }
                }
            }
        }
        let idx = l_tcp.m_nb_mct_records as usize;
        l_tcp.m_nb_mct_records = l_tcp.m_nb_mct_records.wrapping_add(1);
        idx
    };

    let l_mct_data = &mut l_tcp.m_mct_records[mct_idx];
    l_mct_data.m_data.clear();
    l_mct_data.m_data_size = 0u32;
    l_mct_data.m_index = l_indix;
    l_mct_data.m_array_type = (l_tmp >> 8i32 & 3u32) as J2K_MCT_ARRAY_TYPE;
    l_mct_data.m_element_type = MCTElementType::new(l_tmp >> 10i32 & 3u32);

    // Ymct
    let l_ymct = opj_read_bytes_at(buf, &mut off, 2);
    if l_ymct != 0u32 {
        event_msg!(
            p_manager,
            EVT_WARNING,
            "Cannot take in charge multiple MCT markers\n",
        );
        return 1i32;
    }
    p_header_size = p_header_size.wrapping_sub(6u32);
    // Copy remaining data
    if p_header_size != 0 {
        l_mct_data.m_data = buf[off..off + p_header_size as usize].to_vec();
    }
    l_mct_data.m_data_size = p_header_size;
    1i32
}
/* *
 * Writes the MCC marker (Multiple Component Collection)
 *
 * @param       p_j2k                   J2K codec.
 * @param       p_mcc_record            FIXME DOC
 * @param       p_stream                the stream to write data to.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_mcc_record(
    mut p_j2k: &mut opj_j2k,
    mut p_mcc_record: *mut opj_simple_mcc_decorrelation_data,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut l_mcc_size: OPJ_UINT32 = 0;
        let mut l_current_data = std::ptr::null_mut::<OPJ_BYTE>();
        let mut l_nb_bytes_for_comp: OPJ_UINT32 = 0;
        let mut l_mask: OPJ_UINT32 = 0;
        let mut l_tmcc: OPJ_UINT32 = 0;
        /* preconditions */
        /* Lmcc */

        if (*p_mcc_record).m_nb_comps > 255u32 {
            l_nb_bytes_for_comp = 2 as OPJ_UINT32;
            l_mask = 0x8000 as OPJ_UINT32
        } else {
            l_nb_bytes_for_comp = 1 as OPJ_UINT32;
            l_mask = 0 as OPJ_UINT32
        }
        l_mcc_size = (*p_mcc_record)
            .m_nb_comps
            .wrapping_mul(2u32)
            .wrapping_mul(l_nb_bytes_for_comp)
            .wrapping_add(19u32);
        if l_mcc_size > p_j2k.encoder().m_header_tile_data_size {
            let enc = p_j2k.encoder();
            enc.m_header_tile_data.resize(l_mcc_size as usize, 0);
            enc.m_header_tile_data_size = l_mcc_size;
            if enc.m_header_tile_data.is_empty() && l_mcc_size != 0 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Not enough memory to write MCC marker\n",
                );
                return 0i32;
            }
        }
        l_current_data = p_j2k.encoder().m_header_tile_data.as_mut_ptr();
        opj_write_bytes(l_current_data, J2KMarker::MCC.as_u32(), 2 as OPJ_UINT32);
        l_current_data = l_current_data.offset(2);
        opj_write_bytes(
            l_current_data,
            l_mcc_size.wrapping_sub(2u32),
            2 as OPJ_UINT32,
        );
        l_current_data = l_current_data.offset(2);
        /* first marker */
        opj_write_bytes(l_current_data, 0 as OPJ_UINT32, 2 as OPJ_UINT32); /* Zmcc */
        l_current_data = l_current_data.offset(2); /* Imcc -> no need for other values, take the first */
        opj_write_bytes(l_current_data, (*p_mcc_record).m_index, 1 as OPJ_UINT32);
        l_current_data = l_current_data.offset(1);
        /* only one marker atm */
        opj_write_bytes(l_current_data, 0 as OPJ_UINT32, 2 as OPJ_UINT32); /* Ymcc */
        l_current_data = l_current_data.offset(2); /* Qmcc -> number of collections -> 1 */
        opj_write_bytes(l_current_data, 1 as OPJ_UINT32, 2 as OPJ_UINT32); /* Xmcci type of component transformation -> array based decorrelation */
        l_current_data = l_current_data.offset(2); /* Nmcci number of input components involved and size for each component offset = 8 bits */
        opj_write_bytes(l_current_data, 0x1 as OPJ_UINT32, 1 as OPJ_UINT32); /* Cmccij Component offset*/
        l_current_data = l_current_data.offset(1); /* Mmcci number of output components involved and size for each component offset = 8 bits */
        opj_write_bytes(
            l_current_data,
            (*p_mcc_record).m_nb_comps | l_mask,
            2 as OPJ_UINT32,
        ); /* Wmccij Component offset*/
        l_current_data = l_current_data.offset(2); /* Tmcci : use MCT defined as number 1 and irreversible array based. */
        i = 0 as OPJ_UINT32;
        while i < (*p_mcc_record).m_nb_comps {
            opj_write_bytes(l_current_data, i, l_nb_bytes_for_comp);
            l_current_data = l_current_data.offset(l_nb_bytes_for_comp as isize);
            i += 1;
        }
        opj_write_bytes(
            l_current_data,
            (*p_mcc_record).m_nb_comps | l_mask,
            2 as OPJ_UINT32,
        );
        l_current_data = l_current_data.offset(2);
        i = 0 as OPJ_UINT32;
        while i < (*p_mcc_record).m_nb_comps {
            opj_write_bytes(l_current_data, i, l_nb_bytes_for_comp);
            l_current_data = l_current_data.offset(l_nb_bytes_for_comp as isize);
            i += 1;
        }
        l_tmcc = ((!(*p_mcc_record).m_is_irreversible) as core::ffi::c_uint & 1u32) << 16i32;
        if !(*p_mcc_record).m_decorrelation_array.is_null() {
            l_tmcc |= (*(*p_mcc_record).m_decorrelation_array).m_index
        }
        if !(*p_mcc_record).m_offset_array.is_null() {
            l_tmcc |= (*(*p_mcc_record).m_offset_array).m_index << 8i32
        }
        opj_write_bytes(l_current_data, l_tmcc, 3 as OPJ_UINT32);
        l_current_data = l_current_data.offset(3);
        if opj_stream_write_data(
            p_stream,
            p_j2k.encoder().m_header_tile_data.as_ptr(),
            l_mcc_size as OPJ_SIZE_T,
            p_manager,
        ) != l_mcc_size as usize
        {
            return 0i32;
        }
        1i32
    }
}
/* *
 * Reads a MCC marker (Multiple Component Collection)
 *
 * @param       p_header_data   the data contained in the MCC box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the MCC marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_mcc(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut j: OPJ_UINT32 = 0;
        let mut l_tmp: OPJ_UINT32 = 0;
        let mut l_indix: OPJ_UINT32 = 0;
        let mut l_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_mcc_record = std::ptr::null_mut::<opj_simple_mcc_decorrelation_data_t>();
        let mut l_mct_data = std::ptr::null_mut::<opj_mct_data_t>();
        let mut l_nb_collections: OPJ_UINT32 = 0;
        let mut l_nb_comps: OPJ_UINT32 = 0;
        let mut l_nb_bytes_by_comp: OPJ_UINT32 = 0;
        let mut l_new_mcc = 0i32;
        /* preconditions */

        assert!(!p_header_data.is_null());
        l_tcp = if p_j2k.decoder().m_state == J2KState::TPH {
            &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize] as *mut opj_tcp_t
        } else {
            p_j2k.decoder_default_tcp_ptr()
        };
        if p_header_size < 2u32 {
            event_msg!(p_manager, EVT_ERROR, "Error reading MCC marker\n",);
            return 0i32;
        }
        /* first marker */
        opj_read_bytes(p_header_data, &mut l_tmp, 2 as OPJ_UINT32); /* Zmcc */
        p_header_data = p_header_data.offset(2); /* Imcc -> no need for other values, take the first */
        if l_tmp != 0u32 {
            event_msg!(
                p_manager,
                EVT_WARNING,
                "Cannot take in charge multiple data spanning\n",
            );
            return 1i32;
        }
        if p_header_size < 7u32 {
            event_msg!(p_manager, EVT_ERROR, "Error reading MCC marker\n",);
            return 0i32;
        }
        opj_read_bytes(p_header_data, &mut l_indix, 1 as OPJ_UINT32);
        p_header_data = p_header_data.offset(1);
        l_mcc_record = (*l_tcp).m_mcc_records.as_mut_ptr();
        i = 0 as OPJ_UINT32;
        while i < (*l_tcp).m_nb_mcc_records {
            if (*l_mcc_record).m_index == l_indix {
                break;
            }
            l_mcc_record = l_mcc_record.offset(1);
            i += 1;
        }
        /* * NOT FOUND */
        if i == (*l_tcp).m_nb_mcc_records {
            if (*l_tcp).m_nb_mcc_records == (*l_tcp).m_nb_max_mcc_records {
                (*l_tcp).m_nb_max_mcc_records = ((*l_tcp).m_nb_max_mcc_records as core::ffi::c_uint)
                    .wrapping_add(10u32)
                    as OPJ_UINT32;
                (*l_tcp).m_mcc_records.resize(
                    (*l_tcp).m_nb_max_mcc_records as usize,
                    opj_simple_mcc_decorrelation_data_t::default(),
                );
            }
            l_mcc_record = (*l_tcp)
                .m_mcc_records
                .as_mut_ptr()
                .offset((*l_tcp).m_nb_mcc_records as isize);
            l_new_mcc = 1i32
        }
        (*l_mcc_record).m_index = l_indix;
        /* only one marker atm */
        opj_read_bytes(p_header_data, &mut l_tmp, 2 as OPJ_UINT32); /* Ymcc */
        p_header_data = p_header_data.offset(2); /* Qmcc -> number of collections -> 1 */
        if l_tmp != 0u32 {
            event_msg!(
                p_manager,
                EVT_WARNING,
                "Cannot take in charge multiple data spanning\n",
            ); /* Xmcci type of component transformation -> array based decorrelation */
            return 1i32;
        } /* Cmccij Component offset*/
        opj_read_bytes(p_header_data, &mut l_nb_collections, 2 as OPJ_UINT32); /* Wmccij Component offset*/
        p_header_data = p_header_data.offset(2); /* Wmccij Component offset*/
        if l_nb_collections > 1u32 {
            event_msg!(
                p_manager,
                EVT_WARNING,
                "Cannot take in charge multiple collections\n",
            );
            return 1i32;
        }
        p_header_size = (p_header_size as core::ffi::c_uint).wrapping_sub(7u32) as OPJ_UINT32;
        i = 0 as OPJ_UINT32;
        while i < l_nb_collections {
            if p_header_size < 3u32 {
                event_msg!(p_manager, EVT_ERROR, "Error reading MCC marker\n",);
                return 0i32;
            }
            opj_read_bytes(p_header_data, &mut l_tmp, 1 as OPJ_UINT32);
            p_header_data = p_header_data.offset(1);
            if l_tmp != 1u32 {
                event_msg!(
                    p_manager,
                    EVT_WARNING,
                    "Cannot take in charge collections other than array decorrelation\n",
                );
                return 1i32;
            }
            opj_read_bytes(p_header_data, &mut l_nb_comps, 2 as OPJ_UINT32);
            p_header_data = p_header_data.offset(2);
            p_header_size = (p_header_size as core::ffi::c_uint).wrapping_sub(3u32) as OPJ_UINT32;
            l_nb_bytes_by_comp = (1u32).wrapping_add(l_nb_comps >> 15i32);
            (*l_mcc_record).m_nb_comps = l_nb_comps & 0x7fffu32;
            if p_header_size
                < l_nb_bytes_by_comp
                    .wrapping_mul((*l_mcc_record).m_nb_comps)
                    .wrapping_add(2u32)
            {
                event_msg!(p_manager, EVT_ERROR, "Error reading MCC marker\n",);
                return 0i32;
            }
            p_header_size = (p_header_size as core::ffi::c_uint).wrapping_sub(
                l_nb_bytes_by_comp
                    .wrapping_mul((*l_mcc_record).m_nb_comps)
                    .wrapping_add(2u32),
            ) as OPJ_UINT32;
            j = 0 as OPJ_UINT32;
            while j < (*l_mcc_record).m_nb_comps {
                opj_read_bytes(p_header_data, &mut l_tmp, l_nb_bytes_by_comp);
                p_header_data = p_header_data.offset(l_nb_bytes_by_comp as isize);
                if l_tmp != j {
                    event_msg!(
                        p_manager,
                        EVT_WARNING,
                        "Cannot take in charge collections with indix shuffle\n",
                    );
                    return 1i32;
                }
                j += 1;
            }
            opj_read_bytes(p_header_data, &mut l_nb_comps, 2 as OPJ_UINT32);
            p_header_data = p_header_data.offset(2);
            l_nb_bytes_by_comp = (1u32).wrapping_add(l_nb_comps >> 15i32);
            l_nb_comps &= 0x7fffu32;
            if l_nb_comps != (*l_mcc_record).m_nb_comps {
                event_msg!(
                    p_manager,
                    EVT_WARNING,
                    "Cannot take in charge collections without same number of indixes\n",
                );
                return 1i32;
            }
            if p_header_size
                < l_nb_bytes_by_comp
                    .wrapping_mul((*l_mcc_record).m_nb_comps)
                    .wrapping_add(3u32)
            {
                event_msg!(p_manager, EVT_ERROR, "Error reading MCC marker\n",);
                return 0i32;
            }
            p_header_size = (p_header_size as core::ffi::c_uint).wrapping_sub(
                l_nb_bytes_by_comp
                    .wrapping_mul((*l_mcc_record).m_nb_comps)
                    .wrapping_add(3u32),
            ) as OPJ_UINT32;
            j = 0 as OPJ_UINT32;
            while j < (*l_mcc_record).m_nb_comps {
                opj_read_bytes(p_header_data, &mut l_tmp, l_nb_bytes_by_comp);
                p_header_data = p_header_data.offset(l_nb_bytes_by_comp as isize);
                if l_tmp != j {
                    event_msg!(
                        p_manager,
                        EVT_WARNING,
                        "Cannot take in charge collections with indix shuffle\n",
                    );
                    return 1i32;
                }
                j += 1;
            }
            opj_read_bytes(p_header_data, &mut l_tmp, 3 as OPJ_UINT32);
            p_header_data = p_header_data.offset(3);
            (*l_mcc_record).m_is_irreversible = l_tmp >> 16i32 & 1u32 == 0;
            (*l_mcc_record).m_decorrelation_array = std::ptr::null_mut::<opj_mct_data_t>();
            (*l_mcc_record).m_offset_array = std::ptr::null_mut::<opj_mct_data_t>();
            l_indix = l_tmp & 0xffu32;
            if l_indix != 0u32 {
                l_mct_data = (*l_tcp).m_mct_records.as_mut_ptr();
                j = 0 as OPJ_UINT32;
                while j < (*l_tcp).m_nb_mct_records {
                    if (*l_mct_data).m_index == l_indix {
                        (*l_mcc_record).m_decorrelation_array = l_mct_data;
                        break;
                    } else {
                        l_mct_data = l_mct_data.offset(1);
                        j += 1;
                    }
                }
                if (*l_mcc_record).m_decorrelation_array.is_null() {
                    event_msg!(p_manager, EVT_ERROR, "Error reading MCC marker\n",);
                    return 0i32;
                }
            }
            l_indix = l_tmp >> 8i32 & 0xffu32;
            if l_indix != 0u32 {
                l_mct_data = (*l_tcp).m_mct_records.as_mut_ptr();
                j = 0 as OPJ_UINT32;
                while j < (*l_tcp).m_nb_mct_records {
                    if (*l_mct_data).m_index == l_indix {
                        (*l_mcc_record).m_offset_array = l_mct_data;
                        break;
                    } else {
                        l_mct_data = l_mct_data.offset(1);
                        j += 1;
                    }
                }
                if (*l_mcc_record).m_offset_array.is_null() {
                    event_msg!(p_manager, EVT_ERROR, "Error reading MCC marker\n",);
                    return 0i32;
                }
            }
            i += 1;
        }
        if p_header_size != 0u32 {
            event_msg!(p_manager, EVT_ERROR, "Error reading MCC marker\n",);
            return 0i32;
        }
        if l_new_mcc != 0 {
            (*l_tcp).m_nb_mcc_records = (*l_tcp).m_nb_mcc_records.wrapping_add(1)
        }
        1i32
    }
}
/* *
 * Writes the MCO marker (Multiple component transformation ordering)
 *
 * @param       p_stream                                the stream to write data to.
 * @param       p_j2k                           J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_mco(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_current_data = std::ptr::null_mut::<OPJ_BYTE>();
        let mut l_mco_size: OPJ_UINT32 = 0;
        let mut l_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_mcc_record = std::ptr::null_mut::<opj_simple_mcc_decorrelation_data_t>();
        let mut i: OPJ_UINT32 = 0;
        /* preconditions */
        /* Lmco */
        /* Imco -> use the mcc indicated by 1*/
        l_tcp = &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize] as *mut opj_tcp_t;
        l_mco_size = (5u32).wrapping_add((*l_tcp).m_nb_mcc_records);
        if l_mco_size > p_j2k.encoder().m_header_tile_data_size {
            let enc = p_j2k.encoder();
            enc.m_header_tile_data.resize(l_mco_size as usize, 0);
            enc.m_header_tile_data_size = l_mco_size;
            if enc.m_header_tile_data.is_empty() && l_mco_size != 0 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Not enough memory to write MCO marker\n",
                );
                return 0i32;
            }
        }
        l_current_data = p_j2k.encoder().m_header_tile_data.as_mut_ptr();
        opj_write_bytes(l_current_data, J2KMarker::MCO.as_u32(), 2 as OPJ_UINT32);
        l_current_data = l_current_data.offset(2);
        opj_write_bytes(
            l_current_data,
            l_mco_size.wrapping_sub(2u32),
            2 as OPJ_UINT32,
        );
        l_current_data = l_current_data.offset(2);
        opj_write_bytes(l_current_data, (*l_tcp).m_nb_mcc_records, 1 as OPJ_UINT32);
        l_current_data = l_current_data.offset(1);
        l_mcc_record = (*l_tcp).m_mcc_records.as_mut_ptr();
        i = 0 as OPJ_UINT32;
        while i < (*l_tcp).m_nb_mcc_records {
            opj_write_bytes(l_current_data, (*l_mcc_record).m_index, 1 as OPJ_UINT32);
            l_current_data = l_current_data.offset(1);
            l_mcc_record = l_mcc_record.offset(1);
            i += 1;
        }
        if opj_stream_write_data(
            p_stream,
            p_j2k.encoder().m_header_tile_data.as_ptr(),
            l_mco_size as OPJ_SIZE_T,
            p_manager,
        ) != l_mco_size as usize
        {
            return 0i32;
        }
        1i32
    }
}
/* *
 * Reads a MCO marker (Multiple Component Transform Ordering)
 *
 * @param       p_header_data   the data contained in the MCO box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the MCO marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a MCO marker (Multiple Component Transform Ordering)
 *
 * @param       p_header_data   the data contained in the MCO box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the MCO marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_mco(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    let numcomps = p_j2k.private_image().numcomps;

    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;

    if p_header_size < 1u32 {
        event_msg!(p_manager, EVT_ERROR, "Error reading MCO marker\n",);
        return 0i32;
    }
    let l_nb_stages = opj_read_bytes_at(buf, &mut off, 1);
    if l_nb_stages > 1u32 {
        event_msg!(
            p_manager,
            EVT_WARNING,
            "Cannot take in charge multiple transformation stages.\n",
        );
        return 1i32;
    }
    if p_header_size != l_nb_stages.wrapping_add(1u32) {
        event_msg!(p_manager, EVT_WARNING, "Error reading MCO marker\n",);
        return 0i32;
    }
    let l_tcp = p_j2k.decoder_default_tcp_mut();
    for i in 0..numcomps as usize {
        l_tcp.tccps[i].m_dc_level_shift = 0i32;
    }
    l_tcp.m_mct_decoding_matrix.clear();

    // Read stage indices and apply MCT — add_mct still takes *mut opj_tcp_t
    let l_tcp_ptr = l_tcp as *mut opj_tcp_t;
    for _i in 0..l_nb_stages {
        let l_tmp = opj_read_bytes_at(buf, &mut off, 1);
        if opj_j2k_add_mct(l_tcp_ptr, p_j2k.private_image_mut(), l_tmp) == 0 {
            return 0i32;
        }
    }
    1i32
}
pub(super) fn opj_j2k_add_mct(
    mut p_tcp: *mut opj_tcp_t,
    mut p_image: &mut opj_image,
    mut p_index: OPJ_UINT32,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut l_mcc_record = std::ptr::null_mut::<opj_simple_mcc_decorrelation_data_t>();
        let mut l_deco_array = std::ptr::null_mut::<opj_mct_data_t>();
        let mut l_offset_array = std::ptr::null_mut::<opj_mct_data_t>();
        let mut l_data_size: OPJ_UINT32 = 0;
        let mut _l_mct_size: OPJ_UINT32 = 0;
        let mut _l_offset_size: OPJ_UINT32 = 0;
        let mut l_nb_elem: OPJ_UINT32 = 0;
        let mut l_offset_data = std::ptr::null_mut::<OPJ_UINT32>();
        let mut l_current_offset_data = std::ptr::null_mut::<OPJ_UINT32>();
        let mut l_tccp = std::ptr::null_mut::<opj_tccp_t>();
        /* preconditions */
        assert!(!p_tcp.is_null());
        l_mcc_record = (*p_tcp).m_mcc_records.as_mut_ptr();
        i = 0 as OPJ_UINT32;
        while i < (*p_tcp).m_nb_mcc_records {
            if (*l_mcc_record).m_index == p_index {
                break;
            }
            i += 1;
        }
        if i == (*p_tcp).m_nb_mcc_records {
            /* * element discarded **/
            return 1i32;
        }
        if (*l_mcc_record).m_nb_comps != p_image.numcomps {
            /* * do not support number of comps != image */
            return 1i32;
        }
        l_deco_array = (*l_mcc_record).m_decorrelation_array;
        if !l_deco_array.is_null() {
            l_data_size = (*l_deco_array)
                .m_element_type
                .size()
                .wrapping_mul(p_image.numcomps)
                .wrapping_mul(p_image.numcomps);
            if (*l_deco_array).m_data_size != l_data_size {
                return 0i32;
            }
            l_nb_elem = p_image.numcomps.wrapping_mul(p_image.numcomps);
            _l_mct_size = l_nb_elem.wrapping_mul(core::mem::size_of::<OPJ_FLOAT32>() as OPJ_UINT32);
            (*p_tcp).m_mct_decoding_matrix = alloc::vec![0f32; l_nb_elem as usize];
            (*l_deco_array).m_element_type.read_to_float(
                &(&(*l_deco_array).m_data)[..],
                &mut (&mut (*p_tcp).m_mct_decoding_matrix)[..l_nb_elem as usize],
            );
        }
        l_offset_array = (*l_mcc_record).m_offset_array;
        if !l_offset_array.is_null() {
            l_data_size = (*l_offset_array)
                .m_element_type
                .size()
                .wrapping_mul(p_image.numcomps);
            if (*l_offset_array).m_data_size != l_data_size {
                return 0i32;
            }
            l_nb_elem = p_image.numcomps;
            let mut l_offset_data_vec = alloc::vec![0u32; l_nb_elem as usize];
            l_offset_data = l_offset_data_vec.as_mut_ptr();
            (*l_offset_array).m_element_type.read_to_int32(
                &(&(*l_offset_array).m_data)[..],
                std::slice::from_raw_parts_mut(l_offset_data as *mut i32, l_nb_elem as usize),
            );
            l_tccp = (*p_tcp).tccps.as_mut_ptr();
            l_current_offset_data = l_offset_data;
            i = 0 as OPJ_UINT32;
            while i < p_image.numcomps {
                let fresh22 = l_current_offset_data;
                l_current_offset_data = l_current_offset_data.offset(1);
                (*l_tccp).m_dc_level_shift = *fresh22 as OPJ_INT32;
                l_tccp = l_tccp.offset(1);
                i += 1;
            }
        }
        1i32
    }
}
/* *
 * Writes the CBD marker (Component bit depth definition)
 *
 * @param       p_stream                                the stream to write data to.
 * @param       p_j2k                           J2K codec.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_write_cbd(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut l_cbd_size: OPJ_UINT32 = 0;
        let mut l_current_data = std::ptr::null_mut::<OPJ_BYTE>();
        let mut l_image = std::ptr::null_mut::<opj_image_t>();
        let mut l_comp = std::ptr::null_mut::<opj_image_comp_t>();
        /* preconditions */
        /* L_CBD */
        /* Component bit depth */
        l_image = p_j2k.private_image_ptr();
        l_cbd_size = (6u32).wrapping_add(p_j2k.private_image().numcomps);
        if l_cbd_size > p_j2k.encoder().m_header_tile_data_size {
            let enc = p_j2k.encoder();
            enc.m_header_tile_data.resize(l_cbd_size as usize, 0);
            enc.m_header_tile_data_size = l_cbd_size;
            if enc.m_header_tile_data.is_empty() && l_cbd_size != 0 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Not enough memory to write CBD marker\n",
                );
                return 0i32;
            }
        }
        l_current_data = p_j2k.encoder().m_header_tile_data.as_mut_ptr();
        opj_write_bytes(l_current_data, J2KMarker::CBD.as_u32(), 2 as OPJ_UINT32);
        l_current_data = l_current_data.offset(2);
        opj_write_bytes(
            l_current_data,
            l_cbd_size.wrapping_sub(2u32),
            2 as OPJ_UINT32,
        );
        l_current_data = l_current_data.offset(2);
        opj_write_bytes(l_current_data, (*l_image).numcomps, 2 as OPJ_UINT32);
        l_current_data = l_current_data.offset(2);
        l_comp = (*l_image).comps;
        i = 0 as OPJ_UINT32;
        while i < (*l_image).numcomps {
            opj_write_bytes(
                l_current_data,
                (*l_comp).sgnd << 7i32 | (*l_comp).prec.wrapping_sub(1u32),
                1 as OPJ_UINT32,
            );
            l_current_data = l_current_data.offset(1);
            l_comp = l_comp.offset(1);
            i += 1;
        }
        if opj_stream_write_data(
            p_stream,
            p_j2k.encoder().m_header_tile_data.as_ptr(),
            l_cbd_size as OPJ_SIZE_T,
            p_manager,
        ) != l_cbd_size as usize
        {
            return 0i32;
        }
        1i32
    }
}
/* *
 * Reads a CBD marker (Component bit depth definition)
 * @param       p_header_data   the data contained in the CBD box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the CBD marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a CBD marker (Component bit depth definition)
 * @param       p_header_data   the data contained in the CBD box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the CBD marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_cbd(
    mut p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut p_header_size: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    assert!(!p_header_data.is_null());
    let l_num_comp = p_j2k.private_image().numcomps;
    if p_header_size != l_num_comp.wrapping_add(2u32) {
        event_msg!(p_manager, EVT_ERROR, "Crror reading CBD marker\n",);
        return 0i32;
    }
    let buf = unsafe { std::slice::from_raw_parts(p_header_data, p_header_size as usize) };
    let mut off = 0usize;
    let l_nb_comp = opj_read_bytes_at(buf, &mut off, 2);
    if l_nb_comp != l_num_comp {
        event_msg!(p_manager, EVT_ERROR, "Crror reading CBD marker\n",);
        return 0i32;
    }
    // image.comps is still a raw pointer — unsafe required
    let l_comp_base = p_j2k.private_image().comps;
    for i in 0..l_num_comp {
        let l_comp_def = opj_read_bytes_at(buf, &mut off, 1);
        unsafe {
            let l_comp = &mut *l_comp_base.offset(i as isize);
            l_comp.sgnd = l_comp_def >> 7i32 & 1u32;
            l_comp.prec = (l_comp_def & 0x7fu32).wrapping_add(1u32);
            if l_comp.prec > 31u32 {
                event_msg!(p_manager, EVT_ERROR,
                          "Invalid values for comp = %d : prec=%u (should be between 1 and 38 according to the JPEG2000 norm. OpenJpeg only supports up to 31)\n", i,
                          l_comp.prec);
                return 0i32;
            }
        }
    }
    1i32
}
/* *
 * Reads a CAP marker (extended capabilities definition). Empty implementation.
 * Found in HTJ2K files
 *
 * @param       p_header_data   the data contained in the CAP box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the CAP marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a CAP marker (extended capabilities definition). Empty implementation.
 * Found in HTJ2K files.
 *
 * @param       p_header_data   the data contained in the CAP box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the CAP marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_cap(
    mut _p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut _p_header_size: OPJ_UINT32,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* preconditions */

    assert!(!p_header_data.is_null());
    1i32
}

/* *
 * Reads a CPF marker (corresponding profile). Empty implementation. Found in HTJ2K files
 * @param       p_header_data   the data contained in the CPF box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the CPF marker.
 * @param       p_manager               the user event manager.
*/
/* *
 * Reads a CPF marker (corresponding profile). Empty implementation. Found in HTJ2K files
 * @param       p_header_data   the data contained in the CPF box.
 * @param       p_j2k                   the jpeg2000 codec.
 * @param       p_header_size   the size of the data contained in the CPF marker.
 * @param       p_manager               the user event manager.
*/
pub(super) fn opj_j2k_read_cpf(
    mut _p_j2k: &mut opj_j2k,
    mut p_header_data: *mut OPJ_BYTE,
    mut _p_header_size: OPJ_UINT32,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* preconditions */

    assert!(!p_header_data.is_null());
    1i32
}
