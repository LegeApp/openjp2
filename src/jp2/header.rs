use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};

use super::*;

#[derive(Debug, Clone, Copy)]
struct IhdrBox {
    h: u32,
    w: u32,
    numcomps: u16,
    bpc: u8,
    c: u8,
    unkc: u8,
    ipr: u8,
}

fn parse_ihdr(mut buf: &[u8]) -> Jp2Result<IhdrBox> {
    if buf.len() != 14 {
        return Err(Jp2Error::InvalidBox("Bad image header box (bad size)"));
    }
    let h = buf
        .read_u32::<BigEndian>()
        .map_err(|_| Jp2Error::Truncated("IHDR height"))?;
    let w = buf
        .read_u32::<BigEndian>()
        .map_err(|_| Jp2Error::Truncated("IHDR width"))?;
    let numcomps = buf
        .read_u16::<BigEndian>()
        .map_err(|_| Jp2Error::Truncated("IHDR component count"))?;
    let bpc = buf.read_u8().map_err(|_| Jp2Error::Truncated("IHDR bpc"))?;
    let c = buf
        .read_u8()
        .map_err(|_| Jp2Error::Truncated("IHDR compression type"))?;
    let unkc = buf
        .read_u8()
        .map_err(|_| Jp2Error::Truncated("IHDR unkC"))?;
    let ipr = buf
        .read_u8()
        .map_err(|_| Jp2Error::Truncated("IHDR ipr"))?;
    Ok(IhdrBox {
        h,
        w,
        numcomps,
        bpc,
        c,
        unkc,
        ipr,
    })
}

fn apply_ihdr(jp2: &mut opj_jp2, ihdr: IhdrBox) -> Jp2Result<()> {
    if ihdr.h < 1 || ihdr.w < 1 || ihdr.numcomps < 1 {
        return Err(Jp2Error::InvalidField(format!(
            "Wrong values for: w({}) h({}) numcomps({}) (ihdr)",
            ihdr.w, ihdr.h, ihdr.numcomps
        )));
    }
    if ihdr.numcomps - 1 >= 16384 {
        return Err(Jp2Error::InvalidBox("Invalid number of components (ihdr)"));
    }

    jp2.h = ihdr.h;
    jp2.w = ihdr.w;
    jp2.comps = Vec::with_capacity(ihdr.numcomps as usize);
    jp2.comps
        .resize(ihdr.numcomps as usize, opj_jp2_comps::default());
    jp2.bpc = ihdr.bpc as u32;
    jp2.C = ihdr.c as u32;
    jp2.UnkC = ihdr.unkc as u32;
    jp2.IPR = ihdr.ipr as u32;
    jp2.j2k.m_cp.allow_different_bit_depth_sign = jp2.bpc == 255;
    jp2.j2k.ihdr_w = jp2.w;
    jp2.j2k.ihdr_h = jp2.h;
    jp2.has_ihdr = 1 as OPJ_BYTE;

    Ok(())
}

pub(super) fn opj_jp2_read_ihdr(
    jp2: &mut opj_jp2,
    buf: &[u8],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if !jp2.comps.is_empty() {
        event_msg!(
            p_manager,
            EVT_WARNING,
            "Ignoring ihdr box. First ihdr box already read\n",
        );
        return 1;
    }
    let ihdr = match parse_ihdr(buf) {
        Ok(v) => v,
        Err(Jp2Error::InvalidBox(msg)) => {
            event_msg!(p_manager, EVT_ERROR, "{}\n", msg);
            return 0;
        }
        Err(e) => {
            let msg = e.to_string();
            event_msg!(p_manager, EVT_ERROR, "%s\n", msg.as_str());
            return 0;
        }
    };
    if let Err(e) = apply_ihdr(jp2, ihdr) {
        let msg = e.to_string();
        event_msg!(p_manager, EVT_ERROR, "%s\n", msg.as_str());
        return 0;
    }

    if jp2.C != 7 {
        event_msg!(
            p_manager,
            EVT_INFO,
            "JP2 IHDR box: compression type indicate that the file is not a conforming JP2 file (%d) \n",
            jp2.C
        );
    }
    1
}

pub(super) fn opj_jp2_write_ihdr(jp2: &mut opj_jp2, buf: &mut Vec<u8>) -> bool {
    let mut header = Jp2BoxHeader::new(Jp2BoxType::IHDR);
    header.length += 14;
    header.write(buf);
    buf.write_u32::<BigEndian>(jp2.h).unwrap();
    buf.write_u32::<BigEndian>(jp2.w).unwrap();
    buf.write_u16::<BigEndian>(jp2.comps.len() as u16).unwrap();
    buf.push(jp2.bpc as u8);
    buf.push(jp2.C as u8);
    buf.push(jp2.UnkC as u8);
    buf.push(jp2.IPR as u8);
    true
}

pub(super) fn opj_jp2_write_bpcc(jp2: &mut opj_jp2, buf: &mut Vec<u8>) -> bool {
    let mut header = Jp2BoxHeader::new(Jp2BoxType::BPCC);
    header.length += jp2.comps.len() as u32;
    header.write(buf);
    for comp in &jp2.comps {
        buf.push(comp.bpcc as u8);
    }
    true
}

fn parse_bpcc(mut buf: &[u8], num_comps: usize) -> Jp2Result<Vec<u32>> {
    if buf.len() != num_comps {
        return Err(Jp2Error::InvalidBox("Bad BPCC header box (bad size)"));
    }
    let mut bpcc = Vec::with_capacity(num_comps);
    for _ in 0..num_comps {
        let val = buf
            .read_u8()
            .map_err(|_| Jp2Error::Truncated("BPCC component"))? as u32;
        bpcc.push(val);
    }
    Ok(bpcc)
}

pub(super) fn opj_jp2_read_bpcc(
    jp2: &mut opj_jp2,
    buf: &[u8],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if jp2.bpc != 255 {
        event_msg!(p_manager, EVT_WARNING,
                      "A BPCC header box is available although BPC given by the IHDR box (%d) indicate components bit depth is constant\n", jp2.bpc);
    }
    let bpcc = match parse_bpcc(buf, jp2.comps.len()) {
        Ok(v) => v,
        Err(e) => {
            let msg = e.to_string();
            event_msg!(p_manager, EVT_ERROR, "%s\n", msg.as_str());
            return 0;
        }
    };
    for (comp, val) in jp2.comps.iter_mut().zip(bpcc) {
        comp.bpcc = val;
    }
    1
}
