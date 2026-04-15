use super::j2k_convert::{
    opj_j2k_read_float32_to_float, opj_j2k_read_float32_to_int32,
    opj_j2k_read_float64_to_float, opj_j2k_read_float64_to_int32,
    opj_j2k_read_int16_to_float, opj_j2k_read_int16_to_int32,
    opj_j2k_read_int32_to_float, opj_j2k_read_int32_to_int32,
    opj_j2k_write_float_to_float, opj_j2k_write_float_to_float64,
    opj_j2k_write_float_to_int16, opj_j2k_write_float_to_int32,
};
use super::markers::{
    opj_j2k_read_cap, opj_j2k_read_cbd, opj_j2k_read_coc, opj_j2k_read_cod,
    opj_j2k_read_com, opj_j2k_read_cpf, opj_j2k_read_crg, opj_j2k_read_mcc,
    opj_j2k_read_mco, opj_j2k_read_mct, opj_j2k_read_plm, opj_j2k_read_plt,
    opj_j2k_read_poc, opj_j2k_read_ppm, opj_j2k_read_ppt, opj_j2k_read_qcc,
    opj_j2k_read_qcd, opj_j2k_read_rgn, opj_j2k_read_siz, opj_j2k_read_sot,
    opj_j2k_read_tlm,
};
use crate::cio::opj_read_bytes;
use crate::event::opj_event_mgr;
use crate::foundation::consts::event::EVT_ERROR;
use crate::openjpeg::{
    OPJ_BOOL, OPJ_BYTE, OPJ_CPRL, OPJ_LRCP, OPJ_PCRL, OPJ_PROG_ORDER, OPJ_RLCP, OPJ_UINT32,
};
use crate::types::opj_j2k;

use bitflags::bitflags;

bitflags! {
  #[derive(Clone, Copy, Debug, PartialEq, Eq)]
  pub struct J2KState: u32 {
    const ERR = 32768;
    const EOC = 256;
    const DATA = 128;
    const NEOC = 64;
    const MT = 32;
    const TPH = 16;
    const TPHSOT = 8;
    const MH = 4;
    const MHSIZ = 2;
    const MHSOC = 1;
    const NONE = 0;
  }
}

#[repr(u32)]
#[derive(Debug, Clone, Copy)]
pub enum MCTElementType {
    DOUBLE = 3,
    FLOAT = 2,
    INT32 = 1,
    INT16 = 0,
}

impl MCTElementType {
    pub fn new(num: u32) -> Self {
        match num & 0b_11_u32 {
            0 => Self::INT16,
            1 => Self::INT32,
            2 => Self::FLOAT,
            3 => Self::DOUBLE,
            _ => Self::INT16,
        }
    }

    pub fn size(&self) -> u32 {
        match self {
            Self::INT16 => 2,
            Self::INT32 => 4,
            Self::FLOAT => 4,
            Self::DOUBLE => 8,
        }
    }

    pub fn read_to_float(&self, src: &[u8], dst: &mut [f32]) {
        match self {
            Self::INT16 => opj_j2k_read_int16_to_float(src, dst),
            Self::INT32 => opj_j2k_read_int32_to_float(src, dst),
            Self::FLOAT => opj_j2k_read_float32_to_float(src, dst),
            Self::DOUBLE => opj_j2k_read_float64_to_float(src, dst),
        }
    }

    pub fn read_to_int32(&self, src: &[u8], dst: &mut [i32]) {
        match self {
            Self::INT16 => opj_j2k_read_int16_to_int32(src, dst),
            Self::INT32 => opj_j2k_read_int32_to_int32(src, dst),
            Self::FLOAT => opj_j2k_read_float32_to_int32(src, dst),
            Self::DOUBLE => opj_j2k_read_float64_to_int32(src, dst),
        }
    }

