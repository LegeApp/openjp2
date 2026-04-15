use crate::coders::bio::{BioReader, BioWriter};
use crate::openjpeg::*;

/// Write a comma code (unary: n ones followed by a zero).
pub(crate) fn opj_t2_putcommacode(bio: &mut BioWriter<'_>, n: OPJ_INT32) {
    for _ in 0..n {
        bio.putbit(1);
    }
    bio.putbit(0);
}

/// Read a comma code (count ones until a zero bit).
pub(crate) fn opj_t2_getcommacode(bio: &mut BioReader<'_>) -> OPJ_UINT32 {
    let mut n = 0u32;
    while bio.read(1) != 0 {
        n += 1;
    }
    n
}

/// Variable-length code for signalling delta Zil (truncation point).
pub(crate) fn opj_t2_putnumpasses(bio: &mut BioWriter<'_>, n: OPJ_UINT32) {
    if n == 1 {
        bio.putbit(0);
    } else if n == 2 {
        bio.write(2, 2);
    } else if n <= 5 {
        bio.write(0xc | n.wrapping_sub(3), 4);
    } else if n <= 36 {
        bio.write(0x1e0 | n.wrapping_sub(6), 9);
    } else if n <= 164 {
        bio.write(0xff80 | n.wrapping_sub(37), 16);
    }
}

/// Read the variable-length num-passes code.
pub(crate) fn opj_t2_getnumpasses(bio: &mut BioReader<'_>) -> OPJ_UINT32 {
    if bio.read(1) == 0 {
        return 1;
    }
    if bio.read(1) == 0 {
        return 2;
    }
    let n = bio.read(2);
    if n != 3 {
        return 3u32.wrapping_add(n);
    }
    let n = bio.read(5);
    if n != 31 {
        return 6u32.wrapping_add(n);
    }
    37u32.wrapping_add(bio.read(7))
}
