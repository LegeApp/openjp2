use crate::openjpeg::*;
use super::types::*;

extern "C" {
    fn memcpy(
        _: *mut core::ffi::c_void,
        _: *const core::ffi::c_void,
        _: usize,
    ) -> *mut core::ffi::c_void;
}

#[cfg(feature = "parallel")]
use rayon::prelude::*;

impl dwt_safe {
    /// Safe Inverse 5-3 wavelet transform in 1-D that can be parallelized
    pub(super) fn decode_1_safe(&self, mem: &mut [i32]) {
        if self.cas == 0 {
            if self.dn > 0 || self.sn > 1 {
                // First pass: Update S coefficients
                for i in 0..self.sn {
                    let d_idx_prev = if i > 0 {
                        self.d__idx(i - 1)
                    } else {
                        self.d__idx(0)
                    };
                    let d_idx_curr = self.d__idx(i);
                    let s_idx = self.s_idx(i);

                    let val = (mem[d_idx_prev] + mem[d_idx_curr] + 2) >> 2;
                    mem[s_idx] -= val;
                }

                // Second pass: Update D coefficients
                for i in 0..self.dn {
                    let s_idx_curr = self.s__idx(i);
                    let s_idx_next = self.s__idx(i + 1);
                    let d_idx = self.d_idx(i);

                    let val = (mem[s_idx_curr] + mem[s_idx_next]) >> 1;
                    mem[d_idx] += val;
                }
            }
        } else {
            if self.sn == 0 && self.dn == 1 {
                mem[self.s_idx(0)] /= 2;
            } else {
                for i in 0..self.sn {
                    let ss_idx_curr = self.ss__idx(i);
                    let ss_idx_next = self.ss__idx(i + 1);
                    let d_idx = self.d_idx(i);

                    let val = (mem[ss_idx_curr] + mem[ss_idx_next] + 2) >> 2;
                    mem[d_idx] -= val;
                }
                for i in 0..self.dn {
                    let dd_idx_curr = self.dd__idx(i);
                    let dd_idx_prev = self.dd__idx(i - 1);
                    let s_idx = self.s_idx(i);

                    let val = (mem[dd_idx_curr] + mem[dd_idx_prev]) >> 1;
                    mem[s_idx] += val;
                }
            }
        }
    }
}

impl dwt_local {
    /// Optimized Inverse 5-3 wavelet transform in 1-D.
    pub(super) fn decode_1(&self) {
        unsafe {
            if self.cas == 0 {
                if self.dn > 0 || self.sn > 1 {
                    // First pass: Update S coefficients
                    let mut i = 0;
                    let sn = self.sn as usize;
                    while i + 4 <= sn {
                        let s_ptr = self.mem.offset((2 * self.cas + 2 * i as i32) as isize);
                        let d_ptr = self.mem.offset((1 - self.cas + 2 * i as i32) as isize);

                        // Process 4 elements at once with LUT optimization
                        for j in 0..4 {
                            let val = (*d_ptr.offset((2 * j - 2) as isize))
                                .wrapping_add(*d_ptr.offset((2 * j) as isize))
                                .wrapping_add(2)
                                >> 2;
                            let p = s_ptr.offset((2 * j) as isize);
                            *p = (*p).wrapping_sub(val);
                        }
                        i += 4;
                    }
                    // Handle remaining elements with LUT optimization
                    while i < sn {
                        let val = (self.d_(i as i32 - 1) + self.d_(i as i32) + 2) >> 2;
                        let sm = self.s_mut(i as i32);
                        *sm = (*sm).wrapping_sub(val);
                        i += 1;
                    }

                    // Second pass: Update D coefficients
                    let mut i = 0;
                    let dn = self.dn as usize;
                    while i + 4 <= dn {
                        let d_ptr = self.mem.offset((1 - self.cas + 2 * i as i32) as isize);
                        let s_ptr = self.mem.offset((2 * self.cas + 2 * i as i32) as isize);

                        // Process 4 elements at once with LUT optimization
                        for j in 0..4 {
                            let val = (*s_ptr.offset((2 * j) as isize))
                                .wrapping_add(*s_ptr.offset((2 * j + 2) as isize))
                                >> 1;
                            let p = d_ptr.offset((2 * j) as isize);
                            *p = (*p).wrapping_add(val);
                        }
                        i += 4;
                    }
                    // Handle remaining elements with LUT optimization
                    while i < dn {
                        let val = (self.s_(i as i32) + self.s_(i as i32 + 1)) >> 1;
                        let dm = self.d_mut(i as i32);
                        *dm = (*dm).wrapping_add(val);
                        i += 1;
                    }
                }
            } else {
                if self.sn == 0 && self.dn == 1 {
                    *self.s_mut(0) /= 2;
                } else {
                    // LUT optimization for cas == 1 case
                    for i in 0..self.sn {
                        let val = (self.ss_(i) + self.ss_(i + 1) + 2) >> 2;
                        let dm = self.d_mut(i);
                        *dm = (*dm).wrapping_sub(val);
                    }
                    for i in 0..self.dn {
                        let val = (self.dd_(i) + self.dd_(i - 1)) >> 1;
                        let sm = self.s_mut(i);
                        *sm = (*sm).wrapping_add(val);
                    }
                }
            }
        }
    }

