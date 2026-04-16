use byteorder::{BigEndian, WriteBytesExt};

use super::*;

fn write_jp2h_impl(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
) -> Jp2Result<()> {
    let mut writers = Vec::with_capacity(4);
    let mut jp2h = Jp2BoxHeader::new(Jp2BoxType::JP2H);

    writers.push(HeaderWriter::new(header::opj_jp2_write_ihdr));
    if jp2.bpc == 255u32 {
        writers.push(HeaderWriter::new(header::opj_jp2_write_bpcc));
    }
    writers.push(HeaderWriter::new(color::opj_jp2_write_colr));
    if jp2.color.jp2_cdef.is_some() {
        writers.push(HeaderWriter::new(color::opj_jp2_write_cdef));
    }
    for writer in &mut writers {
        let size = writer
            .run(jp2)
            .ok_or(Jp2Error::StreamError("not enough memory to hold JP2 Header data"))?;
        jp2h.length += size;
    }
    if !jp2h.write(stream) {
        return Err(Jp2Error::StreamError("error writing JP2 Header box header"));
    }
    for writer in &writers {
        if !writer.write(stream) {
            return Err(Jp2Error::StreamError("error writing JP2 Header box"));
        }
    }
    Ok(())
}

/* *
 * Writes the Jpeg2000 file Header box - JP2 Header box (warning, this is a super box).
 */
pub(super) fn opj_jp2_write_jp2h(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    match write_jp2h_impl(jp2, stream) {
        Ok(()) => 1i32,
        Err(e) => {
            event_msg!(p_manager, EVT_ERROR, "%s\n", e.to_string());
            0i32
        }
    }
}

fn write_ftyp_impl(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
) -> Jp2Result<()> {
    let mut header = Jp2BoxHeader::new(Jp2BoxType::FTYP);
    header.length += 8 + (4 * jp2.cl.len() as u32);
    let mut buf = Vec::with_capacity(header.length as usize);
    header.write(&mut buf);

    buf.write_u32::<BigEndian>(jp2.brand).unwrap();
    buf.write_u32::<BigEndian>(jp2.minversion).unwrap();
    for cl in &jp2.cl {
        buf.write_u32::<BigEndian>(*cl).unwrap();
    }
    stream
        .write_all(buf.as_slice())
        .map_err(|_| Jp2Error::StreamError("error writing ftyp data"))?;
    Ok(())
}

/* *
 * Writes a FTYP box - File type box
 */
pub(super) fn opj_jp2_write_ftyp(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    match write_ftyp_impl(jp2, stream) {
        Ok(()) => 1i32,
        Err(e) => {
            event_msg!(p_manager, EVT_ERROR, "%s\n", e.to_string());
            0i32
        }
    }
}

fn write_jp2c_impl(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> Jp2Result<()> {
    if opj_stream_has_seek(stream) == 0 {
        return Err(Jp2Error::StreamError("stream doesn't support seeking"));
    }
    let j2k_codestream_exit = opj_stream_tell(stream);
    let mut header = Jp2BoxHeader::new(Jp2BoxType::JP2C);
    header.length = (j2k_codestream_exit - jp2.j2k_codestream_offset) as u32;
    if opj_stream_seek(stream, jp2.j2k_codestream_offset, p_manager) == 0 {
        return Err(Jp2Error::StreamError("failed to seek in stream"));
    }
    if !header.write(stream) {
        return Err(Jp2Error::StreamError("error writing jp2c header"));
    }
    if opj_stream_seek(stream, j2k_codestream_exit, p_manager) == 0 {
        return Err(Jp2Error::StreamError("failed to seek in stream"));
    }
    Ok(())
}

/* *
 * Writes the Jpeg2000 codestream Header box - JP2C Header box.
*/
pub(super) fn opj_jp2_write_jp2c(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    match write_jp2c_impl(jp2, stream, p_manager) {
        Ok(()) => 1i32,
        Err(e) => {
            event_msg!(p_manager, EVT_ERROR, "%s\n", e.to_string());
            0i32
        }
    }
}

fn write_jp_impl(
    stream: &mut Stream,
) -> Jp2Result<()> {
    let mut tmp_buf = [0u8; 12];
    let mut buf = &mut tmp_buf[..];
    let mut header = Jp2BoxHeader::new(Jp2BoxType::JP);
    header.length += 4;
    header.write(&mut buf);
    buf.write_u32::<BigEndian>(0xd0a870a).unwrap();

    stream
        .write_all(&tmp_buf)
        .map_err(|_| Jp2Error::StreamError("error writing jp signature box"))?;
    Ok(())
}

/* *
 * Writes a jpeg2000 file signature box.
 */
pub(super) fn opj_jp2_write_jp(
    _jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    match write_jp_impl(stream) {
        Ok(()) => 1i32,
        Err(e) => {
            event_msg!(p_manager, EVT_ERROR, "%s\n", e.to_string());
            0i32
        }
    }
}
