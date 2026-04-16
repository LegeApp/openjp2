use byteorder::{BigEndian, ReadBytesExt};

use super::*;

/* *
 * Reads a jpeg2000 file signature box.
 *
 * @param   p_header_data   the data contained in the signature box.
 * @param   jp2             the jpeg2000 file codec.
 * @param   p_header_size   the size of the data contained in the signature box.
 * @param   p_manager       the user event manager.
 *
 * @return true if the file signature box is valid.
 */
fn parse_jp(mut buf: &[u8]) -> Jp2Result<()> {
    if buf.len() != 4 {
        return Err(Jp2Error::InvalidBox("Error with JP signature Box size"));
    }
    let magic_number = buf
        .read_u32::<BigEndian>()
        .map_err(|_| Jp2Error::Truncated("JP signature"))?;
    if magic_number != 0xd0a870au32 {
        return Err(Jp2Error::InvalidBox(
            "Error with JP Signature : bad magic number",
        ));
    }
    Ok(())
}

pub(super) fn opj_jp2_read_jp(
    jp2: &mut opj_jp2,
    buf: &[u8],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if !jp2.jp2_state.is_empty() {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "The signature box must be the first box in the file.\n",
        );
        return 0;
    }
    if let Err(e) = parse_jp(buf) {
        let msg = e.to_string();
        event_msg!(p_manager, EVT_ERROR, "%s\n", msg.as_str());
        return 0;
    }
    jp2.jp2_state |= Jp2State::SIGNATURE;
    1
}

#[derive(Debug, Clone)]
struct FtypBox {
    brand: u32,
    minversion: u32,
    cl: Vec<u32>,
}

fn parse_ftyp(mut buf: &[u8]) -> Jp2Result<FtypBox> {
    if buf.len() < 8 {
        return Err(Jp2Error::InvalidBox("Error with FTYP signature Box size"));
    }
    let brand = buf
        .read_u32::<BigEndian>()
        .map_err(|_| Jp2Error::Truncated("FTYP brand"))?;
    let minversion = buf
        .read_u32::<BigEndian>()
        .map_err(|_| Jp2Error::Truncated("FTYP minversion"))?;
    if buf.len() & 0x3 != 0 {
        return Err(Jp2Error::InvalidBox("Error with FTYP signature Box size"));
    }
    let numcl = buf.len() >> 2;
    let mut cl = Vec::with_capacity(numcl);
    for _ in 0..numcl {
        let value = buf
            .read_u32::<BigEndian>()
            .map_err(|_| Jp2Error::Truncated("FTYP compatibility list"))?;
        cl.push(value);
    }
    Ok(FtypBox {
        brand,
        minversion,
        cl,
    })
}

fn apply_ftyp(jp2: &mut opj_jp2, ftyp: FtypBox) -> Jp2Result<()> {
    jp2.brand = ftyp.brand;
    jp2.minversion = ftyp.minversion;
    jp2.cl = ftyp.cl;
    jp2.jp2_state |= Jp2State::FILE_TYPE;
    Ok(())
}

pub(super) fn opj_jp2_read_ftyp(
    jp2: &mut opj_jp2,
    buf: &[u8],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if jp2.jp2_state != Jp2State::SIGNATURE {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "The ftyp box must be the second box in the file.\n",
        );
        return 0;
    }
    let ftyp = match parse_ftyp(buf) {
        Ok(v) => v,
        Err(e) => {
            let msg = e.to_string();
            event_msg!(p_manager, EVT_ERROR, "%s\n", msg.as_str());
            return 0;
        }
    };
    if let Err(e) = apply_ftyp(jp2, ftyp) {
        let msg = e.to_string();
        event_msg!(p_manager, EVT_ERROR, "%s\n", msg.as_str());
        return 0;
    }
    1
}

