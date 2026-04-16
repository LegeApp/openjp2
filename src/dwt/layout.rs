use crate::openjpeg::*;
use super::types::*;

extern "C" {
    fn memcpy(
        _: *mut core::ffi::c_void,
        _: *const core::ffi::c_void,
        _: usize,
    ) -> *mut core::ffi::c_void;
}

/*
==========================================================
   DWT interface
==========================================================
*/
/* * Process one line for the horizontal pass of the 5x3 forward transform */
pub(super) unsafe extern "C" fn opj_dwt_encode_and_deinterleave_h_one_row(
    mut rowIn: *mut core::ffi::c_void,
    mut tmpIn: *mut core::ffi::c_void,
    mut width: OPJ_UINT32,
    mut even: OPJ_BOOL,
) {
    unsafe {
        let mut row = rowIn as *mut OPJ_INT32;
        let mut tmp = tmpIn as *mut OPJ_INT32;
        let sn = (width.wrapping_add(if even != 0 { 1 } else { 0 }) >> 1i32) as OPJ_INT32;
        let dn = width.wrapping_sub(sn as OPJ_UINT32) as OPJ_INT32;
        if even != 0 {
            if width > 1u32 {
                let mut i: OPJ_INT32 = 0;
                i = 0i32;
                while i < sn - 1i32 {
                    *tmp.offset((sn + i) as isize) = *row.offset((2i32 * i + 1i32) as isize)
                        - ((*row.offset((i * 2i32) as isize)
                            + *row.offset(((i + 1i32) * 2i32) as isize))
                            >> 1i32);
                    i += 1
                }
                if width.wrapping_rem(2u32) == 0u32 {
                    *tmp.offset((sn + i) as isize) =
                        *row.offset((2i32 * i + 1i32) as isize) - *row.offset((i * 2i32) as isize)
                }
                let fresh32 = &mut (*row.offset(0));
                *fresh32 += (*tmp.offset(sn as isize) + *tmp.offset(sn as isize) + 2i32) >> 2i32;
                i = 1i32;
                while i < dn {
                    *row.offset(i as isize) = *row.offset((2i32 * i) as isize)
                        + ((*tmp.offset((sn + (i - 1i32)) as isize)
                            + *tmp.offset((sn + i) as isize)
                            + 2i32)
                            >> 2i32);
                    i += 1
                }
                if width.wrapping_rem(2u32) == 1u32 {
                    *row.offset(i as isize) = *row.offset((2i32 * i) as isize)
                        + ((*tmp.offset((sn + (i - 1i32)) as isize)
                            + *tmp.offset((sn + (i - 1i32)) as isize)
                            + 2i32)
                            >> 2i32)
                }
                memcpy(
                    row.offset(sn as isize) as *mut core::ffi::c_void,
                    tmp.offset(sn as isize) as *const core::ffi::c_void,
                    (dn as OPJ_SIZE_T).wrapping_mul(core::mem::size_of::<OPJ_INT32>()),
                );
            }
        } else if width == 1u32 {
            let fresh33 = &mut (*row.offset(0));
            *fresh33 *= 2i32
        } else {
            let mut i_0: OPJ_INT32 = 0;
            *tmp.offset(sn as isize) = *row.offset(0) - *row.offset(1);
            i_0 = 1i32;
            while i_0 < sn {
                *tmp.offset((sn + i_0) as isize) = *row.offset((2i32 * i_0) as isize)
                    - ((*row.offset((2i32 * i_0 + 1i32) as isize)
                        + *row.offset((2i32 * (i_0 - 1i32) + 1i32) as isize))
                        >> 1i32);
                i_0 += 1
            }
            if width.wrapping_rem(2u32) == 1u32 {
                *tmp.offset((sn + i_0) as isize) = *row.offset((2i32 * i_0) as isize)
                    - *row.offset((2i32 * (i_0 - 1i32) + 1i32) as isize)
            }
            i_0 = 0i32;
            while i_0 < dn - 1i32 {
                *row.offset(i_0 as isize) = *row.offset((2i32 * i_0 + 1i32) as isize)
                    + ((*tmp.offset((sn + i_0) as isize)
                        + *tmp.offset((sn + i_0 + 1i32) as isize)
                        + 2i32)
                        >> 2i32);
                i_0 += 1
            }
            if width.wrapping_rem(2u32) == 0u32 {
                *row.offset(i_0 as isize) = *row.offset((2i32 * i_0 + 1i32) as isize)
                    + ((*tmp.offset((sn + i_0) as isize) + *tmp.offset((sn + i_0) as isize) + 2i32)
                        >> 2i32)
            }
            memcpy(
                row.offset(sn as isize) as *mut core::ffi::c_void,
                tmp.offset(sn as isize) as *const core::ffi::c_void,
                (dn as OPJ_SIZE_T).wrapping_mul(core::mem::size_of::<OPJ_INT32>()),
            );
        };
    }
}

