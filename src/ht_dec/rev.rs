use core::marker::PhantomData;

use super::helpers::read_le_uint32;
use super::types::rev_struct_t;
use crate::openjpeg::*;

pub(super) fn rev_read(mut vlcp: *mut rev_struct_t) {
    unsafe {
        let mut val: OPJ_UINT32 = 0;
        let mut tmp: OPJ_UINT32 = 0;
        let mut bits: OPJ_UINT32 = 0;
        let mut unstuff: OPJ_BOOL = 0;
        //process 4 bytes at a time
        if (*vlcp).bits > 32u32 {
            // if there are more than 32 bits in tmp, then
            return;
            // reading 32 bits can overflow vlcp->tmp
        }
        val = 0 as OPJ_UINT32;
        //the next line (the if statement) needs to be tested first
        if (*vlcp).size > 3i32 {
            // if there are more than 3 bytes left in VLC
            // (vlcp->data - 3) move pointer back to read 32 bits at once
            val = read_le_uint32((*vlcp).data.offset(-3) as *const core::ffi::c_void); // then read 32 bits
                                                                                       // reduce available byte by 4
            (*vlcp).data = (*vlcp).data.offset(-4); // move data pointer back by 4
            (*vlcp).size -= 4i32
        } else if (*vlcp).size > 0i32 {
            // 4 or less
            let mut i = 24i32; // read one byte at a time
            while (*vlcp).size > 0i32 {
                let fresh3 = (*vlcp).data; // put byte in its correct location
                (*vlcp).data = (*vlcp).data.offset(-1);
                let mut v = *fresh3 as OPJ_UINT32;
                val |= v << i;
                (*vlcp).size -= 1;
                i -= 8i32
            }
        }
        //accumulate in tmp, number of bits in tmp are stored in bits
        tmp = val >> 24i32; //start with the MSB byte
                            // test unstuff (previous byte is >0x8F), and this byte is 0x7F
        bits = (8u32).wrapping_sub(
            if (*vlcp).unstuff != 0 && val >> 24i32 & 0x7fu32 == 0x7fu32 {
                1u32
            } else {
                0u32
            },
        ); //this is for the next byte
        unstuff = (val >> 24i32 > 0x8fu32) as core::ffi::c_int; //process the next byte
        tmp |= (val >> 16i32 & 0xffu32) << bits;
        bits = (bits as core::ffi::c_uint).wrapping_add((8u32).wrapping_sub(
            if unstuff != 0 && val >> 16i32 & 0x7fu32 == 0x7fu32 {
                1u32
            } else {
                0u32
            },
        )) as OPJ_UINT32;
        unstuff = (val >> 16i32 & 0xffu32 > 0x8fu32) as core::ffi::c_int;
        tmp |= (val >> 8i32 & 0xffu32) << bits;
        bits = (bits as core::ffi::c_uint).wrapping_add((8u32).wrapping_sub(
            if unstuff != 0 && val >> 8i32 & 0x7fu32 == 0x7fu32 {
                1u32
            } else {
                0u32
            },
        )) as OPJ_UINT32;
        unstuff = (val >> 8i32 & 0xffu32 > 0x8fu32) as core::ffi::c_int;
        tmp |= (val & 0xffu32) << bits;
        bits = (bits as core::ffi::c_uint).wrapping_add((8u32).wrapping_sub(
            if unstuff != 0 && val & 0x7fu32 == 0x7fu32 {
                1u32
            } else {
                0u32
            },
        )) as OPJ_UINT32;
        unstuff = (val & 0xffu32 > 0x8fu32) as core::ffi::c_int;
        // now move the read and unstuffed bits into vlcp->tmp
        (*vlcp).tmp |= (tmp as OPJ_UINT64) << (*vlcp).bits;
        (*vlcp).bits = ((*vlcp).bits as core::ffi::c_uint).wrapping_add(bits) as OPJ_UINT32;
        (*vlcp).unstuff = unstuff;
        // this for the next read
    }
}
//* ***********************************************************************/
/* * @brief Initiates the rev_struct_t structure and reads a few bytes to
 *         move the read address to multiple of 4
 *
 *  There is another similar rev_init_mrp subroutine.  The difference is
 *  that this one, rev_init, discards the first 12 bits (they have the
 *  sum of the lengths of VLC and MEL segments), and first unstuff depends
 *  on first 4 bits.
 *
 *  @param [in]  vlcp is a pointer to rev_struct_t structure
 *  @param [in]  data is a pointer to byte at the start of the cleanup pass
 *  @param [in]  lcup is the length of MagSgn+MEL+VLC segments
 *  @param [in]  scup is the length of MEL+VLC segments
 */