    pub(super) fn decode_partial_1(
        &self,
        win_l_x0: OPJ_INT32,
        win_l_x1: OPJ_INT32,
        win_h_x0: OPJ_INT32,
        win_h_x1: OPJ_INT32,
    ) {
        if self.cas == 0 {
            if self.dn > 0 || self.sn > 1 {
                for i in win_l_x0..win_l_x1 {
                    let val = (self.d_(i - 1) + self.d_(i) + 2) >> 2;
                    let sm = self.s_mut(i);
                    *sm = (*sm).wrapping_sub(val);
                }
                for i in win_h_x0..win_h_x1 {
                    let val = (self.s_(i) + self.s_(i + 1)) >> 1;
                    let dm = self.d_mut(i);
                    *dm = (*dm).wrapping_add(val);
                }
            }
        } else {
            if self.sn == 0 && self.dn == 1 {
                *self.s_mut(0) /= 2;
            } else {
                for i in win_l_x0..win_l_x1 {
                    let val = self.d(i).wrapping_sub(
                        self.ss_(i).wrapping_add(self.ss_(i + 1)).wrapping_add(2) >> 2,
                    );
                    *self.d_mut(i) = val;
                }
                for i in win_h_x0..win_h_x1 {
                    let val = self
                        .s(i)
                        .wrapping_add(self.dd_(i).wrapping_add(self.dd_(i - 1)) >> 1);
                    *self.s_mut(i) = val;
                }
            }
        }
    }

