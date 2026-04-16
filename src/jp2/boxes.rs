use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};
use std::io::{Read, Write};

use super::*;
use super::color::{opj_jp2_read_cdef, opj_jp2_read_cmap, opj_jp2_read_colr, opj_jp2_read_pclr};
use super::header::{opj_jp2_read_bpcc, opj_jp2_read_ihdr};

#[derive(Default, Debug, Clone, Copy)]
pub struct Jp2BoxHeader {
    pub length: u32,
    pub ty: Jp2BoxType,
    pub header_length: u32,
}

impl Jp2BoxHeader {
    pub(super) fn new(ty: Jp2BoxType) -> Self {
        Self {
            length: 8,
            ty,
            header_length: 8,
        }
    }

    pub(super) fn from_stream(reader: &mut Stream) -> Option<Self> {
        let mut header = Self::default();
        let mut max_size = opj_stream_get_number_byte_left(reader);
        if max_size < 0 {
            max_size = 0;
        }
        header.read_header(reader, max_size as usize).ok()?;
        Some(header)
    }

    pub(super) fn ty_u32(&self) -> u32 {
        self.ty.to_u32().unwrap_or_default()
    }

    pub(super) fn content_length(&self) -> u32 {
        self.length - self.header_length
    }

    /// Reads a box header. The box is the way data is packed inside a jpeg2000 file structure.
    pub(super) fn read_header<R: Read + ?Sized>(&mut self, reader: &mut R, max_size: usize) -> Jp2Result<()> {
        self.length = reader
            .read_u32::<BigEndian>()
            .map_err(|_| Jp2Error::Truncated("JP2 Box header"))?;
        self.ty = reader
            .read_u32::<BigEndian>()
            .map_err(|_| Jp2Error::Truncated("JP2 Box header"))?
            .into();
        self.header_length = 8;
        if self.length == 0 {
            if max_size == 0 {
                return Err(Jp2Error::InvalidBox("Can't handle box of undefined size"));
            }
            /* last box */
            if max_size > u32::MAX as usize {
                return Err(Jp2Error::UnsupportedFeature("Cannot handle box sizes higher than 2^32"));
            }
            self.length = max_size as u32;
            assert!(self.length as usize == max_size);
            return Ok(());
        }
        /* do we have a "special very large box ?" */
        if self.length == 1 {
            /* read then the XLBox */
            let xl_part_size = reader
                .read_u32::<BigEndian>()
                .map_err(|_| Jp2Error::Truncated("JP2 XLBox header"))?;
            let length = reader
                .read_u32::<BigEndian>()
                .map_err(|_| Jp2Error::Truncated("JP2 XLBox header"))?;
            self.header_length += 8;
            if xl_part_size != 0 {
                return Err(Jp2Error::UnsupportedFeature("Cannot handle box sizes higher than 2^32"));
            }
            self.length = length;
        }
        Ok(())
    }

    pub(super) fn write<W: Write>(&self, writer: &mut W) -> bool {
        writer.write_u32::<BigEndian>(self.length).is_ok()
            && writer.write_u32::<BigEndian>(self.ty_u32()).is_ok()
    }

    pub(super) fn read_content(
        &self,
        jp2: &mut opj_jp2,
        buf: &[u8],
        manager: &mut opj_event_mgr,
    ) -> Jp2Result<()> {
        let res = match self.ty {
            // File boxes.
            Jp2BoxType::JP => opj_jp2_read_jp(jp2, buf, manager),
            Jp2BoxType::FTYP => opj_jp2_read_ftyp(jp2, buf, manager),
            Jp2BoxType::JP2H => opj_jp2_read_jp2h(jp2, buf, manager),
            // Image boxes.
            Jp2BoxType::IHDR => opj_jp2_read_ihdr(jp2, buf, manager),
            Jp2BoxType::COLR => opj_jp2_read_colr(jp2, buf, manager),
            Jp2BoxType::BPCC => opj_jp2_read_bpcc(jp2, buf, manager),
            Jp2BoxType::PCLR => opj_jp2_read_pclr(jp2, buf, manager),
            Jp2BoxType::CDEF => opj_jp2_read_cdef(jp2, buf, manager),
            Jp2BoxType::CMAP => opj_jp2_read_cmap(jp2, buf, manager),
            _ => {
                event_msg!(
                    manager,
                    EVT_WARNING,
                    &format!("Ignoring unsupported box type: {:?}\n", self.ty),
                );
                1
            }
        };
        if res != 0 {
            Ok(())
        } else {
            Err(Jp2Error::InvalidField(format!(
                "Failed to read box type: {:?}",
                self.ty
            )))
        }
    }
}

pub(super) struct HeaderWriter {
    handler: fn(_: &mut opj_jp2, _: &mut Vec<u8>) -> bool,
    data: Vec<u8>,
}

impl HeaderWriter {
    pub(super) fn new(handler: fn(_: &mut opj_jp2, _: &mut Vec<u8>) -> bool) -> Self {
        Self {
            handler: handler,
            data: Default::default(),
        }
    }

    pub(super) fn run(&mut self, jp2: &mut opj_jp2) -> Option<u32> {
        if (self.handler)(jp2, &mut self.data) {
            Some(self.data.len() as u32)
        } else {
            None
        }
    }

    pub(super) fn write<W: Write>(&self, writer: &mut W) -> bool {
        writer.write_all(self.data.as_slice()).is_ok()
    }
}
