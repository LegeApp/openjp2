use super::openjpeg::*;

extern "C" {
    fn memcpy(
        _: *mut core::ffi::c_void,
        _: *const core::ffi::c_void,
        _: usize,
    ) -> *mut core::ffi::c_void;
}

#[cfg(not(feature = "std"))]
extern "C" {
    fn malloc(_: usize) -> *mut core::ffi::c_void;
    fn calloc(_: usize, _: usize) -> *mut core::ffi::c_void;
    fn realloc(_: *mut core::ffi::c_void, _: usize) -> *mut core::ffi::c_void;
    fn free(_: *mut core::ffi::c_void);
}

/*
 * The copyright in this software is being made available under the 2-clauses
 * BSD License, included below. This software may be subject to other third
 * party and contributor rights, including patent rights, and no such rights
 * are granted under this license.
 *
 * Copyright (c) 2015, Mathieu Malaterre <mathieu.malaterre@gmail.com>
 * Copyright (c) 2015, Matthieu Darbois
 * All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions
 * are met:
 * 1. Redistributions of source code must retain the above copyright
 *    notice, this list of conditions and the following disclaimer.
 * 2. Redistributions in binary form must reproduce the above copyright
 *    notice, this list of conditions and the following disclaimer in the
 *    documentation and/or other materials provided with the distribution.
 *
 * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS `AS IS'
 * AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 * IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 * ARE DISCLAIMED.  IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
 * LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
 * CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
 * SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
 * INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
 * CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
 * ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 * POSSIBILITY OF SUCH DAMAGE.
 */

#[cfg(feature = "std")]
mod rust_alloc {
    use super::*;
    use std::alloc::{alloc, dealloc, Layout};

    #[repr(C)]
    struct Header {
        base: *mut u8,
        total: usize,
        size: usize,
        layout_align: usize,
        user_align: usize,
    }

    #[inline]
    const fn align_up(value: usize, align: usize) -> usize {
        (value + (align - 1)) & !(align - 1)
    }

    #[inline]
    unsafe fn alloc_aligned(
        user_align: usize,
        size: usize,
        zeroed: bool,
    ) -> *mut core::ffi::c_void {
        /* alignment shall be power of 2 */
        assert!(user_align != 0 && user_align & user_align.wrapping_sub(1) == 0);
        /* alignment shall be at least sizeof(void*) */
        assert!(user_align >= core::mem::size_of::<*mut core::ffi::c_void>());
        if size == 0 {
            return std::ptr::null_mut();
        }

        let header_size = core::mem::size_of::<Header>();
        let layout_align = user_align.max(core::mem::align_of::<Header>());
        let total = header_size
            .saturating_add(size)
            .saturating_add(user_align.saturating_sub(1));
        let layout = match Layout::from_size_align(total, layout_align) {
            Ok(l) => l,
            Err(_) => return std::ptr::null_mut(),
        };

        let base = alloc(layout);
        if base.is_null() {
            return std::ptr::null_mut();
        }
        if zeroed {
            base.write_bytes(0, total);
        }

        let user = align_up(base as usize + header_size, user_align) as *mut u8;
        let header_ptr = user.sub(header_size) as *mut Header;
        (*header_ptr) = Header {
            base,
            total,
            size,
            layout_align,
            user_align,
        };
        user as *mut core::ffi::c_void
    }

    #[inline]
    unsafe fn header_from_user(ptr: *mut core::ffi::c_void) -> *mut Header {
        (ptr as *mut u8).sub(core::mem::size_of::<Header>()) as *mut Header
    }