pub(super) fn rev_init(
    mut vlcp: *mut rev_struct_t,
    mut data: *mut OPJ_UINT8,
    mut lcup: core::ffi::c_int,
    mut scup: core::ffi::c_int,
) {
    unsafe {
        let mut d: OPJ_UINT32 = 0;
        let mut num: core::ffi::c_int = 0;
        let mut tnum: core::ffi::c_int = 0;
        let mut i: core::ffi::c_int = 0;
        //first byte has only the upper 4 bits
        (*vlcp).data = data.offset(lcup as isize).offset(-2);
        //size can not be larger than this, in fact it should be smaller
        (*vlcp).size = scup - 2i32; // read one byte (this is a half byte)
        let fresh4 = (*vlcp).data; // both initialize and set
        (*vlcp).data = (*vlcp).data.offset(-1); //check standard
        d = *fresh4 as OPJ_UINT32; //this is useful for the next byte
        (*vlcp).tmp = (d >> 4i32) as OPJ_UINT64;
        (*vlcp).bits = (4i32 - ((*vlcp).tmp & 7u64 == 7u64) as core::ffi::c_int) as OPJ_UINT32;
        (*vlcp).unstuff = (d | 0xfu32 > 0x8fu32) as core::ffi::c_int;
        //This code is designed for an architecture that read address should
        // align to the read size (address multiple of 4 if read size is 4)
        //These few lines take care of the case where data is not at a multiple
        // of 4 boundary. It reads 1,2,3 up to 4 bytes from the VLC bitstream.
        // To read 32 bits, read from (vlcp->data - 3)
        num = 1i32 + ((*vlcp).data as usize & 0x3) as core::ffi::c_int;
        tnum = if num < (*vlcp).size {
            num
        } else {
            (*vlcp).size
        };
        i = 0i32;
        while i < tnum {
            let mut d_0: OPJ_UINT64 = 0;
            let mut d_bits: OPJ_UINT32 = 0;
            // for next byte
            let fresh5 = (*vlcp).data; // read one byte and move read pointer
            (*vlcp).data = (*vlcp).data.offset(-1);
            d_0 = *fresh5 as OPJ_UINT64;
            d_bits = (8u32).wrapping_sub(if (*vlcp).unstuff != 0 && d_0 & 0x7fu64 == 0x7fu64 {
                1u32
            } else {
                0u32
            });
            (*vlcp).tmp |= d_0 << (*vlcp).bits;
            (*vlcp).bits = ((*vlcp).bits as core::ffi::c_uint).wrapping_add(d_bits) as OPJ_UINT32;
            (*vlcp).unstuff = (d_0 > 0x8fu64) as core::ffi::c_int;
            i += 1
        }
        (*vlcp).size -= tnum;
        rev_read(vlcp);
        //check if the last byte was >0x8F (unstuff == true) and this is 0x7F
        // move data to vlcp->tmp
        // read another 32 buts
    }
}
//* ***********************************************************************/
/* * @brief Retrieves 32 bits from the head of a rev_struct structure
 *
 *  By the end of this call, vlcp->tmp must have no less than 33 bits
 *
 *  @param [in]  vlcp is a pointer to rev_struct structure
 */
pub(super) fn rev_fetch(mut vlcp: *mut rev_struct_t) -> OPJ_UINT32 {
    unsafe {
        if (*vlcp).bits < 32u32 {
            // if there are less then 32 bits, read more
            rev_read(vlcp); // read 32 bits, but unstuffing might reduce this
            if (*vlcp).bits < 32u32 {
                // if there is still space in vlcp->tmp for 32 bits
                rev_read(vlcp);
                // read another 32
            }
        }
        (*vlcp).tmp as OPJ_UINT32
        // return the head (bottom-most) of vlcp->tmp
    }
}
//* ***********************************************************************/
/* * @brief Consumes num_bits from a rev_struct structure
 *
 *  @param [in]  vlcp is a pointer to rev_struct structure
 *  @param [in]  num_bits is the number of bits to be removed
 */
pub(super) fn rev_advance(mut vlcp: *mut rev_struct_t, mut num_bits: OPJ_UINT32) -> OPJ_UINT32 {
    unsafe {
        assert!(num_bits <= (*vlcp).bits); // remove bits
        (*vlcp).tmp >>= num_bits; // decrement the number of bits
        (*vlcp).bits = ((*vlcp).bits as core::ffi::c_uint).wrapping_sub(num_bits) as OPJ_UINT32;
        (*vlcp).tmp as OPJ_UINT32
    }
}
//* ***********************************************************************/
/* * @brief Reads and unstuffs from rev_struct
 *
 *  This is different than rev_read in that this fills in zeros when the
 *  the available data is consumed.  The other does not care about the
 *  values when all data is consumed.
 *
 *  See rev_read for more information about unstuffing
 *
 *  @param [in]  mrp is a pointer to rev_struct structure
 */
