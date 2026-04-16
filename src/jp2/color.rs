use super::*;
use byteorder::{BigEndian, ReadBytesExt};
use std::io::Write;

#[derive(Debug)]
enum ColrPayload {
    EnumCs {
        enumcs: u32,
        cielab_profile: Option<Vec<u8>>,
    },
    IccProfile(Vec<u8>),
    Unsupported,
}

#[derive(Debug)]
struct ColrBox {
    meth: u32,
    precedence: u32,
    approx: u32,
    payload: ColrPayload,
}

fn parse_colr(mut buf: &[u8]) -> Jp2Result<ColrBox> {
    let total_size = buf.len();
    if buf.len() < 3 {
        return Err(Jp2Error::InvalidBox("Bad COLR header box (bad size)"));
    }
    let meth = buf.read_u8().map_err(|_| Jp2Error::Truncated("COLR meth"))? as u32;
    let precedence = buf.read_u8().map_err(|_| Jp2Error::Truncated("COLR precedence"))? as u32;
    let approx = buf.read_u8().map_err(|_| Jp2Error::Truncated("COLR approx"))? as u32;

    let payload = if meth == 1 {
        if buf.len() < 4 {
            return Err(Jp2Error::InvalidField(format!(
                "Bad COLR header box (bad size: {})",
                total_size
            )));
        }
        let enumcs = buf
            .read_u32::<BigEndian>()
            .map_err(|_| Jp2Error::Truncated("COLR enumCS"))?;

        let cielab_profile = if enumcs == 14 {
            let mut rl = 0u32;
            let mut ol = 0u32;
            let mut ra = 0u32;
            let mut oa = 0u32;
            let mut rb = 0u32;
            let mut ob = 0u32;
            let mut il = 0x443530u32;
            let mut icc_profile = Vec::with_capacity(9 * core::mem::size_of::<OPJ_UINT32>());
            icc_profile.write_all(&14u32.to_ne_bytes()).unwrap();
            if buf.len() == 28 {
                rl = buf
                    .read_u32::<BigEndian>()
                    .map_err(|_| Jp2Error::Truncated("CIELab rl"))?;
                ol = buf
                    .read_u32::<BigEndian>()
                    .map_err(|_| Jp2Error::Truncated("CIELab ol"))?;
                ra = buf
                    .read_u32::<BigEndian>()
                    .map_err(|_| Jp2Error::Truncated("CIELab ra"))?;
                oa = buf
                    .read_u32::<BigEndian>()
                    .map_err(|_| Jp2Error::Truncated("CIELab oa"))?;
                rb = buf
                    .read_u32::<BigEndian>()
                    .map_err(|_| Jp2Error::Truncated("CIELab rb"))?;
                ob = buf
                    .read_u32::<BigEndian>()
                    .map_err(|_| Jp2Error::Truncated("CIELab ob"))?;
                il = buf
                    .read_u32::<BigEndian>()
                    .map_err(|_| Jp2Error::Truncated("CIELab il"))?;
                icc_profile.write_all(&0u32.to_ne_bytes()).unwrap();
            } else if !buf.is_empty() {
                icc_profile.write_all(&0x44454600u32.to_ne_bytes()).unwrap();
            }
            icc_profile.write_all(&rl.to_ne_bytes()).unwrap();
            icc_profile.write_all(&ol.to_ne_bytes()).unwrap();
            icc_profile.write_all(&ra.to_ne_bytes()).unwrap();
            icc_profile.write_all(&oa.to_ne_bytes()).unwrap();
            icc_profile.write_all(&rb.to_ne_bytes()).unwrap();
            icc_profile.write_all(&ob.to_ne_bytes()).unwrap();
            icc_profile.write_all(&il.to_ne_bytes()).unwrap();
            Some(icc_profile)
        } else {
            None
        };
        ColrPayload::EnumCs {
            enumcs,
            cielab_profile,
        }
    } else if meth == 2 {
        ColrPayload::IccProfile(Vec::from(buf))
    } else {
        ColrPayload::Unsupported
    };

    Ok(ColrBox {
        meth,
        precedence,
        approx,
        payload,
    })
}

