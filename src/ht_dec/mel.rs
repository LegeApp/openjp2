use core::marker::PhantomData;

use super::helpers::read_le_uint32;
use super::types::dec_mel_t;
use crate::openjpeg::*;

pub(super) fn mel_read(mut melp: *mut dec_mel_t) {
    unsafe {
        let mut val: OPJ_UINT32 = 0;
        let mut bits: core::ffi::c_int = 0;
        let mut t: OPJ_UINT32 = 0;
        let mut unstuff: OPJ_BOOL = 0;
        if (*melp).bits > 32i32 {
            //there are enough bits in the tmp variable
            return;
            // return without reading new data
        } // feed in 0xFF if buffer is exhausted
        val = 0xffffffffu32;
        if (*melp).size > 4i32 {
            // if there is more than 4 bytes the MEL segment
            val = read_le_uint32((*melp).data as *const core::ffi::c_void); // read 32 bits from MEL data
                                                                            // reduce counter
            (*melp).data = (*melp).data.offset(4); // advance pointer
            (*melp).size -= 4i32
        } else if (*melp).size > 0i32 {
            // 4 or less
            let mut m: OPJ_UINT32 = 0; // read one byte at a time
            let mut v: OPJ_UINT32 = 0; // mask of location
            let mut i = 0i32; // put byte in its correct location
            while (*melp).size > 1i32 {
                let fresh0 = (*melp).data;
                (*melp).data = (*melp).data.offset(1);
                let mut v_0 = *fresh0 as OPJ_UINT32;
                let mut m_0 = !((0xffu32) << i);
                val = val & m_0 | v_0 << i;
                (*melp).size -= 1;
                i += 8i32
            }
            // size equal to 1
            let fresh1 = (*melp).data; // the one before the last is different
            (*melp).data = (*melp).data.offset(1); // MEL and VLC segments can overlap
            v = *fresh1 as OPJ_UINT32;
            v |= 0xfu32;
            m = !((0xffu32) << i);
            val = val & m | v << i;
            (*melp).size -= 1
        }
        // next we unstuff them before adding them to the buffer
        bits = 32i32 - (*melp).unstuff; // number of bits in val, subtract 1 if
                                        // the previously read byte requires
                                        // unstuffing
                                        // data is unstuffed and accumulated in t
                                        // bits has the number of bits in t
        t = val & 0xffu32; // true if the byte needs unstuffing
        unstuff = (val & 0xffu32 == 0xffu32) as core::ffi::c_int; // there is one less bit in t if unstuffing is needed
        bits -= unstuff; // move up to make room for the next byte
        t <<= 8i32 - unstuff;
        //this is a repeat of the above
        t |= val >> 8i32 & 0xffu32;
        unstuff = (val >> 8i32 & 0xffu32 == 0xffu32) as core::ffi::c_int;
        bits -= unstuff;
        t <<= 8i32 - unstuff;
        t |= val >> 16i32 & 0xffu32;
        unstuff = (val >> 16i32 & 0xffu32 == 0xffu32) as core::ffi::c_int;
        bits -= unstuff;
        t <<= 8i32 - unstuff;
        t |= val >> 24i32 & 0xffu32;
        (*melp).unstuff = (val >> 24i32 & 0xffu32 == 0xffu32) as core::ffi::c_int;
        // move t to tmp, and push the result all the way up, so we read from
        // the MSB
        (*melp).tmp |= (t as OPJ_UINT64) << (64i32 - bits - (*melp).bits);
        (*melp).bits += bits;
        //increment the number of bits in tmp
    }
}
//* ***********************************************************************/
/* * @brief Decodes unstuffed MEL segment bits stored in tmp to runs
 *
 *  Runs are stored in "runs" and the number of runs in "num_runs".
 *  Each run represents a number of zero events that may or may not
 *  terminate in a 1 event.
 *  Each run is stored in 7 bits.  The LSB is 1 if the run terminates in
 *  a 1 event, 0 otherwise.  The next 6 bits, for the case terminating
 *  with 1, contain the number of consecutive 0 zero events * 2; for the
 *  case terminating with 0, they store (number of consecutive 0 zero
 *  events - 1) * 2.
 *  A total of 6 bits (made up of 1 + 5) should have been enough.
 *
 *  @param [in]  melp is a pointer to dec_mel_t structure
 */
