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
pub(super) fn opj_jp2_read_header_procedure(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut data = Vec::<u8>::new();

    while let Some(header) = Jp2BoxHeader::from_stream(stream) {
        /* is it the codestream box ? */
        if header.ty == Jp2BoxType::JP2C {
            if jp2.jp2_state & JP2_STATE_HEADER as core::ffi::c_uint != 0 {
                jp2.jp2_state |= JP2_STATE_CODESTREAM as core::ffi::c_uint;
                return 1i32;
            } else {
                event_msg!(p_manager, EVT_ERROR, "bad placed jpeg codestream\n",);
                return 0i32;
            }
        } else if header.length == 0u32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Cannot handle box of undefined sizes\n",
            );
            return 0i32;
        } else {
            /* testcase 1851.pdf.SIGSEGV.ce9.948 */
            if header.length < header.header_length {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "invalid box size %d (%x)\n",
                    header.length,
                    header.ty_u32(),
                );
                return 0i32;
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
                if jp2.jp2_state & JP2_STATE_HEADER != 0 {
                    /* read anyway, we already have jp2h */
                } else {
                    event_msg!(
                        p_manager,
                        EVT_WARNING,
                        "JPEG2000 Header box not read yet, \'%x\' box will be ignored\n",
                        header.ty_u32(),
                    );
                    jp2.jp2_state |= JP2_STATE_UNKNOWN;
                    if opj_stream_skip(stream, data_size as OPJ_OFF_T, p_manager)
                        != data_size as i64
                    {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "Problem with skipping JPEG2000 box, stream error\n",
                        );
                        return 0i32;
                    }
                    continue;
                }
            }
            if data_size as OPJ_OFF_T > opj_stream_get_number_byte_left(stream) {
                /* do not even try to malloc if we can't read */
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Invalid box size %d for box \'%x\'. Need %d bytes, %d bytes remaining \n",
                    header.length,
                    header.ty_u32(),
                    data_size,
                    opj_stream_get_number_byte_left(stream) as OPJ_UINT32,
                );
                return 0i32;
            }
            data.resize(data_size as usize, 0);
            if stream.read_exact(data.as_mut_slice()).is_err() {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Problem with reading JPEG2000 box, stream error\n",
                );
                return 0i32;
            }
            if header.read_content(jp2, &data, p_manager).is_err() {
                return 0;
            }
        } else {
            if jp2.jp2_state & JP2_STATE_SIGNATURE == 0 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Malformed JP2 file format: first box must be JPEG 2000 signature box\n",
                );
                return 0i32;
            }
            if jp2.jp2_state & JP2_STATE_FILE_TYPE == 0 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Malformed JP2 file format: second box must be file type box\n",
                );
                return 0i32;
            }
            jp2.jp2_state |= JP2_STATE_UNKNOWN;
            if opj_stream_skip(stream, data_size as OPJ_OFF_T, p_manager) != data_size as i64 {
                if jp2.jp2_state & JP2_STATE_CODESTREAM != 0 {
                    /* If we already read the codestream, do not error out */
                    /* Needed for data/input/nonregression/issue254.jp2 */
                    event_msg!(
                        p_manager,
                        EVT_WARNING,
                        "Problem with skipping JPEG2000 box, stream error\n",
                    );
                    return 1i32;
                } else {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Problem with skipping JPEG2000 box, stream error\n",
                    );
                    return 0i32;
                }
            }
        }
    }
    1i32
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