fn apply_colr(jp2: &mut opj_jp2, colr: ColrBox) {
    jp2.meth = colr.meth;
    jp2.precedence = colr.precedence;
    jp2.approx = colr.approx;
    match colr.payload {
        ColrPayload::EnumCs {
            enumcs,
            cielab_profile,
        } => {
            jp2.enumcs = enumcs;
            if let Some(profile) = cielab_profile {
                jp2.color.set_cielab_profile(profile);
            }
            jp2.color.jp2_has_colr = 1 as OPJ_BYTE;
        }
        ColrPayload::IccProfile(icc) => {
            jp2.color.set_icc_profile(icc);
            jp2.color.jp2_has_colr = 1 as OPJ_BYTE;
        }
        ColrPayload::Unsupported => {}
    }
}

pub(super) fn opj_jp2_read_colr(
    jp2: &mut opj_jp2,
    buf: &[u8],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let total_size = buf.len() as u32;
    if jp2.color.jp2_has_colr != 0 {
        event_msg!(p_manager, EVT_INFO,
                      "A conforming JP2 reader shall ignore all Colour Specification boxes after the first, so we ignore this one.\n");
        return 1;
    }
    let colr = match parse_colr(buf) {
        Ok(v) => v,
        Err(e) => {
            let msg = e.to_string();
            event_msg!(p_manager, EVT_ERROR, "%s\n", msg.as_str());
            return 0;
        }
    };
    // Emit warnings for non-fatal size issues
    if let ColrPayload::EnumCs { enumcs, .. } = &colr.payload {
        // After meth(1)+prec(1)+approx(1)+enumcs(4) = 7 bytes, remaining is total_size - 7
        let remaining = total_size.saturating_sub(7);
        if remaining > 0 && *enumcs != 14 {
            event_msg!(
                p_manager,
                EVT_WARNING,
                "Bad COLR header box (bad size: %d)\n",
                total_size,
            );
        }
        if *enumcs == 14 && remaining != 28 && remaining != 0 {
            event_msg!(
                p_manager,
                EVT_WARNING,
                "Bad COLR header box (CIELab, bad size: %d)\n",
                total_size,
            );
        }
    }
    if colr.meth > 2 {
        event_msg!(p_manager, EVT_INFO,
                      "COLR BOX meth value is not a regular value (%d), so we will ignore the entire Colour Specification box. \n", colr.meth);
    }
    apply_colr(jp2, colr);
    1
}

/* *
 * Writes the Channel Definition box.
 *
 */
pub(super) fn opj_jp2_write_cdef(mut jp2: &mut opj_jp2, buf: &mut Vec<u8>) -> bool {
    let info = if let Some(cdef) = &jp2.color.jp2_cdef {
        &cdef.info
    } else {
        return false;
    };
    let len = info.len() as u32;
    assert!(info.len() > 0);
    let mut header = Jp2BoxHeader::new(Jp2BoxType::CDEF);
    header.length += 2 + (len * 6);
    header.write(buf);
    buf.write_u16::<BigEndian>(len as u16).unwrap();
    for info in info {
        buf.write_u16::<BigEndian>(info.cn as u16).unwrap();
        buf.write_u16::<BigEndian>(info.typ as u16).unwrap();
        buf.write_u16::<BigEndian>(info.asoc as u16).unwrap();
    }
    true
}

