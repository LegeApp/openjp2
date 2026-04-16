use crate::openjpeg::*;

pub(super) fn population_count(mut val: OPJ_UINT32) -> OPJ_UINT32 {
    val.count_ones()
}
//* ***********************************************************************/
/* * @brief Counts the number of leading zeros
 *
 *   @param [in]  val is the value for which leading zero count is sought
 */
pub(super) fn count_leading_zeros(mut val: OPJ_UINT32) -> OPJ_UINT32 {
    val.leading_zeros()
}
//* ***********************************************************************/
/* * @brief Read a little-endian serialized UINT32.
 *
 *   @param [in]  dataIn pointer to byte stream to read from
 */
pub(super) fn read_le_uint32(mut dataIn: *const core::ffi::c_void) -> OPJ_UINT32 {
    unsafe {
        let val = *(dataIn as *mut OPJ_UINT32);
        #[cfg(target_endian = "big")]
        {
            val.swap_bytes()
        }
        #[cfg(not(target_endian = "big"))]
        {
            val
        }
    }
}
