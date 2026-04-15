use byteorder::{BigEndian, WriteBytesExt};

use super::*;

/* *
 * Writes the Jpeg2000 file Header box - JP2 Header box (warning, this is a super box).
 */
pub(super) fn opj_jp2_write_jp2h(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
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
        match writer.run(jp2) {
            Some(size) => {
                jp2h.length += size;
            }
            None => {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Not enough memory to hold JP2 Header data\n",
                );
                return 0i32;
            }
        }
    }
    if !jp2h.write(stream) {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Stream error while writing JP2 Header box\n",
        );
        return 0;
    }
    for writer in &writers {
        if !writer.write(stream) {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Stream error while writing JP2 Header box\n",
            );
            return 0i32;
        }
    }
    1
}

/* *
 * Writes a FTYP box - File type box
 */
pub(super) fn opj_jp2_write_ftyp(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut header = Jp2BoxHeader::new(Jp2BoxType::FTYP);
    header.length += 8 + (4 * jp2.cl.len() as u32);
    let mut buf = Vec::with_capacity(header.length as usize);
    header.write(&mut buf);

    buf.write_u32::<BigEndian>(jp2.brand).unwrap();
    buf.write_u32::<BigEndian>(jp2.minversion).unwrap();
    for cl in &jp2.cl {
        buf.write_u32::<BigEndian>(*cl).unwrap();
    }
    if stream.write_all(buf.as_slice()).is_err() {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Error while writing ftyp data to stream\n",
        );
        return 0;
    }
    1
}

/* *
 * Writes the Jpeg2000 codestream Header box - JP2C Header box.
*/
pub(super) fn opj_jp2_write_jp2c(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if opj_stream_has_seek(stream) == 0 {
        event_msg!(p_manager, EVT_ERROR, "Stream doesn't support seeking.\n",);
        return 0;
    }
    let j2k_codestream_exit = opj_stream_tell(stream);
    let mut header = Jp2BoxHeader::new(Jp2BoxType::JP2C);
    header.length = (j2k_codestream_exit - jp2.j2k_codestream_offset) as u32;
    if opj_stream_seek(stream, jp2.j2k_codestream_offset, p_manager) == 0 {
        event_msg!(p_manager, EVT_ERROR, "Failed to seek in the stream.\n",);
        return 0;
    }
    if !header.write(stream) {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Error while writing jp2c header to stream\n",
        );
        return 0;
    }
    if opj_stream_seek(stream, j2k_codestream_exit, p_manager) == 0 {
        event_msg!(p_manager, EVT_ERROR, "Failed to seek in the stream.\n",);
        return 0;
    }
    1
}

/* *
 * Writes a jpeg2000 file signature box.
 */
pub(super) fn opj_jp2_write_jp(
    _jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut tmp_buf = [0u8; 12];
    let mut buf = &mut tmp_buf[..];
    let mut header = Jp2BoxHeader::new(Jp2BoxType::JP);
    header.length += 4;
    header.write(&mut buf);
    buf.write_u32::<BigEndian>(0xd0a870a).unwrap();

    if stream.write_all(&tmp_buf).is_err() {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Error while writing jp data to stream\n",
        );
        return 0;
    }
    1
}
