use crate::openjpeg::*;

pub(crate) fn opj_tcd_marker_info_create(mut need_PLT: OPJ_BOOL) -> *mut opj_tcd_marker_info_t {
    let mut info = Box::new(opj_tcd_marker_info_t::default());
    info.need_PLT = need_PLT;
    Box::into_raw(info)
}
/* ----------------------------------------------------------------------- */

pub(crate) fn opj_tcd_marker_info_destroy(mut p_tcd_marker_info: *mut opj_tcd_marker_info_t) {
    if p_tcd_marker_info.is_null() {
        return;
    }
    unsafe {
        let mut boxed = Box::from_raw(p_tcd_marker_info);
        boxed.packet_sizes.clear();
        boxed.packet_count = 0;
    }
}
/* ----------------------------------------------------------------------- */