/* *
 * Reads the Jpeg2000 file Header box - JP2 Header box (warning, this is a super box).
 *
 * @param   p_header_data   the data contained in the file header box.
 * @param   jp2             the jpeg2000 file codec.
 * @param   p_header_size   the size of the data contained in the file header box.
 * @param   p_manager       the user event manager.
 *
 * @return true if the JP2 Header box was successfully recognized.
*/
pub(super) fn opj_jp2_read_jp2h(
    jp2: &mut opj_jp2,
    mut buf: &[u8],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut header = Jp2BoxHeader::default();
    let mut l_has_ihdr = false;

    /* make sure the box is well placed */
    if !jp2.jp2_state.contains(Jp2State::FILE_TYPE) {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "The  box must be the first box in the file.\n",
        );
        return 0;
    }
    jp2.jp2_img_state = Jp2ImgState::empty();
    /* iterate while remaining data */
    while !buf.is_empty() {
        // Try reading box header.
        if let Err(e) = header.read_header(&mut buf, 0) {
            let msg = format!("Stream error while reading JP2 Header box: {}", e);
            event_msg!(p_manager, EVT_ERROR, &msg);
            return 0;
        }
        if header.length < header.header_length {
            event_msg!(p_manager, EVT_ERROR, "Box length is inconsistent.\n",);
            return 0;
        }
        let content_length = header.content_length() as usize;
        if buf.len() < content_length {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Stream error while reading JP2 Header box: box length is inconsistent.\n",
            );
            return 0;
        }
        let (content, rest) = buf.split_at(content_length);
        buf = rest;
        if header.ty.is_image_header() {
            if let Err(e) = header.read_content(jp2, content, p_manager) {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    &format!("JP2 header box parse failed: {}\n", e),
                );
                return 0;
            }
        } else {
            jp2.jp2_img_state |= Jp2ImgState::UNKNOWN
        }
        if header.ty == Jp2BoxType::IHDR {
            l_has_ihdr = true
        }
    }
    if !l_has_ihdr {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Stream error while reading JP2 Header box: no \'ihdr\' box.\n",
        );
        return 0;
    }
    jp2.jp2_state |= Jp2State::HEADER;
    jp2.has_jp2h = 1 as OPJ_BYTE;
    1
}

pub(crate) fn opj_jp2_read_header(
    p_stream: &mut Stream,
    jp2: &mut opj_jp2,
    p_image: *mut *mut opj_image_t,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut validation_list = opj_jp2_proc_list_t::new();
    let mut procedure_list = opj_jp2_proc_list_t::new();

    /* customization of the validation */
    if opj_jp2_setup_decoding_validation(jp2, &mut validation_list, p_manager) == 0 {
        return 0i32;
    }
    /* customization of the encoding */
    if opj_jp2_setup_header_reading(jp2, &mut procedure_list, p_manager) == 0 {
        return 0i32;
    }
    /* validation of the parameters codec */
    if state::opj_jp2_exec(jp2, &mut validation_list, p_stream, p_manager) == 0 {
        return 0i32;
    }
    /* read header */
    if state::opj_jp2_exec(jp2, &mut procedure_list, p_stream, p_manager) == 0 {
        return 0i32;
    }
    if jp2.has_jp2h as core::ffi::c_int == 0i32 {
        event_msg!(p_manager, EVT_ERROR, "JP2H box missing. Required.\n",);
        return 0i32;
    }
    if jp2.has_ihdr as core::ffi::c_int == 0i32 {
        event_msg!(p_manager, EVT_ERROR, "IHDR box_missing. Required.\n",);
        return 0i32;
    }

    let ret = opj_j2k_read_header(p_stream, &mut jp2.j2k, p_image, p_manager);

    let image = unsafe {
        if !p_image.is_null() && !(*p_image).is_null() {
            Some(&mut *(*p_image))
        } else {
            None
        }
    };
    if let Some(image) = image {
        /* Set Image Color Space */
        if jp2.enumcs == 16u32 {
            image.color_space = OPJ_CLRSPC_SRGB
        } else if jp2.enumcs == 17u32 {
            image.color_space = OPJ_CLRSPC_GRAY
        } else if jp2.enumcs == 18u32 {
            image.color_space = OPJ_CLRSPC_SYCC
        } else if jp2.enumcs == 24u32 {
            image.color_space = OPJ_CLRSPC_EYCC
        } else if jp2.enumcs == 12u32 {
            image.color_space = OPJ_CLRSPC_CMYK
        } else {
            image.color_space = OPJ_CLRSPC_UNKNOWN
        }

        if let Some(icc_profile) = jp2.color.icc_profile() {
            image.copy_icc_profile(icc_profile);
        }
    }
    ret
}

/* *
 * Sets up the validation ,i.e. adds the procedures to launch to make sure the codec parameters
 * are valid. Developers wanting to extend the library can add their own validation procedures.
 */
fn opj_jp2_setup_decoding_validation(
    _jp2: &mut opj_jp2,
    _list: &mut opj_jp2_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* DEVELOPER CORNER, add your custom validation procedure */
    1i32
}

/* *
 * Sets up the procedures to do on reading header.
 * Developers wanting to extend the library can add their own writing procedures.
 */
fn opj_jp2_setup_header_reading(
    _jp2: &mut opj_jp2,
    list: &mut opj_jp2_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(state::opj_jp2_read_header_procedure);
    /* DEVELOPER CORNER, add your custom procedures */
    1i32
}