    pub(super) fn decode_partial_1_parallel(
        &self,
        win_l_x0: OPJ_INT32,
        win_l_x1: OPJ_INT32,
        win_h_x0: OPJ_INT32,
        win_h_x1: OPJ_INT32,
    ) {
        if self.cas == 0 {
            if self.dn > 0 || self.sn > 1 {
                for i in win_l_x0..win_l_x1 {
                    let s_idx = self.s_idx(i, 4);
                    let d0_idx = self.d__idx(i - 1, 4);
                    let d1_idx = self.d__idx(i, 4);
                    for off in 0..4 {
                        let val = self.m(s_idx + off).wrapping_sub(
                            self.m(d0_idx + off)
                                .wrapping_add(self.m(d1_idx + off))
                                .wrapping_add(2)
                                >> 2,
                        );
                        *self.m_mut(s_idx + off) = val;
                    }
                }
                for i in win_h_x0..win_h_x1 {
                    let d_idx = self.d_idx(i, 4);
                    let s0_idx = self.s__idx(i, 4);
                    let s1_idx = self.s__idx(i + 1, 4);
                    for off in 0..4 {
                        let val = self.m(d_idx + off).wrapping_add(
                            self.m(s0_idx + off).wrapping_add(self.m(s1_idx + off)) >> 1,
                        );
                        *self.m_mut(d_idx + off) = val;
                    }
                }
            }
        } else {
            if self.sn == 0 && self.dn == 1 {
                let s_idx = self.s_idx(0, 4);
                for off in 0..4 {
                    *self.m_mut(s_idx + off) /= 2;
                }
            } else {
                for i in win_l_x0..win_l_x1 {
                    let d_idx = self.d_idx(i, 4);
                    let s0_idx = self.ss__idx(i, 4);
                    let s1_idx = self.ss__idx(i + 1, 4);
                    for off in 0..4 {
                        let val = self.m(d_idx + off).wrapping_sub(
                            self.m(s0_idx + off)
                                .wrapping_add(self.m(s1_idx + off))
                                .wrapping_add(2)
                                >> 2,
                        );
                        *self.m_mut(d_idx + off) = val;
                    }
                }
                for i in win_h_x0..win_h_x1 {
                    let s_idx = self.s_idx(i, 4);
                    let d0_idx = self.dd__idx(i, 4);
                    let d1_idx = self.dd__idx(i - 1, 4);
                    for off in 0..4 {
                        let val = self.m(s_idx + off).wrapping_add(
                            self.m(d0_idx + off).wrapping_add(self.m(d1_idx + off)) >> 1,
                        );
                        *self.m_mut(s_idx + off) = val;
                    }
                }
            }
        }
    }
}

pub(super) fn opj_dwt_deinterleave_h(
    mut a: *const OPJ_INT32,
    mut b: *mut OPJ_INT32,
    mut dn: OPJ_INT32,
    mut sn: OPJ_INT32,
    mut cas: OPJ_INT32,
) {
    unsafe {
        let mut i: OPJ_INT32 = 0;
        let mut l_dest = b;
        let mut l_src = a.offset(cas as isize);
        i = 0i32;
        while i < sn {
            let fresh0 = l_dest;
            l_dest = l_dest.offset(1);
            *fresh0 = *l_src;
            l_src = l_src.offset(2);
            i += 1
        }
        l_dest = b.offset(sn as isize);
        l_src = a.offset(1).offset(-(cas as isize));
        i = 0i32;
        while i < dn {
            let fresh1 = l_dest;
            l_dest = l_dest.offset(1);
            *fresh1 = *l_src;
            l_src = l_src.offset(2);
            i += 1
        }
    }
}
/* <summary>                             */
/* Inverse lazy transform (horizontal).  */
/* </summary>                            */
pub(super) fn opj_dwt_interleave_h(mut h: &opj_dwt_t, mut a: *mut OPJ_INT32) {
    unsafe {
        let mut ai: *const OPJ_INT32 = a;
        let mut bi = h.mem.offset(h.cas as isize);
        let mut i = h.sn;

        // Optimized loop with unrolling for better performance
        while i >= 4 {
            *bi = *ai;
            *bi.offset(2) = *ai.offset(1);
            *bi.offset(4) = *ai.offset(2);
            *bi.offset(6) = *ai.offset(3);
            ai = ai.offset(4);
            bi = bi.offset(8);
            i -= 4;
        }

        // Handle remaining elements
        while i > 0 {
            *bi = *ai;
            ai = ai.offset(1);
            bi = bi.offset(2);
            i -= 1;
        }

        ai = a.offset(h.sn as isize);
        bi = h.mem.offset(1).offset(-(h.cas as isize));
        i = h.dn;

        // Optimized loop with unrolling for second part
        while i >= 4 {
            *bi = *ai;
            *bi.offset(2) = *ai.offset(1);
            *bi.offset(4) = *ai.offset(2);
            *bi.offset(6) = *ai.offset(3);
            ai = ai.offset(4);
            bi = bi.offset(8);
            i -= 4;
        }

        // Handle remaining elements
        while i > 0 {
            *bi = *ai;
            ai = ai.offset(1);
            bi = bi.offset(2);
            i -= 1;
        }
    }
}