    #[inline]
    unsafe fn free(ptr: *mut core::ffi::c_void) {
        if ptr.is_null() {
            return;
        }

        // Safety: Check if pointer looks like it came from our allocator
        let ptr_addr = ptr as usize;
        if ptr_addr < core::mem::size_of::<Header>() {
            eprintln!(
                "Warning: Invalid pointer address {}, skipping free",
                ptr_addr
            );
            return;
        }

        let header = header_from_user(ptr);

        // Safety: Validate header fields before dereferencing
        let base = (*header).base;
        let total = (*header).total;
        let layout_align = (*header).layout_align;

        // Check if header looks corrupted
        if total == 0 || total > 1024 * 1024 * 1024 {
            // 1GB max sanity check
            eprintln!(
                "Warning: Suspicious total size {} in malloc header, skipping free",
                total
            );
            return;
        }

        // Safety: Validate alignment is power of 2 and size is valid
        if layout_align == 0 || !layout_align.is_power_of_two() || layout_align > 4096 {
            // Fallback: use minimum alignment if corrupted
            eprintln!(
                "Warning: Invalid alignment {} in malloc header, using fallback",
                layout_align
            );
            let safe_align = core::mem::align_of::<*mut u8>().max(8);
            let layout = match Layout::from_size_align(total, safe_align) {
                Ok(layout) => layout,
                Err(_) => {
                    eprintln!(
                        "Warning: Invalid size {} in malloc header, skipping free",
                        total
                    );
                    return;
                }
            };
            dealloc(base, layout);
        } else {
            let layout = match Layout::from_size_align(total, layout_align) {
                Ok(layout) => layout,
                Err(_) => {
                    eprintln!("Warning: Invalid size/alignment in malloc header, skipping free");
                    return;
                }
            };
            dealloc(base, layout);
        }
    }

    #[inline]
    unsafe fn realloc_aligned(
        ptr: *mut core::ffi::c_void,
        new_size: usize,
    ) -> *mut core::ffi::c_void {
        if new_size == 0 {
            // Preserve legacy semantics: do not free, return null.
            return std::ptr::null_mut();
        }
        if ptr.is_null() {
            return alloc_aligned(
                core::mem::size_of::<*mut core::ffi::c_void>(),
                new_size,
                false,
            );
        }

        let header = header_from_user(ptr);
        let old_size = (*header).size;
        let user_align = (*header).user_align;

        let new_ptr = alloc_aligned(user_align, new_size, false);
        if new_ptr.is_null() {
            return std::ptr::null_mut();
        }
        core::ptr::copy_nonoverlapping(
            ptr as *const u8,
            new_ptr as *mut u8,
            old_size.min(new_size),
        );
        free(ptr);
        new_ptr
    }

    pub(crate) unsafe fn opj_malloc(size: size_t) -> *mut core::ffi::c_void {
        alloc_aligned(
            core::mem::size_of::<*mut core::ffi::c_void>(),
            size as usize,
            false,
        )
    }

    pub(crate) unsafe fn opj_calloc(num: size_t, size: size_t) -> *mut core::ffi::c_void {
        if num == 0 || size == 0 {
            return std::ptr::null_mut();
        }
        alloc_aligned(
            core::mem::size_of::<*mut core::ffi::c_void>(),
            num.saturating_mul(size) as usize,
            true,
        )
    }

    pub(crate) unsafe fn opj_realloc(
        ptr: *mut core::ffi::c_void,
        new_size: size_t,
    ) -> *mut core::ffi::c_void {
        realloc_aligned(ptr, new_size as usize)
    }

    pub(crate) unsafe fn opj_free(ptr: *mut core::ffi::c_void) {
        free(ptr)
    }

    pub(crate) unsafe fn opj_aligned_alloc_n(
        alignment: size_t,
        size: size_t,
    ) -> *mut core::ffi::c_void {
        alloc_aligned(alignment as usize, size as usize, false)
    }

    pub(crate) unsafe fn opj_aligned_realloc_n(
        ptr: *mut core::ffi::c_void,
        alignment: size_t,
        new_size: size_t,
    ) -> *mut core::ffi::c_void {
        if ptr.is_null() {
            return alloc_aligned(alignment as usize, new_size as usize, false);
        }
        // Keep old alignment from header; ignore the provided alignment (it must match).
        realloc_aligned(ptr, new_size as usize)
    }

    pub(crate) unsafe fn opj_aligned_free(ptr: *mut core::ffi::c_void) {
        free(ptr)
    }
}