pub(super) fn rev_read_mrp(mut mrp: *mut rev_struct_t) {
    unsafe {
        let mut val: OPJ_UINT32 = 0;
        let mut tmp: OPJ_UINT32 = 0;
        let mut bits: OPJ_UINT32 = 0;
        let mut unstuff: OPJ_BOOL = 0;
        //process 4 bytes at a time
        if (*mrp).bits > 32u32 {
            return;
        }
        val = 0 as OPJ_UINT32;
        if (*mrp).size > 3i32 {
            // If there are 3 byte or more
            // (mrp->data - 3) move pointer back to read 32 bits at once
            val = read_le_uint32((*mrp).data.offset(-3) as *const core::ffi::c_void); // read 32 bits
                                                                                      // reduce count
            (*mrp).data = (*mrp).data.offset(-4); // move back pointer
            (*mrp).size -= 4i32
        } else if (*mrp).size > 0i32 {
            let mut i = 24i32; // read one byte at a time
            while (*mrp).size > 0i32 {
                let fresh6 = (*mrp).data; // put byte in its correct location
                (*mrp).data = (*mrp).data.offset(-1);
                let mut v = *fresh6 as OPJ_UINT32;
                val |= v << i;
                (*mrp).size -= 1;
                i -= 8i32
            }
        }
        //accumulate in tmp, and keep count in bits
        tmp = val >> 24i32;
        //test if the last byte > 0x8F (unstuff must be true) and this is 0x7F
        bits = (8u32).wrapping_sub(
            if (*mrp).unstuff != 0 && val >> 24i32 & 0x7fu32 == 0x7fu32 {
                1u32
            } else {
                0u32
            },
        );
        unstuff = (val >> 24i32 > 0x8fu32) as core::ffi::c_int;
        //process the next byte
        tmp |= (val >> 16i32 & 0xffu32) << bits; // move data to mrp pointer
        bits = (bits as core::ffi::c_uint).wrapping_add((8u32).wrapping_sub(
            if unstuff != 0 && val >> 16i32 & 0x7fu32 == 0x7fu32 {
                1u32
            } else {
                0u32
            },
        )) as OPJ_UINT32;
        unstuff = (val >> 16i32 & 0xffu32 > 0x8fu32) as core::ffi::c_int;
        tmp |= (val >> 8i32 & 0xffu32) << bits;
        bits = (bits as core::ffi::c_uint).wrapping_add((8u32).wrapping_sub(
            if unstuff != 0 && val >> 8i32 & 0x7fu32 == 0x7fu32 {
                1u32
            } else {
                0u32
            },
        )) as OPJ_UINT32;
        unstuff = (val >> 8i32 & 0xffu32 > 0x8fu32) as core::ffi::c_int;
        tmp |= (val & 0xffu32) << bits;
        bits = (bits as core::ffi::c_uint).wrapping_add((8u32).wrapping_sub(
            if unstuff != 0 && val & 0x7fu32 == 0x7fu32 {
                1u32
            } else {
                0u32
            },
        )) as OPJ_UINT32;
        unstuff = (val & 0xffu32 > 0x8fu32) as core::ffi::c_int;
        (*mrp).tmp |= (tmp as OPJ_UINT64) << (*mrp).bits;
        (*mrp).bits = ((*mrp).bits as core::ffi::c_uint).wrapping_add(bits) as OPJ_UINT32;
        (*mrp).unstuff = unstuff;
        // next byte
    }
}
//* ***********************************************************************/
/* * @brief Initialized rev_struct structure for MRP segment, and reads
 *         a number of bytes such that the next 32 bits read are from
 *         an address that is a multiple of 4. Note this is designed for
 *         an architecture that read size must be compatible with the
 *         alignment of the read address
 *
 *  There is another similar subroutine rev_init.  This subroutine does
 *  NOT skip the first 12 bits, and starts with unstuff set to true.
 *
 *  @param [in]  mrp is a pointer to rev_struct structure
 *  @param [in]  data is a pointer to byte at the start of the cleanup pass
 *  @param [in]  lcup is the length of MagSgn+MEL+VLC segments
 *  @param [in]  len2 is the length of SPP+MRP segments
 */