    pub fn write_from_float(&self, src: &[f32], dst: &mut [u8]) {
        match self {
            Self::INT16 => opj_j2k_write_float_to_int16(src, dst),
            Self::INT32 => opj_j2k_write_float_to_int32(src, dst),
            Self::FLOAT => opj_j2k_write_float_to_float(src, dst),
            Self::DOUBLE => opj_j2k_write_float_to_float64(src, dst),
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Eq, PartialEq)]
pub(crate) enum ProgressionStep {
    Unknown = 0,
    Component = 67,
    Resolution = 82,
    Precinct = 80,
    Layer = 76,
}

impl ProgressionStep {
    pub fn as_byte(&self) -> u8 {
        match self {
            Self::Component => b'C',
            Self::Resolution => b'R',
            Self::Precinct => b'P',
            Self::Layer => b'L',
            Self::Unknown => 0,
        }
    }
}

#[derive(Copy, Clone, Eq, PartialEq)]
pub(crate) enum ProgressionOrder {
    Unknown = 0,
    CPRL,
    PCRL,
    RLCP,
    LRCP,
}

impl ProgressionOrder {
    pub fn from_c_enum(enum_prog: OPJ_PROG_ORDER) -> Self {
        match enum_prog {
            OPJ_CPRL => Self::CPRL,
            OPJ_PCRL => Self::PCRL,
            OPJ_RLCP => Self::RLCP,
            OPJ_LRCP => Self::LRCP,
            _ => Self::Unknown,
        }
    }

    pub fn get_order(&self) -> &'static [ProgressionStep] {
        use ProgressionStep::*;
        match self {
            Self::CPRL => &[Component, Precinct, Resolution, Layer],
            Self::PCRL => &[Precinct, Component, Resolution, Layer],
            Self::RLCP => &[Resolution, Layer, Component, Precinct],
            Self::LRCP => &[Layer, Resolution, Component, Precinct],
            Self::Unknown => &[],
        }
    }

    pub fn get_order_str(&self) -> &'static str {
        match self {
            Self::CPRL => "CPRL",
            Self::PCRL => "PCRL",
            Self::RLCP => "RLCP",
            Self::LRCP => "LRCP",
            Self::Unknown => "",
        }
    }

    pub fn get_step(&self, pos: i32) -> ProgressionStep {
        let steps = self.get_order();
        steps
            .get(pos as usize)
            .cloned()
            .unwrap_or(ProgressionStep::Unknown)
    }
}

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub(crate) enum J2KMarker {
    /// UNKNOWN marker value
    UNK(u32),
    /// SOC marker value
    SOC,
    /// SOT marker value
    SOT,
    /// SOD marker value
    SOD,
    /// EOC marker value
    EOC,
    /// CAP marker value
    CAP,
    /// SIZ marker value
    SIZ,
    /// COD marker value
    COD,
    /// COC marker value
    COC,
    /// CPF marker value
    CPF,
    /// RGN marker value
    RGN,
    /// QCD marker value
    QCD,
    /// QCC marker value
    QCC,
    /// POC marker value
    POC,
    /// TLM marker value
    TLM,
    /// PLM marker value
    PLM,
    /// PLT marker value
    PLT,
    /// PPM marker value
    PPM,
    /// PPT marker value
    PPT,
    /// SOP marker value
    SOP,
    /// EPH marker value
    EPH,
    /// CRG marker value
    CRG,
    /// COM marker value
    COM,
    /// CBD marker value
    CBD,
    /// MCC marker value
    MCC,
    /// MCT marker value
    MCT,
    /// MCO marker value
    MCO,
    /// EPC marker value (Part 11: JPEG 2000 for Wireless)
    #[cfg(feature = "jpwl")]
    EPC,
    /// EPB marker value (Part 11: JPEG 2000 for Wireless)
    #[cfg(feature = "jpwl")]
    EPB,
    /// ESD marker value (Part 11: JPEG 2000 for Wireless)
    #[cfg(feature = "jpwl")]
    ESD,
    /// RED marker value (Part 11: JPEG 2000 for Wireless)
    #[cfg(feature = "jpwl")]
    RED,
    /// SEC marker value (Part 8: Secure JPEG 2000)
    #[cfg(feature = "jpspec")]
    SEC,
    /// INSEC marker value (Part 8: Secure JPEG 2000)
    #[cfg(feature = "jpspec")]
    INSEC,
}