#[inline]
fn opj_aligned_alloc_n(mut alignment: size_t, mut size: size_t) -> *mut core::ffi::c_void {
    unsafe {
        #[cfg(feature = "std")]
        return rust_alloc::opj_aligned_alloc_n(alignment, size);

        #[cfg(not(feature = "std"))]
        {
            /* alignment shall be power of 2 */
            assert!(alignment != 0 && alignment & alignment.wrapping_sub(1) == 0);
            /* alignment shall be at least sizeof(void*) */
            assert!(alignment >= core::mem::size_of::<*mut core::ffi::c_void>());
            if size == 0 {
                /* prevent implementation defined behavior of realloc */
                return std::ptr::null_mut::<core::ffi::c_void>();
            }
            #[cfg(windows)]
            {
                libc::aligned_malloc(size, alignment)
            }
            #[cfg(not(windows))]
            {
                let mut ptr = std::ptr::null_mut::<core::ffi::c_void>();
                if libc::posix_memalign(&mut ptr, alignment, size) != 0 {
                    ptr = std::ptr::null_mut::<core::ffi::c_void>()
                }
                ptr
            }
        }
    }
}

#[inline]
fn opj_aligned_realloc_n(
    mut ptr: *mut core::ffi::c_void,
    mut alignment: size_t,
    mut new_size: size_t,
) -> *mut core::ffi::c_void {
    unsafe {
        #[cfg(feature = "std")]
        return rust_alloc::opj_aligned_realloc_n(ptr, alignment, new_size);

        #[cfg(not(feature = "std"))]
        {
            let mut r_ptr = std::ptr::null_mut::<core::ffi::c_void>();
            /* alignment shall be power of 2 */

            /* alignment shall be at least sizeof(void*) */
            assert!(alignment != 0 && alignment & alignment.wrapping_sub(1) == 0);
            assert!(alignment >= core::mem::size_of::<*mut core::ffi::c_void>());
            if new_size == 0 {
                // TODO: doesn't this leak memory?
                /* prevent implementation defined behavior of realloc */
                return std::ptr::null_mut::<core::ffi::c_void>();
            }

            /* no portable aligned realloc */
            #[cfg(windows)]
            {
                #[link_name = "_aligned_realloc"]
                extern "C" fn aligned_realloc(
                    memblock: *mut core::ffi::c_void,
                    size: size_t,
                    alignment: size_t,
                ) -> *mut core::ffi::c_void;
                r_ptr = aligned_realloc(ptr, new_size, alignment)
            }
            #[cfg(not(windows))]
            {
                /* glibc doc states one can mix aligned malloc with realloc */
                r_ptr = realloc(ptr, new_size); /* fast path */
                /* we simply use `size_t` to cast, since we are only interest in binary AND
                 * operator */
                if r_ptr as size_t & alignment.wrapping_sub(1) != 0 {
                    let mut a_ptr = opj_aligned_alloc_n(alignment, new_size);
                    if !a_ptr.is_null() {
                        core::ptr::copy_nonoverlapping(
                            r_ptr as *const u8,
                            a_ptr as *mut u8,
                            new_size as usize,
                        );
                    }
                    free(r_ptr);
                    r_ptr = a_ptr
                }
            }
            r_ptr
        }
    }
}

pub(crate) fn opj_malloc(mut size: size_t) -> *mut core::ffi::c_void {
    #[cfg(feature = "std")]
    unsafe {
        return rust_alloc::opj_malloc(size);
    }
    #[cfg(not(feature = "std"))]
    unsafe {
        if size == 0 {
            /* prevent implementation defined behavior of realloc */
            return std::ptr::null_mut::<core::ffi::c_void>();
        }
        malloc(size)
    }
}

pub(crate) fn opj_calloc(mut num: size_t, mut size: size_t) -> *mut core::ffi::c_void {
    #[cfg(feature = "std")]
    unsafe {
        return rust_alloc::opj_calloc(num, size);
    }
    #[cfg(not(feature = "std"))]
    unsafe {
        if num == 0 || size == 0 {
            /* prevent implementation defined behavior of realloc */
            return std::ptr::null_mut::<core::ffi::c_void>();
        }
        calloc(num, size)
    }
}