/* *
 * Writes the Colour Specification box.
 *
*/
pub(super) fn opj_jp2_write_colr(mut jp2: &mut opj_jp2, buf: &mut Vec<u8>) -> bool {
    let meth = jp2.meth as u8;
    let mut header = Jp2BoxHeader::new(Jp2BoxType::COLR);
    header.length += 3;
    /* Meth value is restricted to 1 or 2 (Table I.9 of part 1) */
    assert!(meth == 1 || meth == 2);
    header.length += match meth {
        1 => 4,
        2 => {
            let len = jp2.color.icc_profile_len();
            assert!(len != 0);
            len as u32
        }
        _ => return false,
    };
    header.write(buf);
    buf.push(meth as u8);
    buf.push(jp2.precedence as u8);
    buf.push(jp2.approx as u8);
    match meth {
        1 => {
            /* EnumCS */
            buf.write_u32::<BigEndian>(jp2.enumcs as u32).unwrap();
            // TODO: Support CIELab? (enumcs == 14).
        }
        2 => {
            /* ICC profile */
            if let Some(icc_profile) = &jp2.color.icc_profile {
                buf.extend_from_slice(icc_profile.as_slice());
            } else {
                log::error!("Missing ICC profile");
            }
        }
        _ => return false,
    }
    true
}

fn opj_jp2_check_color(
    image: &mut opj_image_t,
    color: &mut opj_jp2_color,
    p_manager: &mut opj_event_mgr,
) -> Jp2Result<()> {
    /* testcase 4149.pdf.SIGSEGV.cf7.3501 */
    if let Some(cdef) = &color.jp2_cdef {
        /* FIXME image->numcomps == jp2->numcomps before color is applied ??? */
        let mut nr_channels = image.numcomps;
        /* cdef applies to cmap channels if any */
        if let Some(pclr) = &color.jp2_pclr {
            if !pclr.cmap.is_empty() {
                nr_channels = pclr.nr_channels as u32
            }
        }
        for info in &cdef.info {
            if info.cn as u32 >= nr_channels {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Invalid component index %d (>= %d).\n",
                    info.cn as i32,
                    nr_channels,
                );
                return Err(Jp2Error::InvalidField(format!(
                    "Invalid component index {} (>= {})",
                    info.cn, nr_channels
                )));
            }
            if info.asoc != 65535 && info.asoc > 0 && (info.asoc - 1) as u32 >= nr_channels {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Invalid component index %d (>= %d).\n",
                    info.asoc as core::ffi::c_int - 1i32,
                    nr_channels,
                );
                return Err(Jp2Error::InvalidField(format!(
                    "Invalid component index {} (>= {})",
                    info.asoc - 1,
                    nr_channels
                )));
            }
        }
        /* issue 397 */
        /* ISO 15444-1 states that if cdef is present, it shall contain a complete list of channel definitions. */
        for chan in 1..nr_channels {
            let has = cdef
                .info
                .iter()
                .position(|&x| x.cn as u32 == chan)
                .is_some();
            if !has {
                event_msg!(p_manager, EVT_ERROR, "Incomplete channel definitions.\n",);
                return Err(Jp2Error::InvalidBox("Incomplete channel definitions"));
            }
        }
    }
    /* testcases 451.pdf.SIGSEGV.f4c.3723, 451.pdf.SIGSEGV.5b5.3723 and
    66ea31acbb0f23a2bbc91f64d69a03f5_signal_sigsegv_13937c0_7030_5725.pdf */
    if let Some(pclr) = &mut color.jp2_pclr {
        let nr_channels = pclr.nr_channels as usize;
        if pclr.cmap.len() == nr_channels {
            let mut is_sane = true;
            /* verify that all original components match an existing one */
            for cmap in &pclr.cmap {
                if cmap.cmp as u32 >= image.numcomps {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Invalid component index %d (>= %d).\n",
                        cmap.cmp as core::ffi::c_int,
                        image.numcomps,
                    );
                    is_sane = false
                }
            }
            let mut pcol_usage = BTreeSet::new();
            /* verify that no component is targeted more than once */
            for i in 0..nr_channels {
                let cmap = pclr.cmap[i];
                let mut mtyp = cmap.mtyp;
                let mut pcol = cmap.pcol;
                /* See ISO 15444-1 Table I.14 – MTYPi field values */
                if mtyp != 0 && mtyp != 1 {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Invalid value for cmap[%d].mtyp = %d.\n",
                        i as core::ffi::c_int,
                        mtyp as core::ffi::c_int,
                    );
                    is_sane = false
                } else if pcol as usize >= nr_channels {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Invalid component/palette index for direct mapping %d.\n",
                        pcol as core::ffi::c_int,
                    );
                    is_sane = false
                } else if pcol_usage.contains(&pcol) && mtyp == 1 {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Component %d is mapped twice.\n",
                        pcol as core::ffi::c_int,
                    );
                    is_sane = false
                } else if mtyp == 0 && pcol != 0 {
                    /* I.5.3.5 PCOL: If the value of the MTYP field for this channel is 0, then
                     * the value of this field shall be 0. */
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Direct use at #%d however pcol=%d.\n",
                        i as core::ffi::c_int,
                        pcol as core::ffi::c_int,
                    );
                    is_sane = false
                } else if mtyp == 1 && pcol as usize != i {
                    /* OpenJPEG implementation limitation. See assert(i == pcol); */
                    /* in opj_jp2_apply_pclr() */
                    event_msg!(p_manager, EVT_ERROR,
                              "Implementation limitation: for palette mapping, pcol[%d] should be equal to %d, but is equal to %d.\n",
                              i as core::ffi::c_int, i as core::ffi::c_int,
                              pcol as core::ffi::c_int);
                    is_sane = false
                } else {
                    pcol_usage.insert(pcol);
                }
            }
            /* verify that all components are targeted at least once */
            for i in 0..nr_channels {
                let cmap = pclr.cmap[i];
                if !pcol_usage.contains(&(i as u8)) && cmap.mtyp != 0 {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Component %d doesn\'t have a mapping.\n",
                        i as core::ffi::c_int,
                    );
                    is_sane = false
                }
            }
            /* Issue 235/447 weird cmap */
            if is_sane && image.numcomps == 1 {
                for i in 0..nr_channels {
                    if !pcol_usage.contains(&(i as u8)) {
                        is_sane = false;
                        event_msg!(
                            p_manager,
                            EVT_WARNING,
                            "Component mapping seems wrong. Trying to correct.\n",
                        );
                        break;
                    }
                }
                if !is_sane {
                    is_sane = true;
                    for i in 0..nr_channels {
                        let cmap = &mut pclr.cmap[i];
                        cmap.mtyp = 1 as OPJ_BYTE;
                        cmap.pcol = i as OPJ_BYTE;
                    }
                }
            }
            if !is_sane {
                return Err(Jp2Error::InvalidBox("Invalid color mapping"));
            }
        }
    }
    Ok(())
}