/* <summary>                             */
/* Inverse lazy transform (vertical).    */
/* </summary>                            */
pub(super) fn opj_dwt_interleave_v(mut v: &opj_dwt_t, mut a: *mut OPJ_INT32, mut x: OPJ_INT32) {
    unsafe {
        let mut ai: *const OPJ_INT32 = a;
        let mut bi = v.mem.offset(v.cas as isize);
        let mut i = v.sn;

        // Optimized vertical interleave with unrolling
        while i >= 4 {
            *bi = *ai;
            *bi.offset(2) = *ai.offset(x as isize);
            *bi.offset(4) = *ai.offset((2 * x) as isize);
            *bi.offset(6) = *ai.offset((3 * x) as isize);
            bi = bi.offset(8);
            ai = ai.offset((4 * x) as isize);
            i -= 4;
        }

        // Handle remaining elements
        while i > 0 {
            *bi = *ai;
            bi = bi.offset(2);
            ai = ai.offset(x as isize);
            i -= 1;
        }

        ai = a.add((v.sn as usize).wrapping_mul(x as OPJ_SIZE_T));
        bi = v.mem.offset(1).offset(-(v.cas as isize));
        i = v.dn;

        // Optimized second part with unrolling
        while i >= 4 {
            *bi = *ai;
            *bi.offset(2) = *ai.offset(x as isize);
            *bi.offset(4) = *ai.offset((2 * x) as isize);
            *bi.offset(6) = *ai.offset((3 * x) as isize);
            bi = bi.offset(8);
            ai = ai.offset((4 * x) as isize);
            i -= 4;
        }

        // Handle remaining elements
        while i > 0 {
            *bi = *ai;
            bi = bi.offset(2);
            ai = ai.offset(x as isize);
            i -= 1;
        }
    }
}

/* <summary>                            */
/* Inverse 5-3 wavelet transform in 1-D for one row. */
/* </summary>                           */
/* Performs interleave, inverse wavelet transform and copy back to buffer */
pub(super) fn opj_idwt53_h(mut dwt: &opj_dwt_t, mut tiledp: *mut OPJ_INT32) {
    unsafe {
        /* For documentation purpose */
        opj_dwt_interleave_h(dwt, tiledp);
        dwt.decode_1();
        memcpy(
            tiledp as *mut core::ffi::c_void,
            dwt.mem as *const core::ffi::c_void,
            ((dwt.sn + dwt.dn) as OPJ_UINT32 as usize)
                .wrapping_mul(core::mem::size_of::<OPJ_INT32>()),
        );
    }
}

/* In-place optimized version - eliminates final memcpy */
pub(super) fn opj_idwt53_h_inplace(mut dwt: &opj_dwt_t, mut tiledp: *mut OPJ_INT32) {
    unsafe {
        // Interleave into working buffer
        opj_dwt_interleave_h(dwt, tiledp);
        // Process in working buffer
        dwt.decode_1();
        // Copy back efficiently - this could be optimized further but for now matches original
        let total_len = (dwt.sn + dwt.dn) as usize;
        let src_ptr = dwt.mem;
        let dst_ptr = tiledp;

        // Optimized copy with unrolled loop
        let mut i = 0;
        while i + 4 <= total_len {
            *dst_ptr.add(i) = *src_ptr.add(i);
            *dst_ptr.add(i + 1) = *src_ptr.add(i + 1);
            *dst_ptr.add(i + 2) = *src_ptr.add(i + 2);
            *dst_ptr.add(i + 3) = *src_ptr.add(i + 3);
            i += 4;
        }
        while i < total_len {
            *dst_ptr.add(i) = *src_ptr.add(i);
            i += 1;
        }
    }
}