pub(crate) fn opj_aligned_malloc(mut size: size_t) -> *mut core::ffi::c_void {
    opj_aligned_alloc_n(16u32 as size_t, size)
}

pub(crate) fn opj_aligned_realloc(
    mut ptr: *mut core::ffi::c_void,
    mut size: size_t,
) -> *mut core::ffi::c_void {
    opj_aligned_realloc_n(ptr, 16u32 as size_t, size)
}

pub(crate) fn opj_aligned_32_malloc(mut size: size_t) -> *mut core::ffi::c_void {
    opj_aligned_alloc_n(32u32 as size_t, size)
}

pub(crate) fn opj_aligned_32_realloc(
    mut ptr: *mut core::ffi::c_void,
    mut size: size_t,
) -> *mut core::ffi::c_void {
    opj_aligned_realloc_n(ptr, 32u32 as size_t, size)
}

pub(crate) fn opj_aligned_free(mut ptr: *mut core::ffi::c_void) {
    #[cfg(feature = "std")]
    unsafe {
        rust_alloc::opj_aligned_free(ptr)
    }
    #[cfg(not(feature = "std"))]
    unsafe {
        #[cfg(windows)]
        {
            libc::aligned_free(ptr);
        }
        #[cfg(not(windows))]
        {
            free(ptr);
        }
    }
}

pub(crate) fn opj_realloc(
    mut ptr: *mut core::ffi::c_void,
    mut new_size: size_t,
) -> *mut core::ffi::c_void {
    #[cfg(feature = "std")]
    unsafe {
        return rust_alloc::opj_realloc(ptr, new_size);
    }
    #[cfg(not(feature = "std"))]
    unsafe {
        if new_size == 0 {
            /* prevent implementation defined behavior of realloc */
            return std::ptr::null_mut::<core::ffi::c_void>();
        }
        realloc(ptr, new_size)
    }
}

pub(crate) fn opj_free(mut ptr: *mut core::ffi::c_void) {
    #[cfg(feature = "std")]
    unsafe {
        rust_alloc::opj_free(ptr)
    }
    #[cfg(not(feature = "std"))]
    unsafe {
        free(ptr);
    }
}

/// RAII wrapper for aligned heap allocations.
///
/// Allocates `count` elements of type `T` with the specified byte alignment,
/// zero-initialized. Frees on drop. Provides `as_mut_ptr()` for legacy code
/// that still works with raw pointers.
pub(crate) struct AlignedVec<T> {
    ptr: *mut T,
    layout: core::alloc::Layout,
}

impl<T> AlignedVec<T> {
    /// Allocate `count` zero-initialized elements with `align`-byte alignment.
    /// Returns `None` if `count` is 0 or allocation fails.
    pub fn new(count: usize, align: usize) -> Option<Self> {
        if count == 0 {
            return None;
        }
        let size = count.checked_mul(core::mem::size_of::<T>())?;
        let layout = core::alloc::Layout::from_size_align(size, align).ok()?;
        let ptr = unsafe { std::alloc::alloc_zeroed(layout) } as *mut T;
        if ptr.is_null() {
            None
        } else {
            Some(Self { ptr, layout })
        }
    }

    /// Raw pointer for legacy code. Valid for the lifetime of this `AlignedVec`.
    pub fn as_mut_ptr(&self) -> *mut T {
        self.ptr
    }

    /// Number of elements in this allocation.
    pub fn len(&self) -> usize {
        self.layout.size() / core::mem::size_of::<T>()
    }

    /// Borrow as a mutable slice. This is the preferred access method.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        unsafe { core::slice::from_raw_parts_mut(self.ptr, self.len()) }
    }

    /// Borrow as an immutable slice.
    pub fn as_slice(&self) -> &[T] {
        unsafe { core::slice::from_raw_parts(self.ptr, self.len()) }
    }
}

impl<T> Drop for AlignedVec<T> {
    fn drop(&mut self) {
        unsafe {
            std::alloc::dealloc(self.ptr as *mut u8, self.layout);
        }
    }
}