/* *
Apply collected palette data
@param image Image.
@param color Collector for profile, cdef and pclr data.
@param p_manager the user event manager.
@return true in case of success
*/
fn opj_jp2_apply_pclr(
    image: &mut opj_image_t,
    pclr: &opj_jp2_pclr,
    p_manager: &mut opj_event_mgr,
) -> Jp2Result<()> {
    let nr_channels = pclr.nr_channels as usize;
    let comps = if let Some(comps) = image.comps() {
        comps
    } else {
        event_msg!(p_manager, EVT_ERROR, "No components in image.\n",);
        return Err(Jp2Error::InvalidBox("No components in image"));
    };
    for (i, cmap) in pclr.cmap.iter().enumerate() {
        if comps[cmap.cmp as usize].data.is_null() {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "image->comps[%d].data == NULL in opj_jp2_apply_pclr().\n",
                i as core::ffi::c_int,
            );
            return Err(Jp2Error::InvalidBox("Null component data in apply_pclr"));
        }
        if cmap.mtyp != 0 && i != cmap.pcol as usize {
            event_msg!(p_manager, EVT_ERROR, "Invalid cmap: pcol != i.\n",);
            return Err(Jp2Error::InvalidBox("Invalid cmap: pcol != i"));
        }
    }

    // Take the components out of the image.
    let old = image.take_comps();
    let old_comps = old.comps().expect("Just taken");

    // Allocate new components.
    if !image.alloc_comps(nr_channels as u32) {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Memory allocation failure in opj_jp2_apply_pclr().\n",
        );
        return Err(Jp2Error::StreamError("Memory allocation failure in apply_pclr"));
    }
    let new_comps = image.comps_mut().expect("Just allocated");

    let top_k = pclr.nr_entries as i32 - 1;
    for ((cmap, channel), new_comp) in pclr
        .cmap
        .iter()
        .zip(&pclr.channel)
        .zip(new_comps.iter_mut())
    {
        let old_comp = &old_comps[cmap.cmp as usize];

        // Palette mapping:
        *new_comp = old_comp.clone();
        new_comp.prec = channel.size as OPJ_UINT32;
        new_comp.sgnd = channel.sign as OPJ_UINT32;

        // Palette mapping:
        let src = old_comp.data().expect("Source data shouldn't be null"); // verified above
        let dst = new_comp
            .data_mut()
            .expect("Destination data shouldn't be null");
        let max = dst.len();

        // Direct use:
        if cmap.mtyp == 0 {
            dst.copy_from_slice(&src[..max]);
        } else {
            let pcol = cmap.pcol as u16;
            for (dst, src) in dst.iter_mut().zip(src.iter().take(max)) {
                // The index
                let mut k = *src as i32;
                if k < 0 {
                    k = 0
                } else if k > top_k {
                    k = top_k
                }
                // The colour
                *dst = pclr.entries[(k * nr_channels as i32 + pcol as i32) as usize] as i32;
            }
        }
    }
    Ok(())
}