pub(super) fn rev_init_mrp(
    mut mrp: *mut rev_struct_t,
    mut data: *mut OPJ_UINT8,
    mut lcup: core::ffi::c_int,
    mut len2: core::ffi::c_int,
) {
    unsafe {
        let mut num: core::ffi::c_int = 0;
        let mut i: core::ffi::c_int = 0;
        (*mrp).data = data.offset(lcup as isize).offset(len2 as isize).offset(-1);
        (*mrp).size = len2;
        (*mrp).unstuff = 1i32;
        (*mrp).bits = 0 as OPJ_UINT32;
        (*mrp).tmp = 0 as OPJ_UINT64;
        //This code is designed for an architecture that read address should
        // align to the read size (address multiple of 4 if read size is 4)
        //These few lines take care of the case where data is not at a multiple
        // of 4 boundary.  It reads 1,2,3 up to 4 bytes from the MRP stream
        num = 1i32 + ((*mrp).data as usize & 0x3) as core::ffi::c_int;
        i = 0i32;
        while i < num {
            let mut d: OPJ_UINT64 = 0;
            let mut d_bits: OPJ_UINT32 = 0;
            // for next byte
            let fresh7 = (*mrp).size;
            (*mrp).size -= 1;
            d = if fresh7 > 0i32 {
                let fresh8 = (*mrp).data;
                (*mrp).data = (*mrp).data.offset(-1);
                *fresh8 as core::ffi::c_int
            } else {
                0i32
            } as OPJ_UINT64;
            d_bits = (8u32).wrapping_sub(if (*mrp).unstuff != 0 && d & 0x7fu64 == 0x7fu64 {
                1u32
            } else {
                0u32
            });
            (*mrp).tmp |= d << (*mrp).bits;
            (*mrp).bits = ((*mrp).bits as core::ffi::c_uint).wrapping_add(d_bits) as OPJ_UINT32;
            (*mrp).unstuff = (d > 0x8fu64) as core::ffi::c_int;
            i += 1
        }
        rev_read_mrp(mrp);
    }
}
//read a byte, 0 if no more data
//check if unstuffing is needed
// move data to vlcp->tmp
//* ***********************************************************************/
/* * @brief Retrieves 32 bits from the head of a rev_struct structure
 *
 *  By the end of this call, mrp->tmp must have no less than 33 bits
 *
 *  @param [in]  mrp is a pointer to rev_struct structure
 */
pub(super) fn rev_fetch_mrp(mut mrp: *mut rev_struct_t) -> OPJ_UINT32 {
    unsafe {
        if (*mrp).bits < 32u32 {
            // if there are less than 32 bits in mrp->tmp
            rev_read_mrp(mrp); // read 30-32 bits from mrp
            if (*mrp).bits < 32u32 {
                // if there is a space of 32 bits
                rev_read_mrp(mrp);
                // read more
            }
        }
        (*mrp).tmp as OPJ_UINT32
        // return the head of mrp->tmp
    }
}
//* ***********************************************************************/
/* * @brief Consumes num_bits from a rev_struct structure
 *
 *  @param [in]  mrp is a pointer to rev_struct structure
 *  @param [in]  num_bits is the number of bits to be removed
 */
pub(super) fn rev_advance_mrp(mut mrp: *mut rev_struct_t, mut num_bits: OPJ_UINT32) -> OPJ_UINT32 {
    unsafe {
        assert!(num_bits <= (*mrp).bits); // discard the lowest num_bits bits
        (*mrp).tmp >>= num_bits;
        (*mrp).bits = ((*mrp).bits as core::ffi::c_uint).wrapping_sub(num_bits) as OPJ_UINT32;
        (*mrp).tmp as OPJ_UINT32
        // return data after consumption
    }
}

#[derive(Debug, Clone, Copy)]
pub enum ReverseFillMode {
    DontCare,
    ZeroFill,
}

/// Reverse-growing bit reader (VLC / MRP) — wraps `rev_struct_t` until full slice port.
pub struct ReverseBitReader<'a> {
    pub vlc: rev_struct_t,
    pub mrp: rev_struct_t,
    pub fill_mode: ReverseFillMode,
    _p: PhantomData<&'a [u8]>,
}

impl<'a> ReverseBitReader<'a> {
    pub fn new_uninit() -> Self {
        Self {
            vlc: rev_struct_t {
                data: core::ptr::null_mut(),
                tmp: 0,
                bits: 0,
                size: 0,
                unstuff: 0,
            },
            mrp: rev_struct_t {
                data: core::ptr::null_mut(),
                tmp: 0,
                bits: 0,
                size: 0,
                unstuff: 0,
            },
            fill_mode: ReverseFillMode::DontCare,
            _p: PhantomData,
        }
    }
}
