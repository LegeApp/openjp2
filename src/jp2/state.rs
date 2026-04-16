use super::*;

/* *
 * Sets up the procedures to do on reading header after the codestream.
 * Developers wanting to extend the library can add their own writing procedures.
 */
pub(super) fn opj_jp2_setup_end_header_reading(
    _jp2: &mut opj_jp2,
    list: &mut opj_jp2_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(opj_jp2_read_header_procedure);
    /* DEVELOPER CORNER, add your custom procedures */
    1i32
}

/* *
 * Reads a jpeg2000 file header structure.
 *
 * @param jp2 the jpeg2000 file header structure.
 * @param stream the stream to read data from.
 * @param p_manager the user event manager.
 *
 * @return true if the box is valid.
 */
fn read_header_procedure_impl(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> Jp2Result<()> {
    let mut data = Vec::<u8>::new();

    while let Some(header) = Jp2BoxHeader::from_stream(stream) {
        /* is it the codestream box ? */
        if header.ty == Jp2BoxType::JP2C {
            if jp2.jp2_state.contains(Jp2State::HEADER) {
                jp2.jp2_state |= Jp2State::CODESTREAM;
                return Ok(());
            } else {
                return Err(Jp2Error::InvalidBox("bad placed jpeg codestream"));
            }
        } else if header.length == 0u32 {
            return Err(Jp2Error::InvalidBox("cannot handle box of undefined sizes"));
        } else {
            /* testcase 1851.pdf.SIGSEGV.ce9.948 */
            if header.length < header.header_length {
                return Err(Jp2Error::InvalidField(format!(
                    "invalid box size {} ({:#x})",
                    header.length,
                    header.ty_u32(),
                )));
            }
        }
        let data_size = header.content_length() as usize;
        if header.ty.is_file_header() || header.ty.is_image_header() {
            if !header.ty.is_file_header() {
                event_msg!(
                    p_manager,
                    EVT_WARNING,
                    "Found a misplaced \'%x\' box outside jp2h box\n",
                    header.ty_u32(),
                );
                if jp2.jp2_state.contains(Jp2State::HEADER) {
                    /* read anyway, we already have jp2h */
                } else {
                    event_msg!(
                        p_manager,
                        EVT_WARNING,
                        "JPEG2000 Header box not read yet, \'%x\' box will be ignored\n",
                        header.ty_u32(),
                    );
                    jp2.jp2_state |= Jp2State::UNKNOWN;
                    if opj_stream_skip(stream, data_size as OPJ_OFF_T, p_manager)
                        != data_size as i64
                    {
                        return Err(Jp2Error::StreamError(
                            "problem with skipping JPEG2000 box",
                        ));
                    }
                    continue;
                }
            }
            if data_size as OPJ_OFF_T > opj_stream_get_number_byte_left(stream) {
                return Err(Jp2Error::InvalidField(format!(
                    "invalid box size {} for box '{:#x}': need {} bytes, {} remaining",
                    header.length,
                    header.ty_u32(),
                    data_size,
                    opj_stream_get_number_byte_left(stream) as OPJ_UINT32,
                )));
            }
            data.resize(data_size as usize, 0);
            stream
                .read_exact(data.as_mut_slice())
                .map_err(|_| Jp2Error::StreamError("problem with reading JPEG2000 box"))?;
            header.read_content(jp2, &data, p_manager)?;
        } else {
            if !jp2.jp2_state.contains(Jp2State::SIGNATURE) {
                return Err(Jp2Error::InvalidBox(
                    "malformed JP2 file format: first box must be JPEG 2000 signature box",
                ));
            }
            if !jp2.jp2_state.contains(Jp2State::FILE_TYPE) {
                return Err(Jp2Error::InvalidBox(
                    "malformed JP2 file format: second box must be file type box",
                ));
            }
            jp2.jp2_state |= Jp2State::UNKNOWN;
            if opj_stream_skip(stream, data_size as OPJ_OFF_T, p_manager) != data_size as i64 {
                if jp2.jp2_state.contains(Jp2State::CODESTREAM) {
                    /* If we already read the codestream, do not error out */
                    /* Needed for data/input/nonregression/issue254.jp2 */
                    event_msg!(
                        p_manager,
                        EVT_WARNING,
                        "Problem with skipping JPEG2000 box, stream error\n",
                    );
                    return Ok(());
                } else {
                    return Err(Jp2Error::StreamError(
                        "problem with skipping JPEG2000 box",
                    ));
                }
            }
        }
    }
    Ok(())
}

pub(super) fn opj_jp2_read_header_procedure(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    match read_header_procedure_impl(jp2, stream, p_manager) {
        Ok(()) => 1i32,
        Err(e) => {
            event_msg!(p_manager, EVT_ERROR, "%s\n", e.to_string());
            0i32
        }
    }
}

/* *
 * Executes the given procedures on the given codec.
 *
 * @param   p_procedure_list    the list of procedures to execute
 * @param   jp2                 the jpeg2000 file codec to execute the procedures on.
 * @param   stream                  the stream to execute the procedures on.
 * @param   p_manager           the user manager.
 *
 * @return  true                if all the procedures were successfully executed.
 */
pub(super) fn opj_jp2_exec(
    jp2: &mut opj_jp2,
    list: &mut opj_jp2_proc_list_t,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.execute(|p| (p)(jp2, stream, p_manager) != 0) as i32
}
