use super::*;

pub(crate) fn opj_jp2_encode(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    opj_j2k_encode(&mut jp2.j2k, stream, p_manager)
}

pub(crate) fn opj_jp2_end_compress(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut procedure_list = opj_jp2_proc_list_t::new();

    /* customization of the end encoding */
    if opj_jp2_setup_end_header_writing(jp2, &mut procedure_list, p_manager) == 0 {
        return 0i32;
    }
    if opj_j2k_end_compress(&mut jp2.j2k, stream, p_manager) == 0 {
        return 0i32;
    }
    /* write header */
    state::opj_jp2_exec(jp2, &mut procedure_list, stream, p_manager)
}

/* *
 * Sets up the procedures to do on writing header after the codestream.
 * Developers wanting to extend the library can add their own writing procedures.
 */
fn opj_jp2_setup_end_header_writing(
    _jp2: &mut opj_jp2,
    list: &mut opj_jp2_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(container::opj_jp2_write_jp2c);
    /* DEVELOPER CORNER, add your custom procedures */
    1i32
}

fn validate_jp2_for_encoding(jp2: &opj_jp2, stream: &Stream) -> Jp2Result<()> {
    if !jp2.jp2_state.is_empty() {
        return Err(Jp2Error::InvalidField(
            "JP2 state must be empty before encoding".into(),
        ));
    }
    if !jp2.jp2_img_state.is_empty() {
        return Err(Jp2Error::InvalidField(
            "JP2 image state must be empty before encoding".into(),
        ));
    }
    if jp2.cl.is_empty() {
        return Err(Jp2Error::InvalidField(
            "no compatibility list entries".into(),
        ));
    }
    if jp2.h == 0 {
        return Err(Jp2Error::InvalidField("height is zero".into()));
    }
    if jp2.w == 0 {
        return Err(Jp2Error::InvalidField("width is zero".into()));
    }
    for (i, comp) in jp2.comps.iter().enumerate() {
        if (comp.bpcc & 0x7f) >= 38 {
            return Err(Jp2Error::InvalidField(format!(
                "component {} has invalid bpcc {}",
                i, comp.bpcc
            )));
        }
    }
    if jp2.meth == 0 || jp2.meth >= 3 {
        return Err(Jp2Error::InvalidField(format!(
            "invalid meth value {}",
            jp2.meth
        )));
    }
    if opj_stream_has_seek(stream) == 0 {
        return Err(Jp2Error::StreamError(
            "stream must support seeking for encoding",
        ));
    }
    Ok(())
}

fn opj_jp2_default_validation(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    match validate_jp2_for_encoding(jp2, stream) {
        Ok(()) => 1i32,
        Err(e) => {
            event_msg!(p_manager, EVT_ERROR, "%s\n", e.to_string());
            0i32
        }
    }
}

pub(crate) fn opj_jp2_start_compress(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_image: &mut opj_image,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut validation_list = opj_jp2_proc_list_t::new();
    let mut procedure_list = opj_jp2_proc_list_t::new();

    /* customization of the validation */
    if opj_jp2_setup_encoding_validation(jp2, &mut validation_list, p_manager) == 0 {
        return 0i32;
    }
    /* validation of the parameters codec */
    if state::opj_jp2_exec(jp2, &mut validation_list, stream, p_manager) == 0 {
        return 0i32;
    }
    /* customization of the encoding */
    if opj_jp2_setup_header_writing(jp2, &mut procedure_list, p_manager) == 0 {
        return 0i32;
    }
    /* write header */
    if state::opj_jp2_exec(jp2, &mut procedure_list, stream, p_manager) == 0 {
        return 0i32;
    }
    opj_j2k_start_compress(&mut jp2.j2k, stream, p_image, p_manager)
}

fn opj_jp2_skip_jp2c(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    jp2.j2k_codestream_offset = opj_stream_tell(stream);
    if opj_stream_skip(stream, 8 as OPJ_OFF_T, p_manager) != 8i64 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Stream error: failed to skip jp2c placeholder\n",
        );
        return 0i32;
    }
    1i32
}

fn opj_jpip_skip_iptr(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    jp2.jpip_iptr_offset = opj_stream_tell(stream);
    if opj_stream_skip(stream, 24 as OPJ_OFF_T, p_manager) != 24i64 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Stream error: failed to skip iptr placeholder\n",
        );
        return 0i32;
    }
    1i32
}

/* *
 * Sets up the validation ,i.e. adds the procedures to launch to make sure the codec parameters
 * are valid. Developers wanting to extend the library can add their own validation procedures.
 */
fn opj_jp2_setup_encoding_validation(
    _jp2: &mut opj_jp2,
    list: &mut opj_jp2_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(opj_jp2_default_validation);
    /* DEVELOPER CORNER, add your custom validation procedure */
    1i32
}

/* *
 * Sets up the procedures to do on writing header. Developers wanting to extend the library can add their own writing procedures.
 */
fn opj_jp2_setup_header_writing(
    jp2: &mut opj_jp2,
    list: &mut opj_jp2_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(container::opj_jp2_write_jp);
    list.add(container::opj_jp2_write_ftyp);
    list.add(container::opj_jp2_write_jp2h);
    if jp2.jpip_on != 0 {
        list.add(opj_jpip_skip_iptr);
    }
    list.add(opj_jp2_skip_jp2c);
    /* DEVELOPER CORNER, insert your custom procedures */
    1i32
}
