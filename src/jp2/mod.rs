use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use std::collections::BTreeSet;
use std::io::{Read, Write};

mod boxes;
mod color;
mod errors;
mod read;
mod write;
use boxes::{HeaderWriter, Jp2BoxHeader};
use errors::{Jp2Error, Jp2Result};
use read::*;
pub(crate) use read::opj_jp2_read_header;
pub(crate) use write::{opj_jp2_encode, opj_jp2_end_compress, opj_jp2_start_compress};
pub(crate) use color::opj_jp2_apply_color_postprocessing;

use crate::foundation::consts::*;
use super::event::*;
use super::j2k::*;
use super::openjpeg::*;
use super::stream::*;
#[cfg(feature = "profiler")]
use crate::foundation::profiler::*;

pub type C2RustUnnamed_2 = core::ffi::c_uint;
pub const JP2_STATE_UNKNOWN: C2RustUnnamed_2 = 2147483647;
pub const JP2_STATE_END_CODESTREAM: C2RustUnnamed_2 = 16;
pub const JP2_STATE_CODESTREAM: C2RustUnnamed_2 = 8;
pub const JP2_STATE_HEADER: C2RustUnnamed_2 = 4;
pub const JP2_STATE_FILE_TYPE: C2RustUnnamed_2 = 2;
pub const JP2_STATE_SIGNATURE: C2RustUnnamed_2 = 1;
pub const JP2_STATE_NONE: C2RustUnnamed_2 = 0;
pub type C2RustUnnamed_3 = core::ffi::c_uint;
pub const JP2_IMG_STATE_UNKNOWN: C2RustUnnamed_3 = 2147483647;
pub const JP2_IMG_STATE_NONE: C2RustUnnamed_3 = 0;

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

/* *
 * Reads a IHDR box - Image Header box
 *
 * @param   p_image_header_data         pointer to actual data (already read from file)
 * @param   jp2                         the jpeg2000 file codec.
 * @param   p_image_header_size         the size of the image header
 * @param   p_manager                   the user event manager.
 *
 * @return  true if the image header is valid, false else.
 */
fn opj_jp2_read_ihdr(jp2: &mut opj_jp2, mut buf: &[u8], p_manager: &mut opj_event_mgr) -> OPJ_BOOL {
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

    /* Should be equal to 7 cf. chapter about image header box of the norm */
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

/* *
 * Writes the Image Header box - Image Header box.
 *
*/
fn opj_jp2_write_ihdr(mut jp2: &mut opj_jp2, buf: &mut Vec<u8>) -> bool {
    // IHDR
    let mut header = Jp2BoxHeader::new(Jp2BoxType::IHDR);
    header.length += 14;
    header.write(buf);
    // HEIGHT
    buf.write_u32::<BigEndian>(jp2.h).unwrap();
    // WIDTH
    buf.write_u32::<BigEndian>(jp2.w).unwrap();
    // NC
    buf.write_u16::<BigEndian>(jp2.comps.len() as u16).unwrap();
    // BPC
    buf.push(jp2.bpc as u8);
    // C : Always 7
    buf.push(jp2.C as u8);
    // UnkC, colorspace unknown
    buf.push(jp2.UnkC as u8);
    // IPR, no intellectual property
    buf.push(jp2.IPR as u8);
    true
}

/* *
 * Writes the Bit per Component box.
 *
*/
fn opj_jp2_write_bpcc(mut jp2: &mut opj_jp2, buf: &mut Vec<u8>) -> bool {
    let mut header = Jp2BoxHeader::new(Jp2BoxType::BPCC);
    header.length += jp2.comps.len() as u32;
    header.write(buf);
    for comp in &jp2.comps {
        buf.push(comp.bpcc as u8);
    }
    true
}

/* *
 * Reads a Bit per Component box.
 *
 * @param   p_bpc_header_data           pointer to actual data (already read from file)
 * @param   jp2                         the jpeg2000 file codec.
 * @param   p_bpc_header_size           the size of the bpc header
 * @param   p_manager                   the user event manager.
 *
 * @return  true if the bpc header is valid, false else.
 */
fn opj_jp2_read_bpcc(jp2: &mut opj_jp2, mut buf: &[u8], p_manager: &mut opj_event_mgr) -> OPJ_BOOL {
    if jp2.bpc != 255 {
        event_msg!(p_manager, EVT_WARNING,
                      "A BPCC header box is available although BPC given by the IHDR box (%d) indicate components bit depth is constant\n", jp2.bpc);
    }
    /* and length is relevant */
    if buf.len() != jp2.comps.len() {
        event_msg!(p_manager, EVT_ERROR, "Bad BPCC header box (bad size)\n",);
        return 0;
    }
    /* read info for each component */
    for comp in &mut jp2.comps {
        /* read each BPCC component */
        comp.bpcc = buf.read_u8().expect("Buffer should have enough data") as u32;
    }
    1
}

pub(crate) fn opj_jp2_decode(
    jp2: &mut opj_jp2,
    p_stream: &mut Stream,
    p_image: &mut opj_image,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* J2K decoding */
    let j2k_result;
    {
        #[cfg(feature = "profiler")]
        let _span = Span::new(Section::J2kDecode);
        j2k_result = opj_j2k_decode(&mut jp2.j2k, p_stream, p_image, p_manager);
    }
    if j2k_result == 0 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Failed to decode the codestream in the JP2 file\n",
        );
        return 0i32;
    }

    #[cfg(feature = "profiler")]
    let _span = Span::new(Section::PostAssemble);
    opj_jp2_apply_color_postprocessing(jp2, p_image, p_manager)
}

