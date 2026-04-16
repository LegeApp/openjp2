use core::marker::PhantomData;

use super::helpers::read_le_uint32;
use super::types::frwd_struct_t;
use crate::openjpeg::*;

pub(super) fn frwd_read(mut msp: *mut frwd_struct_t) {
    unsafe {
        let mut val: OPJ_UINT32 = 0; // assert that there is a space for 32 bits
        let mut bits: OPJ_UINT32 = 0; // read 32 bits
        let mut t: OPJ_UINT32 = 0;
        let mut unstuff: OPJ_BOOL = 0;
        assert!((*msp).bits <= 32u32);
        val = 0u32;
        if (*msp).size > 3i32 {
            val = read_le_uint32((*msp).data as *const core::ffi::c_void);
            // reduce size
            (*msp).data = (*msp).data.offset(4); // increment pointer
            (*msp).size -= 4i32
        } else if (*msp).size > 0i32 {
            let mut i = 0i32; // read one byte at a time
            val = if (*msp).X != 0u32 {
                0xffffffffu32
            } else {
                0u32
            }; // mask of location
            while (*msp).size > 0i32 {
                let fresh11 = (*msp).data; // put one byte in its correct location
                (*msp).data = (*msp).data.offset(1);
                let mut v = *fresh11 as OPJ_UINT32;
                let mut m = !((0xffu32) << i);
                val = val & m | v << i;
                (*msp).size -= 1;
                i += 8i32
            }
        } else {
            val = if (*msp).X != 0u32 {
                0xffffffffu32
            } else {
                0u32
            }
        }
        // we accumulate in t and keep a count of the number of bits in bits
        bits = (8u32).wrapping_sub(if (*msp).unstuff != 0 { 1u32 } else { 0u32 }); // Do we need unstuffing next?
        t = val & 0xffu32; // for next byte
        unstuff = (val & 0xffu32 == 0xffu32) as core::ffi::c_int; // move data to msp->tmp
        t |= (val >> 8i32 & 0xffu32) << bits;
        bits = (bits as core::ffi::c_uint).wrapping_add((8u32).wrapping_sub(if unstuff != 0 {
            1u32
        } else {
            0u32
        })) as OPJ_UINT32;
        unstuff = (val >> 8i32 & 0xffu32 == 0xffu32) as core::ffi::c_int;
        t |= (val >> 16i32 & 0xffu32) << bits;
        bits = (bits as core::ffi::c_uint).wrapping_add((8u32).wrapping_sub(if unstuff != 0 {
            1u32
        } else {
            0u32
        })) as OPJ_UINT32;
        unstuff = (val >> 16i32 & 0xffu32 == 0xffu32) as core::ffi::c_int;
        t |= (val >> 24i32 & 0xffu32) << bits;
        bits = (bits as core::ffi::c_uint).wrapping_add((8u32).wrapping_sub(if unstuff != 0 {
            1u32
        } else {
            0u32
        })) as OPJ_UINT32;
        (*msp).unstuff = (val >> 24i32 & 0xffu32 == 0xffu32) as core::ffi::c_int;
        (*msp).tmp |= (t as OPJ_UINT64) << (*msp).bits;
        (*msp).bits = ((*msp).bits as core::ffi::c_uint).wrapping_add(bits) as OPJ_UINT32;
    }
}
//* ***********************************************************************/
/* * @brief Initialize frwd_struct_t struct and reads some bytes
 *
 *  @param [in]  msp is a pointer to frwd_struct_t
 *  @param [in]  data is a pointer to the start of data
 *  @param [in]  size is the number of byte in the bitstream
 *  @param [in]  X is the value fed in when the bitstream is exhausted.
 *               See frwd_read.
 */
pub(super) fn frwd_init(
    mut msp: *mut frwd_struct_t,
    mut data: *const OPJ_UINT8,
    mut size: core::ffi::c_int,
    mut X: OPJ_UINT32,
) {
    unsafe {
        let mut num: core::ffi::c_int = 0;
        let mut i: core::ffi::c_int = 0;
        (*msp).data = data;
        (*msp).tmp = 0 as OPJ_UINT64;
        (*msp).bits = 0 as OPJ_UINT32;
        (*msp).unstuff = 0i32;
        (*msp).size = size;
        (*msp).X = X;
        assert!((*msp).X == 0u32 || (*msp).X == 0xffu32);
        //This code is designed for an architecture that read address should
        // align to the read size (address multiple of 4 if read size is 4)
        //These few lines take care of the case where data is not at a multiple
        // of 4 boundary.  It reads 1,2,3 up to 4 bytes from the bitstream
        num = 4i32 - ((*msp).data as usize & 0x3) as core::ffi::c_int;
        i = 0i32;
        while i < num {
            let mut d: OPJ_UINT64 = 0;
            // unstuffing for next byte
            let fresh12 = (*msp).size;
            (*msp).size -= 1;
            d = if fresh12 > 0i32 {
                let fresh13 = (*msp).data;
                (*msp).data = (*msp).data.offset(1);
                *fresh13 as core::ffi::c_uint
            } else {
                (*msp).X
            } as OPJ_UINT64;
            (*msp).tmp |= d << (*msp).bits;
            (*msp).bits = ((*msp).bits as core::ffi::c_uint)
                .wrapping_add((8u32).wrapping_sub(if (*msp).unstuff != 0 { 1u32 } else { 0u32 }))
                as OPJ_UINT32;
            (*msp).unstuff = (d & 0xffu64 == 0xffu64) as core::ffi::c_int;
            i += 1
        }
        frwd_read(msp);
        //read a byte if the buffer is not exhausted, otherwise set it to X
        // store data in msp->tmp
        // number of bits added to msp->tmp
        // read 32 bits more
    }
}
//* ***********************************************************************/
/* * @brief Consume num_bits bits from the bitstream of frwd_struct_t
 *
 *  @param [in]  msp is a pointer to frwd_struct_t
 *  @param [in]  num_bits is the number of bit to consume
 */
pub(super) fn frwd_advance(mut msp: *mut frwd_struct_t, mut num_bits: OPJ_UINT32) {
    unsafe {
        assert!(num_bits <= (*msp).bits);
        (*msp).tmp >>= num_bits;
        (*msp).bits = ((*msp).bits as core::ffi::c_uint).wrapping_sub(num_bits) as OPJ_UINT32;
    }
}
//* ***********************************************************************/
/* * @brief Fetches 32 bits from the frwd_struct_t bitstream
 *
 *  @param [in]  msp is a pointer to frwd_struct_t
 */
pub(super) fn frwd_fetch(mut msp: *mut frwd_struct_t) -> OPJ_UINT32 {
    unsafe {
        if (*msp).bits < 32u32 {
            frwd_read(msp);
            if (*msp).bits < 32u32 {
                //need to test
                frwd_read(msp);
            }
        }
        (*msp).tmp as OPJ_UINT32
    }
}

/// Forward-growing bit reader — wraps `frwd_struct_t` until full slice port.
pub struct ForwardBitReader<'a> {
    pub state: frwd_struct_t,
    _p: PhantomData<&'a [u8]>,
}

impl<'a> ForwardBitReader<'a> {
    pub fn as_mut(&mut self) -> *mut frwd_struct_t {
        &mut self.state
    }
}