/* *
 * Collect palette data
 *
 * @param jp2 JP2 handle
 * @param p_pclr_header_data    FIXME DOC
 * @param p_pclr_header_size    FIXME DOC
 * @param p_manager
 *
 * @return Returns true if successful, returns false otherwise
*/
fn parse_pclr(mut buf: &[u8]) -> Jp2Result<opj_jp2_pclr> {
    if buf.len() < 3 {
        return Err(Jp2Error::InvalidBox("PCLR box too short"));
    }
    let nr_entries = buf
        .read_u16::<BigEndian>()
        .map_err(|_| Jp2Error::Truncated("PCLR nr_entries"))? as u16;
    if nr_entries == 0 || nr_entries > 1024 {
        return Err(Jp2Error::InvalidField(format!(
            "Invalid PCLR box. Reports {} entries",
            nr_entries
        )));
    }
    let nr_channels = buf
        .read_u8()
        .map_err(|_| Jp2Error::Truncated("PCLR nr_channels"))?;
    if nr_channels == 0 {
        return Err(Jp2Error::InvalidBox(
            "Invalid PCLR box. Reports 0 palette columns",
        ));
    }
    if buf.len() < nr_channels as usize {
        return Err(Jp2Error::Truncated("PCLR channel descriptors"));
    }
    let mut channel = Vec::with_capacity(nr_channels as usize);
    for _ in 0..nr_channels {
        let value = buf
            .read_u8()
            .map_err(|_| Jp2Error::Truncated("PCLR channel"))?;
        let size = (value & 0x7f) + 1;
        let sign = if value & 0x80 != 0 { 1 } else { 0 } as u8;
        channel.push(Jp2ChannelSign { size, sign });
    }
    let mut entries = Vec::with_capacity((nr_entries as usize) * (nr_channels as usize));
    for _ in 0..nr_entries {
        for ch in &channel {
            let size = ch.size;
            let mut bytes_to_read = (size as usize + 7) >> 3;
            if bytes_to_read > core::mem::size_of::<u32>() {
                bytes_to_read = core::mem::size_of::<u32>()
            }
            let value = buf
                .read_uint::<BigEndian>(bytes_to_read)
                .map_err(|_| Jp2Error::Truncated("PCLR entry"))?;
            entries.push(value as u32);
        }
    }
    Ok(opj_jp2_pclr {
        channel,
        entries,
        nr_entries,
        nr_channels,
        cmap: Default::default(),
    })
}