/* *
 * Writes the Jpeg2000 file Header box - JP2 Header box (warning, this is a super box).
 *
 * @param  jp2      the jpeg2000 file codec.
 * @param  stream      the stream to write data to.
 * @param  p_manager  user event manager.
 *
 * @return true if writing was successful.
 */
fn opj_jp2_write_jp2h(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut writers = Vec::with_capacity(4);
    // JP2H box type
    let mut jp2h = Jp2BoxHeader::new(Jp2BoxType::JP2H);

    writers.push(HeaderWriter::new(opj_jp2_write_ihdr));
    if jp2.bpc == 255u32 {
        writers.push(HeaderWriter::new(opj_jp2_write_bpcc));
    }
    writers.push(HeaderWriter::new(color::opj_jp2_write_colr));
    if jp2.color.jp2_cdef.is_some() {
        writers.push(HeaderWriter::new(color::opj_jp2_write_cdef));
    }
    /* write box header */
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
    // write super box header to stream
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
 *
 * @param   stream         the stream to write data to.
 * @param   jp2         the jpeg2000 file codec.
 * @param   p_manager   the user event manager.
 *
 * @return  true if writing was successful.
 */
fn opj_jp2_write_ftyp(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* FTYP */
    let mut header = Jp2BoxHeader::new(Jp2BoxType::FTYP);
    header.length += 8 + (4 * jp2.cl.len() as u32);
    let mut buf = Vec::with_capacity(header.length as usize);
    header.write(&mut buf);

    buf.write_u32::<BigEndian>(jp2.brand).unwrap();
    buf.write_u32::<BigEndian>(jp2.minversion).unwrap();
    /* CL */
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
 * Writes the Jpeg2000 codestream Header box - JP2C Header box. This function must be called AFTER the coding has been done.
 *
 * @param   stream         the stream to write data to.
 * @param   jp2         the jpeg2000 file codec.
 * @param   p_manager   user event manager.
 *
 * @return true if writing was successful.
*/
fn opj_jp2_write_jp2c(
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
 *
 * @param stream the stream to write data to.
 * @param   jp2         the jpeg2000 file codec.
 * @param p_manager the user event manager.
 *
 * @return true if writing was successful.
 */
fn opj_jp2_write_jp(
    _jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut tmp_buf = [0u8; 12];
    let mut buf = &mut tmp_buf[..];
    let mut header = Jp2BoxHeader::new(Jp2BoxType::JP);
    header.length += 4;
    header.write(&mut buf);
    // writes magic number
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

/* ----------------------------------------------------------------------- */
/* JP2 decoder interface                                             */
/* ----------------------------------------------------------------------- */
pub(crate) fn opj_jp2_setup_decoder(mut jp2: &mut opj_jp2, mut parameters: &mut opj_dparameters_t) {
    /* setup the J2K codec */
    opj_j2k_setup_decoder(&mut jp2.j2k, parameters);
    /* further JP2 initializations go here */
    jp2.color.jp2_has_colr = 0 as OPJ_BYTE;
    jp2.ignore_pclr_cmap_cdef = (parameters.flags & 0x1u32) as OPJ_BOOL;
}

pub(crate) fn opj_jp2_decoder_set_strict_mode(jp2: &mut opj_jp2, strict: bool) {
    opj_j2k_decoder_set_strict_mode(&mut jp2.j2k, if strict { 1 } else { 0 });
}

pub(crate) fn opj_jp2_set_threads(mut jp2: &mut opj_jp2, mut num_threads: OPJ_UINT32) -> OPJ_BOOL {
    opj_j2k_set_threads(&mut jp2.j2k, num_threads)
}

/* ----------------------------------------------------------------------- */
/* JP2 encoder interface                                             */
/* ----------------------------------------------------------------------- */
pub(crate) fn opj_jp2_setup_encoder(
    jp2: &mut opj_jp2,
    parameters: &mut opj_cparameters_t,
    image: &mut opj_image_t,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* setup the J2K codec */
    /* ------------------- */
    /* Check if number of components respects standard */
    let numcomps = image.numcomps;
    if numcomps < 1 || numcomps > 16384 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Invalid number of components specified while setting up JP2 encoder\n",
        );
        return 0;
    }
    let mut enc_params = EncoderParameters::from_c(parameters);
    if opj_j2k_setup_encoder(&mut jp2.j2k, &mut enc_params, image, p_manager) == 0 {
        return 0;
    }
    /* setup the JP2 codec */

    /* Profile box */

    jp2.brand = Jp2BoxType::JP2.to_u32().unwrap(); /* BR */
    jp2.minversion = 0 as OPJ_UINT32; /* MinV */
    jp2.cl = Vec::with_capacity(1);
    /* CL0 : JP2 */
    jp2.cl.push(Jp2BoxType::JP2.to_u32().unwrap());

    /* Image Header box */
    let comps = image.comps().unwrap();
    jp2.comps = Vec::with_capacity(comps.len());
    jp2.comps.resize(comps.len(), opj_jp2_comps::default());

    /* HEIGHT */
    jp2.h = image.y1.wrapping_sub(image.y0);
    /* WIDTH */
    jp2.w = image.x1.wrapping_sub(image.x0);

    /* BPC */
    let depth_0 = comps[0].prec.wrapping_sub(1);
    let sign = comps[0].sgnd;
    jp2.bpc = depth_0.wrapping_add(sign << 7);
    for comp in &comps[1..] {
        let mut depth = comp.prec.wrapping_sub(1);
        //sign = comp.sgnd;
        if depth_0 != depth {
            jp2.bpc = 255 as OPJ_UINT32
        }
    }
    /* C : Always 7 */
    jp2.C = 7 as OPJ_UINT32;
    /* UnkC, colorspace specified in colr box */
    jp2.UnkC = 0 as OPJ_UINT32;
    /* IPR, no intellectual property */
    jp2.IPR = 0 as OPJ_UINT32;

    /* BitsPerComponent box */
    for (j_comp, comp) in jp2.comps.iter_mut().zip(&comps[..]) {
        j_comp.bpcc = comp.prec.wrapping_sub(1).wrapping_add(comp.sgnd << 7);
    }

    /* Colour Specification box */
    if image.icc_profile_len != 0 {
        jp2.meth = 2 as OPJ_UINT32;
        jp2.enumcs = 0 as OPJ_UINT32
    } else {
        jp2.meth = 1 as OPJ_UINT32;
        if image.color_space as core::ffi::c_int == 1 {
            jp2.enumcs = 16 as OPJ_UINT32
        /* sRGB as defined by IEC 61966-2-1 */
        } else if image.color_space as core::ffi::c_int == 2 {
            jp2.enumcs = 17 as OPJ_UINT32
        /* greyscale */
        } else if image.color_space as core::ffi::c_int == 3 {
            jp2.enumcs = 18 as OPJ_UINT32
            /* YUV */
        }
    }
    /* Channel Definition box */
    /* FIXME not provided by parameters */
    /* We try to do what we can... */
    let mut alpha_count = 0;
    let mut alpha_channel = 0;
    let mut color_channels = 0u32;
    for (i, comp) in comps.iter().enumerate() {
        if comp.alpha != 0 {
            alpha_count = alpha_count + 1;
            alpha_channel = i as u32
        }
    }
    if alpha_count == 1 {
        /* no way to deal with more than 1 alpha channel */
        match jp2.enumcs {
            16 | 18 => color_channels = 3,
            17 => color_channels = 1,
            _ => alpha_count = 0,
        }
        if alpha_count == 0 {
            event_msg!(
                p_manager,
                EVT_WARNING,
                "Alpha channel specified but unknown enumcs. No cdef box will be created.\n",
            );
        } else if numcomps < color_channels + 1 {
            event_msg!(p_manager, EVT_WARNING,
                          "Alpha channel specified but not enough image components for an automatic cdef box creation.\n");
            alpha_count = 0
        } else if alpha_channel < color_channels {
            event_msg!(
        p_manager,
        EVT_WARNING,
        "Alpha channel position conflicts with color channel. No cdef box will be created.\n",
      );
            alpha_count = 0
        }
    } else if alpha_count > 1 {
        event_msg!(
            p_manager,
            EVT_WARNING,
            "Multiple alpha channels specified. No cdef box will be created.\n",
        );
    }
    if alpha_count == 1 {
        /* if here, we know what we can do */
        let len = numcomps as usize;
        let mut cdef = opj_jp2_cdef {
            info: Vec::with_capacity(len),
        };
        /* no memset needed, all values will be overwritten except if jp2->color.jp2_cdef->info allocation fails, */
        /* in which case jp2->color.jp2_cdef->info will be NULL => valid for destruction */
        for i in 0..len {
            let cn = i as u16;
            if i < color_channels as usize {
                cdef.info.push(opj_jp2_cdef_info {
                    cn,
                    typ: 0,
                    asoc: cn + 1,
                })
            } else {
                if comps[i].alpha != 0 {
                    /* we'll be here exactly once */
                    cdef.info.push(opj_jp2_cdef_info {
                        cn,
                        typ: 1,  /* Opacity channel */
                        asoc: 0, /* Apply alpha channel to the whole image */
                    })
                } else {
                    /* Unknown channel */
                    cdef.info.push(opj_jp2_cdef_info {
                        cn,
                        typ: u16::MAX,
                        asoc: u16::MAX,
                    })
                }
            }
        }
        jp2.color.jp2_cdef = Some(cdef);
    }
    jp2.precedence = 0 as OPJ_UINT32;
    jp2.approx = 0 as OPJ_UINT32;
    jp2.jpip_on = parameters.jpip_on;
    1
}

pub(crate) fn opj_jp2_end_decompress(
    jp2: &mut opj_jp2,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* preconditions */
    let mut procedure_list = opj_jp2_proc_list_t::new();

    /* customization of the end encoding */
    if opj_jp2_setup_end_header_reading(jp2, &mut procedure_list, p_manager) == 0 {
        return 0i32;
    }
    /* write header */
    if opj_jp2_exec(jp2, &mut procedure_list, stream, p_manager) == 0 {
        return 0i32;
    }
    opj_j2k_end_decompress(&mut jp2.j2k, stream, p_manager)
}

/* *
 * Sets up the procedures to do on reading header after the codestream.
 * Developers wanting to extend the library can add their own writing procedures.
 */
fn opj_jp2_setup_end_header_reading(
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
fn opj_jp2_read_header_procedure(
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
fn opj_jp2_exec(
    jp2: &mut opj_jp2,
    list: &mut opj_jp2_proc_list_t,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.execute(|p| (p)(jp2, stream, p_manager) != 0) as i32
}

pub(crate) fn opj_jp2_read_tile_header(
    p_jp2: &mut opj_jp2,
    p_stream: &mut Stream,
    tile_info: &mut TileInfo,
    p_manager: &mut opj_event_mgr,
) -> bool {
    opj_j2k_read_tile_header(&mut p_jp2.j2k, p_stream, tile_info, p_manager)
}

pub(crate) fn opj_jp2_write_tile(
    p_jp2: &mut opj_jp2,
    p_tile_index: OPJ_UINT32,
    p_data: &[u8],
    p_stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    opj_j2k_write_tile(&mut p_jp2.j2k, p_tile_index, p_data, p_stream, p_manager)
}

pub(crate) fn opj_jp2_decode_tile(
    p_jp2: &mut opj_jp2,
    p_tile_index: OPJ_UINT32,
    p_data: Option<&mut [u8]>,
    p_stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    opj_j2k_decode_tile(&mut p_jp2.j2k, p_tile_index, p_data, p_stream, p_manager)
}

pub(crate) fn opj_jp2_set_decoded_components(
    p_jp2: &mut opj_jp2,
    components: &[u32],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    opj_j2k_set_decoded_components(&mut p_jp2.j2k, components, p_manager)
}

pub(crate) fn opj_jp2_set_decode_area(
    p_jp2: &mut opj_jp2,
    p_image: &mut opj_image,
    p_start_x: OPJ_INT32,
    p_start_y: OPJ_INT32,
    p_end_x: OPJ_INT32,
    p_end_y: OPJ_INT32,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    opj_j2k_set_decode_area(
        &mut p_jp2.j2k,
        p_image,
        p_start_x,
        p_start_y,
        p_end_x,
        p_end_y,
        p_manager,
    )
}

pub(crate) fn opj_jp2_get_tile(
    p_jp2: &mut opj_jp2,
    p_stream: &mut Stream,
    p_image: &mut opj_image,
    p_manager: &mut opj_event_mgr,
    tile_index: OPJ_UINT32,
) -> OPJ_BOOL {
    event_msg!(
        p_manager,
        EVT_WARNING,
        "JP2 box which are after the codestream will not be read by this function.\n",
    );
    if opj_j2k_get_tile(&mut p_jp2.j2k, p_stream, p_image, p_manager, tile_index) == 0 {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Failed to decode the codestream in the JP2 file\n",
        );
        return 0i32;
    }

    opj_jp2_apply_color_postprocessing(p_jp2, p_image, p_manager)
}

/// JP2 encoder interface
pub(crate) fn opj_jp2_create(mut p_is_decoder: OPJ_BOOL) -> Option<opj_jp2> {
    /* create the J2K codec */
    let mut jp2 = opj_jp2 {
        j2k: if p_is_decoder == 0 {
            opj_j2k_create_compress()?
        } else {
            opj_j2k_create_decompress()?
        },
        w: 0,
        h: 0,
        bpc: 0,
        C: 0,
        UnkC: 0,
        IPR: 0,
        meth: 0,
        approx: 0,
        enumcs: 0,
        precedence: 0,
        brand: 0,
        minversion: 0,
        cl: Vec::new(),
        comps: Vec::new(),
        j2k_codestream_offset: 0,
        jpip_iptr_offset: 0,
        jpip_on: 0,
        jp2_state: 0,
        jp2_img_state: 0,
        ignore_pclr_cmap_cdef: 0,
        has_jp2h: 0,
        has_ihdr: 0,
        /* Color structure */
        color: opj_jp2_color {
            icc_profile: None,
            jp2_cdef: None,
            jp2_pclr: None,
            jp2_has_colr: 0 as OPJ_BYTE,
        },
    };
    Some(jp2)
}

#[cfg(feature = "file-io")]
pub(crate) fn jp2_dump(p_jp2: &mut opj_jp2, flag: OPJ_INT32, out_stream: *mut ::libc::FILE) {
    /* preconditions */
    j2k_dump(&mut p_jp2.j2k, flag, out_stream);
}

pub(crate) fn jp2_get_cstr_index(mut p_jp2: &mut opj_jp2) -> *mut opj_codestream_index_t {
    j2k_get_cstr_index(&mut p_jp2.j2k)
}

pub(crate) fn jp2_get_cstr_info(mut p_jp2: &mut opj_jp2) -> *mut opj_codestream_info_v2_t {
    j2k_get_cstr_info(&mut p_jp2.j2k)
}

pub(crate) fn opj_jp2_set_decoded_resolution_factor(
    p_jp2: &mut opj_jp2,
    res_factor: OPJ_UINT32,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    opj_j2k_set_decoded_resolution_factor(&mut p_jp2.j2k, res_factor, p_manager)
}

pub(crate) fn opj_jp2_encoder_set_extra_options(
    p_jp2: &mut opj_jp2,
    options: &[&str],
    p_manager: &mut opj_event_mgr,
) -> bool {
    opj_j2k_encoder_set_extra_options(&mut p_jp2.j2k, options, p_manager)
}