pub(super) fn opj_dwt_fetch_cols_vertical_pass(
    mut arrayIn: *const core::ffi::c_void,
    mut tmpOut: *mut core::ffi::c_void,
    mut height: OPJ_UINT32,
    mut stride_width: OPJ_UINT32,
    mut cols: OPJ_UINT32,
) {
    unsafe {
        let mut array = arrayIn as *const OPJ_INT32;
        let mut tmp = tmpOut as *mut OPJ_INT32;
        if cols == NB_ELTS_V8 {
            let mut k: OPJ_UINT32 = 0;
            k = 0 as OPJ_UINT32;
            while k < height {
                memcpy(
                    tmp.offset((NB_ELTS_V8 * k) as isize) as *mut core::ffi::c_void,
                    array.offset(k.wrapping_mul(stride_width) as isize) as *const core::ffi::c_void,
                    NB_ELTS_V8 as usize * core::mem::size_of::<OPJ_INT32>(),
                );
                k += 1;
            }
        } else {
            let mut k_0: OPJ_UINT32 = 0;
            k_0 = 0 as OPJ_UINT32;
            while k_0 < height {
                let mut c: OPJ_UINT32 = 0;
                c = 0 as OPJ_UINT32;
                while c < cols {
                    *tmp.offset((NB_ELTS_V8 * k_0 + c) as isize) =
                        *array.offset(c.wrapping_add(k_0.wrapping_mul(stride_width)) as isize);
                    c += 1;
                }
                while c < NB_ELTS_V8 {
                    *tmp.offset((NB_ELTS_V8 * k_0 + c) as isize) = 0i32;
                    c += 1;
                }
                k_0 += 1;
            }
        };
    }
}

/* Deinterleave result of forward transform, where cols <= NB_ELTS_V8 */
/* and src contains NB_ELTS_V8 consecutive values for up to NB_ELTS_V8 */
/* columns. */
#[inline]
pub(super) fn opj_dwt_deinterleave_v_cols(
    mut src: *const OPJ_INT32,
    mut dst: *mut OPJ_INT32,
    mut dn: OPJ_INT32,
    mut sn: OPJ_INT32,
    mut stride_width: OPJ_UINT32,
    mut cas: OPJ_INT32,
    mut cols: OPJ_UINT32,
) {
    unsafe {
        let mut k: OPJ_INT32 = 0; /* fallthru */
        let mut i = sn; /* fallthru */
        let mut l_dest = dst; /* fallthru */
        let mut l_src = src.offset((cas * NB_ELTS_V8 as i32) as isize); /* fallthru */
        k = 0i32; /* fallthru */
        while k < 2i32 {
            while i > 0 {
                i -= 1;
                if cols == NB_ELTS_V8 {
                    memcpy(
                        l_dest as *mut core::ffi::c_void,
                        l_src as *const core::ffi::c_void,
                        NB_ELTS_V8 as usize * core::mem::size_of::<OPJ_INT32>(),
                    );
                } else {
                    *l_dest = *l_src;
                    if cols <= 7 {
                        for c in 1..cols {
                            *l_dest.offset(c as isize) = *l_src.offset(c as isize);
                        }
                    }
                }
                l_dest = l_dest.offset(stride_width as isize);
                l_src = l_src.offset((2 * NB_ELTS_V8) as isize)
            }
            l_dest = dst.add((sn as OPJ_SIZE_T).wrapping_mul(stride_width as OPJ_SIZE_T));
            l_src = src.offset(((1 - cas) * NB_ELTS_V8 as i32) as isize);
            i = dn;
            k += 1
        }
    }
}

