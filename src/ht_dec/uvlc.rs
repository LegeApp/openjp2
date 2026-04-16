use crate::openjpeg::*;

const UVLC_DEC_TABLE: [OPJ_UINT8; 8] = [
    (3i32 | (5i32) << 2i32 | (5i32) << 5i32) as OPJ_UINT8,
    (1i32 | (1i32) << 5i32) as OPJ_UINT8,
    (2i32 | (2i32) << 5i32) as OPJ_UINT8,
    (1i32 | (1i32) << 5i32) as OPJ_UINT8,
    (3i32 | (1i32) << 2i32 | (3i32) << 5i32) as OPJ_UINT8,
    (1i32 | (1i32) << 5i32) as OPJ_UINT8,
    (2i32 | (2i32) << 5i32) as OPJ_UINT8,
    (1i32 | (1i32) << 5i32) as OPJ_UINT8,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UvlcPair {
    pub u0: u32,
    pub u1: u32,
    pub consumed_bits: u32,
}

/// Decode initial-line UVLC (same semantics as the former out-pointer API).
pub fn decode_init_uvlc_pair(mut vlc: OPJ_UINT32, mode: OPJ_UINT32) -> UvlcPair {
    let mut consumed_bits: OPJ_UINT32 = 0;
    let (u0, u1) = if mode == 0u32 {
        (1u32, 1u32)
    } else if mode <= 2u32 {
        let mut d: OPJ_UINT32 = UVLC_DEC_TABLE[(vlc & 0x7u32) as usize] as OPJ_UINT32;
        vlc >>= d & 0x3u32;
        consumed_bits = (consumed_bits as core::ffi::c_uint).wrapping_add(d & 0x3u32) as OPJ_UINT32;
        let suffix_len: OPJ_UINT32 = d >> 2i32 & 0x7u32;
        consumed_bits = (consumed_bits as core::ffi::c_uint).wrapping_add(suffix_len) as OPJ_UINT32;
        d = (d >> 5i32).wrapping_add(vlc & ((1u32) << suffix_len).wrapping_sub(1u32));
        let u0 = if mode == 1u32 {
            d.wrapping_add(1u32)
        } else {
            1u32
        };
        let u1 = if mode == 1u32 {
            1u32
        } else {
            d.wrapping_add(1u32)
        };
        (u0, u1)
    } else if mode == 3u32 {
        let mut d1 = UVLC_DEC_TABLE[(vlc & 0x7u32) as usize] as OPJ_UINT32;
        vlc >>= d1 & 0x3u32;
        consumed_bits =
            (consumed_bits as core::ffi::c_uint).wrapping_add(d1 & 0x3u32) as OPJ_UINT32;
        if d1 & 0x3u32 > 2u32 {
            let mut suffix_len_0: OPJ_UINT32 = 0;
            let u1 = (vlc & 1u32).wrapping_add(1u32).wrapping_add(1u32);
            consumed_bits = consumed_bits.wrapping_add(1);
            vlc >>= 1i32;
            suffix_len_0 = d1 >> 2i32 & 0x7u32;
            consumed_bits =
                (consumed_bits as core::ffi::c_uint).wrapping_add(suffix_len_0) as OPJ_UINT32;
            d1 = (d1 >> 5i32).wrapping_add(vlc & ((1u32) << suffix_len_0).wrapping_sub(1u32));
            let u0 = d1.wrapping_add(1u32);
            (u0, u1)
        } else {
            let mut d2: OPJ_UINT32 = UVLC_DEC_TABLE[(vlc & 0x7u32) as usize] as OPJ_UINT32;
            vlc >>= d2 & 0x3u32;
            consumed_bits =
                (consumed_bits as core::ffi::c_uint).wrapping_add(d2 & 0x3u32) as OPJ_UINT32;
            let mut suffix_len_1: OPJ_UINT32 = d1 >> 2i32 & 0x7u32;
            consumed_bits =
                (consumed_bits as core::ffi::c_uint).wrapping_add(suffix_len_1) as OPJ_UINT32;
            d1 = (d1 >> 5i32).wrapping_add(vlc & ((1u32) << suffix_len_1).wrapping_sub(1u32));
            let u0 = d1.wrapping_add(1u32);
            vlc >>= suffix_len_1;
            suffix_len_1 = d2 >> 2i32 & 0x7u32;
            consumed_bits =
                (consumed_bits as core::ffi::c_uint).wrapping_add(suffix_len_1) as OPJ_UINT32;
            d2 = (d2 >> 5i32).wrapping_add(vlc & ((1u32) << suffix_len_1).wrapping_sub(1u32));
            let u1 = d2.wrapping_add(1u32);
            (u0, u1)
        }
    } else if mode == 4u32 {
        let mut d1_0: OPJ_UINT32 = UVLC_DEC_TABLE[(vlc & 0x7u32) as usize] as OPJ_UINT32;
        vlc >>= d1_0 & 0x3u32;
        consumed_bits =
            (consumed_bits as core::ffi::c_uint).wrapping_add(d1_0 & 0x3u32) as OPJ_UINT32;
        let mut d2_0: OPJ_UINT32 = UVLC_DEC_TABLE[(vlc & 0x7u32) as usize] as OPJ_UINT32;
        vlc >>= d2_0 & 0x3u32;
        consumed_bits =
            (consumed_bits as core::ffi::c_uint).wrapping_add(d2_0 & 0x3u32) as OPJ_UINT32;
        let mut suffix_len_2: OPJ_UINT32 = d1_0 >> 2i32 & 0x7u32;
        consumed_bits =
            (consumed_bits as core::ffi::c_uint).wrapping_add(suffix_len_2) as OPJ_UINT32;
        d1_0 = (d1_0 >> 5i32).wrapping_add(vlc & ((1u32) << suffix_len_2).wrapping_sub(1u32));
        let u0 = d1_0.wrapping_add(3u32);
        vlc >>= suffix_len_2;
        suffix_len_2 = d2_0 >> 2i32 & 0x7u32;
        consumed_bits =
            (consumed_bits as core::ffi::c_uint).wrapping_add(suffix_len_2) as OPJ_UINT32;
        d2_0 = (d2_0 >> 5i32).wrapping_add(vlc & ((1u32) << suffix_len_2).wrapping_sub(1u32));
        let u1 = d2_0.wrapping_add(3u32);
        (u0, u1)
    } else {
        (0, 0)
    };
    UvlcPair {
        u0,
        u1,
        consumed_bits,
    }
}

/// Decode non-initial UVLC (same semantics as the former out-pointer API).
pub fn decode_noninit_uvlc_pair(mut vlc: OPJ_UINT32, mode: OPJ_UINT32) -> UvlcPair {
    let mut consumed_bits: OPJ_UINT32 = 0;
    let (u0, u1) = if mode == 0u32 {
        (1u32, 1u32)
    } else if mode <= 2u32 {
        let mut d: OPJ_UINT32 = UVLC_DEC_TABLE[(vlc & 0x7u32) as usize] as OPJ_UINT32;
        vlc >>= d & 0x3u32;
        consumed_bits = (consumed_bits as core::ffi::c_uint).wrapping_add(d & 0x3u32) as OPJ_UINT32;
        let suffix_len: OPJ_UINT32 = d >> 2i32 & 0x7u32;
        consumed_bits = (consumed_bits as core::ffi::c_uint).wrapping_add(suffix_len) as OPJ_UINT32;
        d = (d >> 5i32).wrapping_add(vlc & ((1u32) << suffix_len).wrapping_sub(1u32));
        let u0 = if mode == 1u32 {
            d.wrapping_add(1u32)
        } else {
            1u32
        };
        let u1 = if mode == 1u32 {
            1u32
        } else {
            d.wrapping_add(1u32)
        };
        (u0, u1)
    } else if mode == 3u32 {
        let mut d1: OPJ_UINT32 = UVLC_DEC_TABLE[(vlc & 0x7u32) as usize] as OPJ_UINT32;
        vlc >>= d1 & 0x3u32;
        consumed_bits =
            (consumed_bits as core::ffi::c_uint).wrapping_add(d1 & 0x3u32) as OPJ_UINT32;
        let mut d2: OPJ_UINT32 = UVLC_DEC_TABLE[(vlc & 0x7u32) as usize] as OPJ_UINT32;
        vlc >>= d2 & 0x3u32;
        consumed_bits =
            (consumed_bits as core::ffi::c_uint).wrapping_add(d2 & 0x3u32) as OPJ_UINT32;
        let mut suffix_len_0: OPJ_UINT32 = d1 >> 2i32 & 0x7u32;
        consumed_bits =
            (consumed_bits as core::ffi::c_uint).wrapping_add(suffix_len_0) as OPJ_UINT32;
        d1 = (d1 >> 5i32).wrapping_add(vlc & ((1u32) << suffix_len_0).wrapping_sub(1u32));
        let u0 = d1.wrapping_add(1u32);
        vlc >>= suffix_len_0;
        suffix_len_0 = d2 >> 2i32 & 0x7u32;
        consumed_bits =
            (consumed_bits as core::ffi::c_uint).wrapping_add(suffix_len_0) as OPJ_UINT32;
        d2 = (d2 >> 5i32).wrapping_add(vlc & ((1u32) << suffix_len_0).wrapping_sub(1u32));
        let u1 = d2.wrapping_add(1u32);
        (u0, u1)
    } else {
        (0, 0)
    };
    UvlcPair {
        u0,
        u1,
        consumed_bits,
    }
}