pub(super) fn opj_jp2_read_pclr(
    jp2: &mut opj_jp2,
    buf: &[u8],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if jp2.color.jp2_pclr.is_some() {
        return 0;
    }
    let pclr = match parse_pclr(buf) {
        Ok(v) => v,
        Err(e) => {
            let msg = e.to_string();
            event_msg!(p_manager, EVT_ERROR, "%s\n", msg.as_str());
            return 0;
        }
    };
    jp2.color.jp2_pclr = Some(pclr);
    1
}

/* *
 * Collect component mapping data
 *
 * @param jp2                 JP2 handle
 * @param p_cmap_header_data  FIXME DOC
 * @param p_cmap_header_size  FIXME DOC
 * @param p_manager           FIXME DOC
 *
 * @return Returns true if successful, returns false otherwise
*/
fn parse_cmap(mut buf: &[u8], nr_channels: usize) -> Jp2Result<Vec<opj_jp2_cmap_comp>> {
    if buf.len() < nr_channels * 4 {
        return Err(Jp2Error::InvalidBox("Insufficient data for CMAP box"));
    }
    let mut cmap = Vec::with_capacity(nr_channels);
    for _ in 0..nr_channels {
        let cmp = buf
            .read_u16::<BigEndian>()
            .map_err(|_| Jp2Error::Truncated("CMAP cmp"))?;
        let mtyp = buf
            .read_u8()
            .map_err(|_| Jp2Error::Truncated("CMAP mtyp"))?;
        let pcol = buf
            .read_u8()
            .map_err(|_| Jp2Error::Truncated("CMAP pcol"))?;
        cmap.push(opj_jp2_cmap_comp { cmp, mtyp, pcol });
    }
    Ok(cmap)
}

pub(super) fn opj_jp2_read_cmap(
    jp2: &mut opj_jp2,
    buf: &[u8],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let pclr = if let Some(pclr) = &mut jp2.color.jp2_pclr {
        pclr
    } else {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Need to read a PCLR box before the CMAP box.\n",
        );
        return 0;
    };
    if !pclr.cmap.is_empty() {
        event_msg!(p_manager, EVT_ERROR, "Only one CMAP box is allowed.\n",);
        return 0;
    }
    let nr_channels = pclr.nr_channels as usize;
    let cmap = match parse_cmap(buf, nr_channels) {
        Ok(v) => v,
        Err(e) => {
            let msg = e.to_string();
            event_msg!(p_manager, EVT_ERROR, "%s\n", msg.as_str());
            return 0;
        }
    };
    pclr.cmap = cmap;
    1
}