/* Forward 5-3 transform, for the vertical pass, processing cols columns */
/* where cols <= NB_ELTS_V8 */
pub(super) unsafe extern "C" fn opj_dwt_encode_and_deinterleave_v(
    mut arrayIn: *mut core::ffi::c_void,
    mut tmpIn: *mut core::ffi::c_void,
    mut height: OPJ_UINT32,
    mut even: OPJ_BOOL,
    mut stride_width: OPJ_UINT32,
    mut cols: OPJ_UINT32,
) {
    let mut array = arrayIn as *mut OPJ_INT32;
    let sn = (height + if even != 0 { 1 } else { 0 }) >> 1;
    let dn = height - sn;
    opj_dwt_fetch_cols_vertical_pass(arrayIn, tmpIn, height, stride_width, cols);

    let mut tmp = tmpIn as *mut OPJ_INT32;
    let mut c: OPJ_UINT32 = 0;
    let mut i: OPJ_UINT32 = 0;

    let _sc_mut = |i: u32, c: u32| -> &'static mut i32 {
        &mut *(tmp.offset((i * 2 * NB_ELTS_V8 + c) as isize))
    };

    let _sc = |i: u32, c: u32| -> i32 { *_sc_mut(i, c) };

    let _dc_mut = |i: u32, c: u32| -> &'static mut i32 {
        &mut *(tmp.offset(((1 + i * 2) * NB_ELTS_V8 + c) as isize))
    };

    let _dc = |i: u32, c: u32| -> i32 { *_dc_mut(i, c) };

    if even != 0 {
        if height > 1 {
            i = 0 as OPJ_UINT32;
            while i + 1 < sn {
                c = 0 as OPJ_UINT32;
                while c < NB_ELTS_V8 {
                    *_dc_mut(i, c) -= (_sc(i, c) + _sc(i + 1, c)) >> 1;
                    c += 1
                }
                i += 1
            }
            if height % 2 == 0 {
                c = 0 as OPJ_UINT32;
                while c < NB_ELTS_V8 {
                    *_dc_mut(i, c) -= _sc(i, c);
                    c += 1
                }
            }
            c = 0 as OPJ_UINT32;
            while c < NB_ELTS_V8 {
                *_sc_mut(0, c) += (_dc(0, c) + _dc(0, c) + 2) >> 2;
                c += 1
            }
            i = 1 as OPJ_UINT32;
            while i < dn {
                c = 0 as OPJ_UINT32;
                while c < NB_ELTS_V8 {
                    *_sc_mut(i, c) += (_dc(i - 1, c) + _dc(i, c) + 2) >> 2;
                    c += 1
                }
                i += 1
            }
            if height % 2 == 1 {
                c = 0 as OPJ_UINT32;
                while c < NB_ELTS_V8 {
                    *_sc_mut(i, c) += (_dc(i - 1, c) + _dc(i - 1, c) + 2) >> 2;
                    c += 1
                }
            }
        }
    } else if height == 1 {
        c = 0 as OPJ_UINT32;
        while c < NB_ELTS_V8 {
            *_sc_mut(0, c) *= 2;
            c += 1
        }
    } else {
        c = 0 as OPJ_UINT32;
        while c < NB_ELTS_V8 {
            *_sc_mut(0, c) -= _dc(0, c);
            c += 1
        }
        i = 1 as OPJ_UINT32;
        while i < sn {
            c = 0 as OPJ_UINT32;
            while c < NB_ELTS_V8 {
                *_sc_mut(i, c) -= (_dc(i, c) + _dc(i - 1, c)) >> 1;
                c += 1
            }
            i += 1
        }
        if height % 2 == 1 {
            c = 0 as OPJ_UINT32;
            while c < NB_ELTS_V8 {
                *_sc_mut(i, c) -= _dc(i - 1, c);
                c += 1
            }
        }
        i = 0 as OPJ_UINT32;
        while i + 1 < dn {
            c = 0 as OPJ_UINT32;
            while c < NB_ELTS_V8 {
                *_dc_mut(i, c) += (_sc(i, c) + _sc(i + 1, c) + 2) >> 2;
                c += 1
            }
            i += 1
        }
        if height % 2 == 0 {
            c = 0 as OPJ_UINT32;
            while c < NB_ELTS_V8 {
                *_dc_mut(i, c) += (_sc(i, c) + _sc(i, c) + 2) >> 2;
                c += 1
            }
        }
    }
    if cols == NB_ELTS_V8 {
        opj_dwt_deinterleave_v_cols(
            tmp,
            array,
            dn as OPJ_INT32,
            sn as OPJ_INT32,
            stride_width,
            if even != 0 { 0i32 } else { 1i32 },
            NB_ELTS_V8,
        );
    } else {
        opj_dwt_deinterleave_v_cols(
            tmp,
            array,
            dn as OPJ_INT32,
            sn as OPJ_INT32,
            stride_width,
            if even != 0 { 0i32 } else { 1i32 },
            cols,
        );
    };
}


