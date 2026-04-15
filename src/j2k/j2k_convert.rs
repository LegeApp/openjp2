use super::{opj_j2k, ProgressionOrder};
use crate::cio::opj_write_bytes;
use crate::openjpeg::{OPJ_PROG_ORDER, OPJ_UINT32};

/// Local Rust implementation of C `memcpy`. Replaces the former `extern "C"` import.
/// All call sites are already inside `unsafe` blocks.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub(super) unsafe fn memcpy(
    dst: *mut core::ffi::c_void,
    src: *const core::ffi::c_void,
    n: usize,
) -> *mut core::ffi::c_void {
    core::ptr::copy_nonoverlapping(src as *const u8, dst as *mut u8, n);
    dst
}

/// Local Rust implementation of C `memmove`. Replaces the former `extern "C"` import.
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub(super) unsafe fn memmove(
    dst: *mut core::ffi::c_void,
    src: *const core::ffi::c_void,
    n: usize,
) -> *mut core::ffi::c_void {
    core::ptr::copy(src as *const u8, dst as *mut u8, n);
    dst
}

/* *
 * Updates the Tile Length Marker.
 */
pub(super) fn opj_j2k_update_tlm(mut p_j2k: &mut opj_j2k, mut p_tile_part_size: OPJ_UINT32) {
    unsafe {
        let tile_no = p_j2k.m_current_tile_number;
        let enc = p_j2k.encoder();
        let cur = enc.m_tlm_sot_offsets_current as usize;
        let ptr = enc.m_tlm_sot_offsets_buffer.as_mut_ptr().add(cur);
        if enc.m_Ttlmi_is_byte != 0 {
            opj_write_bytes(ptr, tile_no, 1 as OPJ_UINT32); /* PSOT */
            enc.m_tlm_sot_offsets_current = enc.m_tlm_sot_offsets_current.wrapping_add(1);
        } else {
            opj_write_bytes(ptr, tile_no, 2 as OPJ_UINT32);
            enc.m_tlm_sot_offsets_current = enc.m_tlm_sot_offsets_current.wrapping_add(2);
        }
        let cur = enc.m_tlm_sot_offsets_current as usize;
        let ptr = enc.m_tlm_sot_offsets_buffer.as_mut_ptr().add(cur);
        opj_write_bytes(ptr, p_tile_part_size, 4 as OPJ_UINT32);
        enc.m_tlm_sot_offsets_current = enc.m_tlm_sot_offsets_current.wrapping_add(4);
    }
}

/// Read big-endian INT16 values from `src` byte buffer into `dst` f32 slice.
pub(super) fn opj_j2k_read_int16_to_float(src: &[u8], dst: &mut [f32]) {
    for (chunk, val) in src.chunks_exact(2).zip(dst.iter_mut()) {
        let mut buf = [0u8; 4];
        buf[2..].copy_from_slice(chunk);
        *val = u32::from_be_bytes(buf) as f32;
    }
}

/// Read big-endian INT32 values from `src` byte buffer into `dst` f32 slice.
pub(super) fn opj_j2k_read_int32_to_float(src: &[u8], dst: &mut [f32]) {
    for (chunk, val) in src.chunks_exact(4).zip(dst.iter_mut()) {
        let buf: [u8; 4] = chunk.try_into().unwrap();
        *val = u32::from_be_bytes(buf) as f32;
    }
}

/// Read big-endian FLOAT32 values from `src` byte buffer into `dst` f32 slice.
pub(super) fn opj_j2k_read_float32_to_float(src: &[u8], dst: &mut [f32]) {
    for (chunk, val) in src.chunks_exact(4).zip(dst.iter_mut()) {
        let buf: [u8; 4] = chunk.try_into().unwrap();
        *val = f32::from_be_bytes(buf);
    }
}

/// Read big-endian FLOAT64 values from `src` byte buffer into `dst` f32 slice.
pub(super) fn opj_j2k_read_float64_to_float(src: &[u8], dst: &mut [f32]) {
    for (chunk, val) in src.chunks_exact(8).zip(dst.iter_mut()) {
        let buf: [u8; 8] = chunk.try_into().unwrap();
        *val = f64::from_be_bytes(buf) as f32;
    }
}

/// Read big-endian INT16 values from `src` byte buffer into `dst` i32 slice.
pub(super) fn opj_j2k_read_int16_to_int32(src: &[u8], dst: &mut [i32]) {
    for (chunk, val) in src.chunks_exact(2).zip(dst.iter_mut()) {
        let mut buf = [0u8; 4];
        buf[2..].copy_from_slice(chunk);
        *val = u32::from_be_bytes(buf) as i32;
    }
}

/// Read big-endian INT32 values from `src` byte buffer into `dst` i32 slice.
pub(super) fn opj_j2k_read_int32_to_int32(src: &[u8], dst: &mut [i32]) {
    for (chunk, val) in src.chunks_exact(4).zip(dst.iter_mut()) {
        let buf: [u8; 4] = chunk.try_into().unwrap();
        *val = u32::from_be_bytes(buf) as i32;
    }
}

/// Read big-endian FLOAT32 values from `src` byte buffer into `dst` i32 slice.
pub(super) fn opj_j2k_read_float32_to_int32(src: &[u8], dst: &mut [i32]) {
    for (chunk, val) in src.chunks_exact(4).zip(dst.iter_mut()) {
        let buf: [u8; 4] = chunk.try_into().unwrap();
        *val = f32::from_be_bytes(buf) as i32;
    }
}

/// Read big-endian FLOAT64 values from `src` byte buffer into `dst` i32 slice.
pub(super) fn opj_j2k_read_float64_to_int32(src: &[u8], dst: &mut [i32]) {
    for (chunk, val) in src.chunks_exact(8).zip(dst.iter_mut()) {
        let buf: [u8; 8] = chunk.try_into().unwrap();
        *val = f64::from_be_bytes(buf) as i32;
    }
}

/// Write f32 values as big-endian INT16 into `dst` byte buffer.
pub(super) fn opj_j2k_write_float_to_int16(src: &[f32], dst: &mut [u8]) {
    for (val, chunk) in src.iter().zip(dst.chunks_exact_mut(2)) {
        let bytes = (*val as u32).to_be_bytes();
        chunk.copy_from_slice(&bytes[2..]);
    }
}

/// Write f32 values as big-endian INT32 into `dst` byte buffer.
pub(super) fn opj_j2k_write_float_to_int32(src: &[f32], dst: &mut [u8]) {
    for (val, chunk) in src.iter().zip(dst.chunks_exact_mut(4)) {
        chunk.copy_from_slice(&(*val as u32).to_be_bytes());
    }
}

/// Write f32 values as big-endian FLOAT32 into `dst` byte buffer.
pub(super) fn opj_j2k_write_float_to_float(src: &[f32], dst: &mut [u8]) {
    for (val, chunk) in src.iter().zip(dst.chunks_exact_mut(4)) {
        chunk.copy_from_slice(&val.to_be_bytes());
    }
}

/// Write f32 values as big-endian FLOAT64 into `dst` byte buffer.
pub(super) fn opj_j2k_write_float_to_float64(src: &[f32], dst: &mut [u8]) {
    for (val, chunk) in src.iter().zip(dst.chunks_exact_mut(8)) {
        chunk.copy_from_slice(&(*val as f64).to_be_bytes());
    }
}

pub(crate) fn opj_j2k_convert_progression_order(prg_order: OPJ_PROG_ORDER) -> ProgressionOrder {
    ProgressionOrder::from_c_enum(prg_order)
}