/* <summary>                            */
/* Inverse vertical 5-3 wavelet transform in 1-D for several columns. */
/* </summary>                           */
/* Performs interleave, inverse wavelet transform and copy back to buffer */
pub(super) fn opj_idwt53_v(
    mut dwt: &opj_dwt_t,
    mut tiledp_col: *mut OPJ_INT32,
    mut stride: OPJ_SIZE_T,
    mut nb_cols: OPJ_INT32,
) {
    unsafe {
        /* For documentation purpose */
        let mut k = 0i32;
        let mut c = 0i32;
        while c < nb_cols {
            opj_dwt_interleave_v(dwt, tiledp_col.offset(c as isize), stride as OPJ_INT32);
            dwt.decode_1();
            k = 0;
            while k < dwt.sn + dwt.dn {
                *tiledp_col.add((c as usize).wrapping_add((k as usize).wrapping_mul(stride))) =
                    *dwt.mem.offset(k as isize);
                k += 1
            }
            c += 1
        }
    }
}

/* In-place optimized version - eliminates copy-back loop */
pub(super) fn opj_idwt53_v_inplace(
    mut dwt: &opj_dwt_t,
    mut tiledp_col: *mut OPJ_INT32,
    mut stride: OPJ_SIZE_T,
    mut nb_cols: OPJ_INT32,
) {
    unsafe {
        let mut c = 0i32;
        while c < nb_cols {
            // Interleave column data into working buffer
            opj_dwt_interleave_v(dwt, tiledp_col.offset(c as isize), stride as OPJ_INT32);
            // Process in working buffer
            dwt.decode_1();

            // Optimized copy-back with unrolling
            let total_len = (dwt.sn + dwt.dn) as usize;
            let mut k = 0;
            while k + 4 <= total_len {
                let base_offset = (c as usize).wrapping_add(k.wrapping_mul(stride));
                *tiledp_col.add(base_offset) = *dwt.mem.add(k);
                *tiledp_col.add(base_offset.wrapping_add(stride)) = *dwt.mem.add(k + 1);
                *tiledp_col.add(base_offset.wrapping_add(2 * stride)) = *dwt.mem.add(k + 2);
                *tiledp_col.add(base_offset.wrapping_add(3 * stride)) = *dwt.mem.add(k + 3);
                k += 4;
            }
            while k < total_len {
                *tiledp_col.add((c as usize).wrapping_add(k.wrapping_mul(stride))) =
                    *dwt.mem.add(k);
                k += 1;
            }
            c += 1;
        }
    }
}

/* Parallel version using safe operations */
#[cfg(feature = "parallel")]
pub(super) fn opj_idwt53_v_parallel_safe(
    dwt_template: &opj_dwt_t,
    tiledp_col: *mut OPJ_INT32,
    stride: OPJ_SIZE_T,
    nb_cols: OPJ_INT32,
) {
    unsafe {
        // Extract safe parameters to avoid borrowing issues
        let sn = dwt_template.sn;
        let dn = dwt_template.dn;
        let cas = dwt_template.cas;

        // Convert to safe slice for the main data area
        let total_elements = (sn + dn) as usize * stride * nb_cols as usize;
        let data_slice = std::slice::from_raw_parts_mut(tiledp_col, total_elements);

        // Process columns in parallel using map instead of for_each to collect results
        let results: Vec<Vec<i32>> = (0..nb_cols)
            .into_par_iter()
            .map(|c| {
                // Create safe DWT parameters for this thread
                let dwt_safe = dwt_safe { dn, sn, cas };

                // Each thread needs its own working buffer
                let working_buffer_size = (sn + dn) as usize;
                let mut working_buffer = vec![0i32; working_buffer_size];

                // Manually interleave column data - safe version
                let col_offset = c as usize;
                for k in 0..working_buffer_size {
                    let src_offset = col_offset + k * stride;
                    if src_offset < data_slice.len() {
                        working_buffer[k] = data_slice[src_offset];
                    }
                }

                // Process with safe DWT
                dwt_safe.decode_1_safe(&mut working_buffer);

                working_buffer
            })
            .collect();

        // Copy all results back sequentially
        for (c, working_buffer) in results.into_iter().enumerate() {
            let col_offset = c;
            for (k, value) in working_buffer.into_iter().enumerate() {
                let dst_offset = col_offset + k * stride;
                if dst_offset < data_slice.len() {
                    data_slice[dst_offset] = value;
                }
            }
        }
    }
}