pub(super) fn mel_decode(mut melp: *mut dec_mel_t) {
    unsafe {
        const mel_exp: [core::ffi::c_int; 13] = [0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 4, 5];
        if (*melp).bits < 6i32 {
            // if there are less than 6 bits in tmp
            mel_read(melp);
            // then read from the MEL bitstream
        }
        // 6 bits is the largest decodable MEL cwd
        //repeat so long that there is enough decodable bits in tmp,
        // and the runs store is not full (num_runs < 8)
        while (*melp).bits >= 6i32 && (*melp).num_runs < 8i32 {
            let mut eval = mel_exp[(*melp).k as usize]; // number of bits associated with state
            let mut run = 0i32;
            if (*melp).tmp & (1u64) << 63i32 != 0 {
                //The next bit to decode (stored in MSB)
                //one is found
                run = (1i32) << eval;
                // a stretch of zeros not terminating in one
                run -= 1; // consecutive runs of 0 events - 1
                (*melp).k = if ((*melp).k + 1i32) < 12i32 {
                    ((*melp).k) + 1i32
                } else {
                    12i32
                }; //increment, max is 12
                (*melp).tmp <<= 1i32; // consume one bit from tmp
                (*melp).bits -= 1i32;
                run <<= 1i32
            } else {
                //0 is found
                run =
                    ((*melp).tmp >> (63i32 - eval)) as core::ffi::c_int & (((1i32) << eval) - 1i32);
                // a stretch of zeros terminating with one
                (*melp).k = if (*melp).k - 1i32 > 0i32 {
                    ((*melp).k) - 1i32
                } else {
                    0i32
                }; //decrement, min is 0
                (*melp).tmp <<= eval + 1i32; //consume eval + 1 bits (max is 6)
                (*melp).bits -= eval + 1i32; // 7 bits per run
                run = (run << 1i32) + 1i32
            } // 6 bits are sufficient
            eval = (*melp).num_runs * 7i32; // store the value in runs
            (*melp).runs &= !((0x3f as OPJ_UINT64) << eval);
            (*melp).runs |= (run as OPJ_UINT64) << eval;
            (*melp).num_runs += 1
        }
    }
}
//* ***********************************************************************/
/* * @brief Initiates a dec_mel_t structure for MEL decoding and reads
 *         some bytes in order to get the read address to a multiple
 *         of 4
 *
 *  @param [in]  melp is a pointer to dec_mel_t structure
 *  @param [in]  bbuf is a pointer to byte buffer
 *  @param [in]  lcup is the length of MagSgn+MEL+VLC segments
 *  @param [in]  scup is the length of MEL+VLC segments
 */
pub(super) fn mel_init(
    mut melp: *mut dec_mel_t,
    mut bbuf: *mut OPJ_UINT8,
    mut lcup: core::ffi::c_int,
    mut scup: core::ffi::c_int,
) -> bool {
    unsafe {
        let mut num: core::ffi::c_int = 0; // move the pointer to the start of MEL
        let mut i: core::ffi::c_int = 0; // 0 bits in tmp
        (*melp).data = bbuf.offset(lcup as isize).offset(-(scup as isize)); //
        (*melp).bits = 0i32; // no unstuffing
        (*melp).tmp = 0 as OPJ_UINT64; // size is the length of MEL+VLC-1
        (*melp).unstuff = 0i32; // 0 for state
        (*melp).size = scup - 1i32; // num_runs is 0
        (*melp).k = 0i32; //
        (*melp).num_runs = 0i32;
        (*melp).runs = 0 as OPJ_UINT64;
        //This code is borrowed; original is for a different architecture
        //These few lines take care of the case where data is not at a multiple
        // of 4 boundary.  It reads 1,2,3 up to 4 bytes from the MEL segment
        num = 4i32 - ((*melp).data as usize & 0x3) as core::ffi::c_int;
        i = 0i32;
        while i < num {
            // this code is similar to mel_read
            let mut d: OPJ_UINT64 = 0; // if buffer is consumed
            let mut d_bits: core::ffi::c_int = 0;
            if (*melp).unstuff != 0i32 && *(*melp).data.offset(0) as core::ffi::c_int > 0x8fi32 {
                return false;
            }
            d = if (*melp).size > 0i32 {
                *(*melp).data as core::ffi::c_int
            } else {
                0xffi32
            } as OPJ_UINT64;
            // set data to 0xFF
            if (*melp).size == 1i32 {
                d |= 0xfu64
                //if this is MEL+VLC-1, set LSBs to 0xF
            }
            // see the standard
            let fresh2 = (*melp).size; //increment if the end is not reached
            (*melp).size -= 1; //if unstuffing is needed, reduce by 1
            (*melp).data = (*melp).data.offset((fresh2 > 0i32) as isize); //store bits in tmp
            d_bits = 8i32 - (*melp).unstuff; //increment tmp by number of bits
            (*melp).tmp = (*melp).tmp << d_bits | d;
            (*melp).bits += d_bits;
            (*melp).unstuff = (d & 0xffu64 == 0xffu64) as core::ffi::c_int;
            i += 1
        }
        (*melp).tmp <<= 64i32 - (*melp).bits;
        //push all the way up so the first bit
        // is the MSB
        true
    }
}
//* ***********************************************************************/
/* * @brief Retrieves one run from dec_mel_t; if there are no runs stored
 *         MEL segment is decoded
 *
 * @param [in]  melp is a pointer to dec_mel_t structure
 */
pub(super) fn mel_get_run(mut melp: *mut dec_mel_t) -> core::ffi::c_int {
    unsafe {
        let mut t: core::ffi::c_int = 0;
        if (*melp).num_runs == 0i32 {
            //if no runs, decode more bit from MEL segment
            mel_decode(melp); //retrieve one run
        } // remove the retrieved run
        t = ((*melp).runs & 0x7fu64) as core::ffi::c_int;
        (*melp).runs >>= 7i32;
        (*melp).num_runs -= 1;
        t
        // return run
    }
}

/// Slice-oriented MEL reader handle (wraps legacy `dec_mel_t` until full port).
pub struct MelReader<'a> {
    pub state: dec_mel_t,
    _p: PhantomData<&'a [u8]>,
}

impl<'a> MelReader<'a> {
    pub fn as_mut(&mut self) -> *mut dec_mel_t {
        &mut self.state
    }
}