impl From<u32> for J2KMarker {
    fn from(num: u32) -> Self {
        match num {
            0xff4f => Self::SOC,
            0xff90 => Self::SOT,
            0xff93 => Self::SOD,
            0xffd9 => Self::EOC,
            0xff50 => Self::CAP,
            0xff51 => Self::SIZ,
            0xff52 => Self::COD,
            0xff53 => Self::COC,
            0xff59 => Self::CPF,
            0xff5e => Self::RGN,
            0xff5c => Self::QCD,
            0xff5d => Self::QCC,
            0xff5f => Self::POC,
            0xff55 => Self::TLM,
            0xff57 => Self::PLM,
            0xff58 => Self::PLT,
            0xff60 => Self::PPM,
            0xff61 => Self::PPT,
            0xff91 => Self::SOP,
            0xff92 => Self::EPH,
            0xff63 => Self::CRG,
            0xff64 => Self::COM,
            0xff78 => Self::CBD,
            0xff75 => Self::MCC,
            0xff74 => Self::MCT,
            0xff77 => Self::MCO,
            #[cfg(feature = "jpwl")]
            0xff68 => Self::EPC,
            #[cfg(feature = "jpwl")]
            0xff66 => Self::EPB,
            #[cfg(feature = "jpwl")]
            0xff67 => Self::ESD,
            #[cfg(feature = "jpwl")]
            0xff69 => Self::RED,
            #[cfg(feature = "jpspec")]
            0xff65 => Self::SEC,
            #[cfg(feature = "jpspec")]
            0xff94 => Self::INSEC,
            num => Self::UNK(num),
        }
    }
}

impl J2KMarker {
    pub fn from_buffer(p_buffer: *const OPJ_BYTE) -> Self {
        let mut marker: OPJ_UINT32 = 0;
        /* Read 2 bytes as the new marker ID */
        opj_read_bytes(p_buffer, &mut marker, 2 as OPJ_UINT32);
        Self::from(marker)
    }

    pub fn as_u32(&self) -> u32 {
        match self {
            Self::SOC => 0xff4f,
            Self::SOT => 0xff90,
            Self::SOD => 0xff93,
            Self::EOC => 0xffd9,
            Self::CAP => 0xff50,
            Self::SIZ => 0xff51,
            Self::COD => 0xff52,
            Self::COC => 0xff53,
            Self::CPF => 0xff59,
            Self::RGN => 0xff5e,
            Self::QCD => 0xff5c,
            Self::QCC => 0xff5d,
            Self::POC => 0xff5f,
            Self::TLM => 0xff55,
            Self::PLM => 0xff57,
            Self::PLT => 0xff58,
            Self::PPM => 0xff60,
            Self::PPT => 0xff61,
            Self::SOP => 0xff91,
            Self::EPH => 0xff92,
            Self::CRG => 0xff63,
            Self::COM => 0xff64,
            Self::CBD => 0xff78,
            Self::MCC => 0xff75,
            Self::MCT => 0xff74,
            Self::MCO => 0xff77,
            #[cfg(feature = "jpwl")]
            Self::EPC => 0xff68,
            #[cfg(feature = "jpwl")]
            Self::EPB => 0xff66,
            #[cfg(feature = "jpwl")]
            Self::ESD => 0xff67,
            #[cfg(feature = "jpwl")]
            Self::RED => 0xff69,
            #[cfg(feature = "jpspec")]
            Self::SEC => 0xff65,
            #[cfg(feature = "jpspec")]
            Self::INSEC => 0xff94,
            Self::UNK(num) => *num,
        }
    }

    pub fn is_invalid(&self) -> bool {
        self.as_u32() < 0xff00u32
    }

    pub fn is_unknown(&self) -> bool {
        match self {
            Self::UNK(_) => true,
            _ => false,
        }
    }

    pub fn states(&self) -> J2KState {
        match self {
            Self::SOT => J2KState::MH | J2KState::TPHSOT,
            Self::COD => J2KState::MH | J2KState::TPH,
            Self::COC => J2KState::MH | J2KState::TPH,
            Self::RGN => J2KState::MH | J2KState::TPH,
            Self::QCD => J2KState::MH | J2KState::TPH,
            Self::QCC => J2KState::MH | J2KState::TPH,
            Self::POC => J2KState::MH | J2KState::TPH,
            Self::SIZ => J2KState::MHSIZ,
            Self::TLM => J2KState::MH,
            Self::PLM => J2KState::MH,
            Self::PLT => J2KState::TPH,
            Self::PPM => J2KState::MH,
            Self::PPT => J2KState::TPH,
            Self::SOP => J2KState::NONE,
            Self::CRG => J2KState::MH,
            Self::COM => J2KState::MH | J2KState::TPH,
            Self::MCT => J2KState::MH | J2KState::TPH,
            Self::CBD => J2KState::MH,
            Self::CAP => J2KState::MH,
            Self::CPF => J2KState::MH,
            Self::MCC => J2KState::MH | J2KState::TPH,
            Self::MCO => J2KState::MH | J2KState::TPH,
            #[cfg(feature = "jpwl")]
            Self::EPC => J2KState::MH | J2KState::TPH,
            #[cfg(feature = "jpwl")]
            Self::EPB => J2KState::MH | J2KState::TPH,
            #[cfg(feature = "jpwl")]
            Self::ESD => J2KState::MH | J2KState::TPH,
            #[cfg(feature = "jpwl")]
            Self::RED => J2KState::MH | J2KState::TPH,
            #[cfg(feature = "jpspec")]
            Self::SEC => J2K_DEC_STATE_MH,
            #[cfg(feature = "jpspec")]
            Self::INSEC => J2KState::NONE,

            _ => J2KState::MH | J2KState::TPH,
        }
    }

