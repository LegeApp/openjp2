use crate::openjpeg::*;

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct opj_bio {
    pub start: *mut OPJ_BYTE,
    pub end: *mut OPJ_BYTE,
    pub bp: *mut OPJ_BYTE,
    pub buf: OPJ_UINT32,
    pub ct: OPJ_UINT32,
}
pub type opj_bio_t = opj_bio;

impl opj_bio {
    fn byteout(&mut self) -> bool {
        unsafe {
            self.buf = self.buf << 8 & 0xffff;
            self.ct = if self.buf == 0xff00 { 7 } else { 8 } as OPJ_UINT32;
            if self.bp as usize >= self.end as usize {
                return false;
            }
            *self.bp = (self.buf >> 8) as OPJ_BYTE;
            self.bp = self.bp.offset(1);
            true
        }
    }

    fn bytein(&mut self) -> bool {
        unsafe {
            self.buf = self.buf << 8 & 0xffff;
            self.ct = if self.buf == 0xff00 { 7 } else { 8 } as OPJ_UINT32;
            if self.bp as usize >= self.end as usize {
                return false;
            }
            self.buf |= *self.bp as OPJ_UINT32;
            self.bp = self.bp.offset(1);
            true
        }
    }

    fn getbit(&mut self) -> OPJ_UINT32 {
        if self.ct == 0 {
            self.bytein();
        }
        self.ct = self.ct.wrapping_sub(1);
        (self.buf >> self.ct) & 1
    }

    fn putbit(&mut self, b: OPJ_UINT32) {
        if self.ct == 0 {
            self.byteout();
        }
        self.ct = self.ct.wrapping_sub(1);
        self.buf |= b << self.ct;
    }

    fn numbytes(&self) -> isize {
        unsafe { self.bp.offset_from(self.start) }
    }

    fn init_enc(&mut self, bp: *mut OPJ_BYTE, len: OPJ_UINT32) {
        unsafe {
            self.start = bp;
            self.end = bp.offset(len as isize);
            self.bp = bp;
            self.buf = 0;
            self.ct = 8;
        }
    }

    fn init_dec(&mut self, bp: *mut OPJ_BYTE, len: OPJ_UINT32) {
        unsafe {
            self.start = bp;
            self.end = bp.offset(len as isize);
            self.bp = bp;
            self.buf = 0;
            self.ct = 0;
        }
    }

    fn write(&mut self, v: OPJ_UINT32, n: OPJ_UINT32) {
        assert!(n > 0 && n <= 32);
        for i in (0..n as i32).rev() {
            self.putbit((v >> i) & 1);
        }
    }

    fn read(&mut self, n: OPJ_UINT32) -> OPJ_UINT32 {
        assert!(n > 0);
        let mut v: OPJ_UINT32 = 0;
        for i in (0..n as i32).rev() {
            v |= self.getbit() << i;
        }
        v
    }

    fn flush(&mut self) -> OPJ_BOOL {
        if !self.byteout() {
            return 0;
        }
        if self.ct == 7 && !self.byteout() {
            return 0;
        }
        1
    }

    fn inalign(&mut self) -> OPJ_BOOL {
        if self.buf & 0xff == 0xff && !self.bytein() {
            return 0;
        }
        self.ct = 0;
        1
    }
}
/* *
Write a byte
@param bio BIO handle
@return Returns OPJ_TRUE if successful, returns OPJ_FALSE otherwise
*/
/*@}*/
/*@}*/
/*
==========================================================
   local functions
==========================================================
*/
fn opj_bio_byteout(mut bio: *mut opj_bio_t) -> OPJ_BOOL {
    unsafe { (*bio).byteout() as OPJ_BOOL }
}
/* *
Read a byte
@param bio BIO handle
@return Returns OPJ_TRUE if successful, returns OPJ_FALSE otherwise
*/
fn opj_bio_bytein(mut bio: *mut opj_bio_t) -> OPJ_BOOL {
    unsafe { (*bio).bytein() as OPJ_BOOL }
}
/*
 * The copyright in this software is being made available under the 2-clauses
 * BSD License, included below. This software may be subject to other third
 * party and contributor rights, including patent rights, and no such rights
 * are granted under this license.
 *
 * Copyright (c) 2002-2014, Universite catholique de Louvain (UCL), Belgium
 * Copyright (c) 2002-2014, Professor Benoit Macq
 * Copyright (c) 2001-2003, David Janssens
 * Copyright (c) 2002-2003, Yannick Verschueren
 * Copyright (c) 2003-2007, Francois-Olivier Devaux
 * Copyright (c) 2003-2014, Antonin Descampe
 * Copyright (c) 2005, Herve Drolon, FreeImage Team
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
/* * @defgroup BIO BIO - Individual bit input-output stream */
/*@{*/
/* * @name Local static functions */
/*@{*/
/* *
Read a bit
@param bio BIO handle
@return Returns the read bit
*/
fn opj_bio_getbit(mut bio: *mut opj_bio_t) -> OPJ_UINT32 {
    unsafe { (*bio).getbit() }
}
/*
==========================================================
   Bit Input/Output interface
==========================================================
*/

pub(crate) fn opj_bio_create() -> *mut opj_bio_t {
    /* && (n <= 32U)*/
    Box::into_raw(Box::new(opj_bio_t::default()))
}

pub(crate) fn opj_bio_destroy(mut bio: *mut opj_bio_t) {
    if !bio.is_null() {
        unsafe {
            drop(Box::from_raw(bio));
        }
    };
}

pub(crate) fn opj_bio_numbytes(mut bio: *mut opj_bio_t) -> isize {
    unsafe { (*bio).numbytes() }
}

pub(crate) fn opj_bio_init_enc(
    mut bio: *mut opj_bio_t,
    mut bp: *mut OPJ_BYTE,
    mut len: OPJ_UINT32,
) {
    unsafe { (*bio).init_enc(bp, len) }
}

pub(crate) fn opj_bio_init_dec(
    mut bio: *mut opj_bio_t,
    mut bp: *mut OPJ_BYTE,
    mut len: OPJ_UINT32,
) {
    unsafe { (*bio).init_dec(bp, len) }
}
/* *
Write a bit
@param bio BIO handle
@param b Bit to write (0 or 1)
*/

pub(crate) fn opj_bio_putbit(mut bio: *mut opj_bio_t, mut b: OPJ_UINT32) {
    unsafe { (*bio).putbit(b) }
}

pub(crate) fn opj_bio_write(mut bio: *mut opj_bio_t, mut v: OPJ_UINT32, mut n: OPJ_UINT32) {
    unsafe { (*bio).write(v, n) }
}

pub(crate) fn opj_bio_read(mut bio: *mut opj_bio_t, mut n: OPJ_UINT32) -> OPJ_UINT32 {
    unsafe { (*bio).read(n) }
}

pub(crate) fn opj_bio_flush(mut bio: *mut opj_bio_t) -> OPJ_BOOL {
    unsafe { (*bio).flush() }
}

pub(crate) fn opj_bio_inalign(mut bio: *mut opj_bio_t) -> OPJ_BOOL {
    unsafe { (*bio).inalign() }
}