fn opj_jp2_apply_cdef(
    image: &mut opj_image_t,
    color: &mut opj_jp2_color,
    manager: &mut opj_event_mgr,
) {
    let cdef = if let Some(cdef) = &mut color.jp2_cdef {
        cdef
    } else {
        return;
    };
    let n = cdef.info.len();
    let comps = if let Some(comps) = image.comps_mut() {
        comps
    } else {
        return;
    };
    let numcomps = comps.len() as u32;
    for i in 0..n {
        let info = cdef.info[i];
        /* WATCH: acn = asoc - 1 ! */
        let asoc = info.asoc;
        let cn = info.cn;
        if cn as u32 >= numcomps {
            event_msg!(
                manager,
                EVT_WARNING,
                "opj_jp2_apply_cdef: cn=%d, numcomps=%d\n",
                cn as core::ffi::c_int,
                numcomps,
            );
        } else if asoc as core::ffi::c_int == 0i32 || asoc as core::ffi::c_int == 65535i32 {
            comps[cn as usize].alpha = info.typ
        } else {
            let acn = asoc - 1;
            if acn as u32 >= numcomps {
                event_msg!(
                    manager,
                    EVT_WARNING,
                    "opj_jp2_apply_cdef: acn=%d, numcomps=%d\n",
                    acn as core::ffi::c_int,
                    numcomps,
                );
            } else {
                if cn != acn && info.typ == 0 {
                    comps.swap(cn as usize, acn as usize);
                    for j in i..n {
                        let info = &mut cdef.info[j];
                        if info.cn == cn {
                            info.cn = acn
                        } else if info.cn == acn {
                            info.cn = cn
                        }
                    }
                }
                comps[cn as usize].alpha = info.typ;
            }
        }
    }
    cdef.info.clear();
    color.jp2_cdef = None;
}

fn parse_cdef(mut buf: &[u8]) -> Jp2Result<Vec<opj_jp2_cdef_info>> {
    if buf.len() < 2 {
        return Err(Jp2Error::InvalidBox("Insufficient data for CDEF box"));
    }
    let n = buf
        .read_u16::<BigEndian>()
        .map_err(|_| Jp2Error::Truncated("CDEF count"))? as usize;
    if n == 0 {
        return Err(Jp2Error::InvalidBox(
            "Number of channel description is equal to zero in CDEF box",
        ));
    }
    if buf.len() < n * 6 {
        return Err(Jp2Error::InvalidBox("Insufficient data for CDEF box"));
    }
    let mut info = Vec::with_capacity(n);
    for _ in 0..n {
        let cn = buf
            .read_u16::<BigEndian>()
            .map_err(|_| Jp2Error::Truncated("CDEF cn"))?;
        let typ = buf
            .read_u16::<BigEndian>()
            .map_err(|_| Jp2Error::Truncated("CDEF typ"))?;
        let asoc = buf
            .read_u16::<BigEndian>()
            .map_err(|_| Jp2Error::Truncated("CDEF asoc"))?;
        info.push(opj_jp2_cdef_info { cn, typ, asoc });
    }
    Ok(info)
}

pub(super) fn opj_jp2_read_cdef(
    jp2: &mut opj_jp2,
    buf: &[u8],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if jp2.color.jp2_cdef.is_some() {
        return 0;
    }
    let info = match parse_cdef(buf) {
        Ok(v) => v,
        Err(e) => {
            let msg = e.to_string();
            event_msg!(p_manager, EVT_ERROR, "%s\n", msg.as_str());
            return 0;
        }
    };
    jp2.color.jp2_cdef = Some(opj_jp2_cdef { info });
    1
}

pub(crate) fn opj_jp2_apply_color_postprocessing(
    jp2: &mut opj_jp2,
    p_image: &mut opj_image,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let bypass_color = match &mut jp2.j2k.m_specific_param {
        J2kSpecificParam::Decoder(d) => d.m_numcomps_to_decode != 0,
        J2kSpecificParam::Encoder(_) => false,
    };
    if bypass_color {
        return 1;
    }
    if jp2.ignore_pclr_cmap_cdef == 0 {
        if let Err(_e) = opj_jp2_check_color(p_image, &mut jp2.color, p_manager) {
            return 0;
        }

        if let Some(pclr) = &jp2.color.jp2_pclr {
            if pclr.cmap.is_empty() {
                jp2.color.jp2_pclr = None;
            } else if let Err(_e) = opj_jp2_apply_pclr(p_image, pclr, p_manager) {
                return 0;
            }
        }
        if jp2.color.jp2_cdef.is_some() {
            opj_jp2_apply_cdef(p_image, &mut jp2.color, p_manager);
        }
    }
    1
}