    pub fn handler(
        &self,
        p_j2k: &mut opj_j2k,
        p_header_data: *mut OPJ_BYTE,
        p_header_size: OPJ_UINT32,
        p_manager: &mut opj_event_mgr,
    ) -> OPJ_BOOL {
        match self {
            Self::SOT => opj_j2k_read_sot(p_j2k, p_header_data, p_header_size, p_manager),
            Self::COD => opj_j2k_read_cod(p_j2k, p_header_data, p_header_size, p_manager),
            Self::COC => opj_j2k_read_coc(p_j2k, p_header_data, p_header_size, p_manager),
            Self::RGN => opj_j2k_read_rgn(p_j2k, p_header_data, p_header_size, p_manager),
            Self::QCD => opj_j2k_read_qcd(p_j2k, p_header_data, p_header_size, p_manager),
            Self::QCC => opj_j2k_read_qcc(p_j2k, p_header_data, p_header_size, p_manager),
            Self::POC => opj_j2k_read_poc(p_j2k, p_header_data, p_header_size, p_manager),
            Self::SIZ => opj_j2k_read_siz(p_j2k, p_header_data, p_header_size, p_manager),
            Self::TLM => opj_j2k_read_tlm(p_j2k, p_header_data, p_header_size, p_manager),
            Self::PLM => opj_j2k_read_plm(p_j2k, p_header_data, p_header_size, p_manager),
            Self::PLT => opj_j2k_read_plt(p_j2k, p_header_data, p_header_size, p_manager),
            Self::PPM => opj_j2k_read_ppm(p_j2k, p_header_data, p_header_size, p_manager),
            Self::PPT => opj_j2k_read_ppt(p_j2k, p_header_data, p_header_size, p_manager),
            Self::CRG => opj_j2k_read_crg(p_j2k, p_header_data, p_header_size, p_manager),
            Self::COM => opj_j2k_read_com(p_j2k, p_header_data, p_header_size, p_manager),
            Self::MCT => opj_j2k_read_mct(p_j2k, p_header_data, p_header_size, p_manager),
            Self::CBD => opj_j2k_read_cbd(p_j2k, p_header_data, p_header_size, p_manager),
            Self::CAP => opj_j2k_read_cap(p_j2k, p_header_data, p_header_size, p_manager),
            Self::CPF => opj_j2k_read_cpf(p_j2k, p_header_data, p_header_size, p_manager),
            Self::MCC => opj_j2k_read_mcc(p_j2k, p_header_data, p_header_size, p_manager),
            Self::MCO => opj_j2k_read_mco(p_j2k, p_header_data, p_header_size, p_manager),
            #[cfg(feature = "jpwl")]
            Self::EPC => opj_j2k_read_epc(p_j2k, p_header_data, p_header_size, p_manager),
            #[cfg(feature = "jpwl")]
            Self::EPB => opj_j2k_read_epb(p_j2k, p_header_data, p_header_size, p_manager),
            #[cfg(feature = "jpwl")]
            Self::ESD => opj_j2k_read_esd(p_j2k, p_header_data, p_header_size, p_manager),
            #[cfg(feature = "jpwl")]
            Self::RED => opj_j2k_read_red(p_j2k, p_header_data, p_header_size, p_manager),
            #[cfg(feature = "jpspec")]
            Self::SEC => opj_j2k_read_sec(p_j2k, p_header_data, p_header_size, p_manager),
            #[cfg(feature = "jpspec")]
            Self::INSEC => opj_j2k_read_insec(p_j2k, p_header_data, p_header_size, p_manager),
            _ => {
                // No handler for this marker.
                event_msg!(
                    &mut *p_manager,
                    EVT_ERROR,
                    "No handler for unknown marker.\n",
                );
                0i32
            }
        }
    }
}
