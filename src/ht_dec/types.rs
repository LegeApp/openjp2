use crate::openjpeg::*;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct dec_mel {
    pub data: *mut OPJ_UINT8,
    pub tmp: OPJ_UINT64,
    pub bits: core::ffi::c_int,
    pub size: core::ffi::c_int,
    pub unstuff: OPJ_BOOL,
    pub k: core::ffi::c_int,
    pub num_runs: core::ffi::c_int,
    pub runs: OPJ_UINT64,
}
//* ***********************************************************************/
/* * @brief MEL state structure for reading and decoding the MEL bitstream
 *
 *  A number of events is decoded from the MEL bitstream ahead of time
 *  and stored in run/num_runs.
 *  Each run represents the number of zero events before a one event.
 */
pub type dec_mel_t = dec_mel;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct rev_struct {
    pub data: *mut OPJ_UINT8,
    pub tmp: OPJ_UINT64,
    pub bits: OPJ_UINT32,
    pub size: core::ffi::c_int,
    pub unstuff: OPJ_BOOL,
}
// data decoding machinery
// !<the address of data (or bitstream)
// !<temporary buffer for read data
// !<number of bits stored in tmp
// !<number of bytes in MEL code
// !<true if the next bit needs to be unstuffed
// !<state of MEL decoder
// queue of decoded runs
// !<number of decoded runs left in runs (maximum 8)
// !<runs of decoded MEL codewords (7 bits/run)
//* ***********************************************************************/
/* * @brief A structure for reading and unstuffing a segment that grows
 *         backward, such as VLC and MRP
 */
pub type rev_struct_t = rev_struct;

#[repr(C)]
#[derive(Copy, Clone)]
pub struct frwd_struct {
    pub data: *const OPJ_UINT8,
    pub tmp: OPJ_UINT64,
    pub bits: OPJ_UINT32,
    pub unstuff: OPJ_BOOL,
    pub size: core::ffi::c_int,
    pub X: OPJ_UINT32,
}
//storage
// !<pointer to where to read data
// !<temporary buffer of read data
// !<number of bits stored in tmp
// !<number of bytes left
// !<true if the last byte is more than 0x8F
// !<then the current byte is unstuffed if it is 0x7F
//* ***********************************************************************/
/* * @brief State structure for reading and unstuffing of forward-growing
 *         bitstreams; these are: MagSgn and SPP bitstreams
 */
pub type frwd_struct_t = frwd_struct;
