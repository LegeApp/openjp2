use crate::openjpeg::*;

// =============================================================================
// Slice-backed bit I/O (canonical API for T2 / TGT)
// =============================================================================

/// Big-endian bit writer over a fixed output slice (packet header, etc.).
pub struct BioWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
    reg: u32,
    ct: u32,
}

impl<'a> BioWriter<'a> {
    #[inline]
    pub fn new(buf: &'a mut [u8]) -> Self {
        Self {
            buf,
            pos: 0,
            reg: 0,
            ct: 8,
        }
    }

    #[inline]
    pub fn bytes_written(&self) -> usize {
        self.pos
    }

    fn byteout(&mut self) -> bool {
        self.reg = self.reg << 8 & 0xffff;
        self.ct = if self.reg == 0xff00 { 7 } else { 8 };
        if self.pos >= self.buf.len() {
            return false;
        }
        self.buf[self.pos] = (self.reg >> 8) as u8;
        self.pos += 1;
        true
    }

    pub fn putbit(&mut self, b: u32) {
        if self.ct == 0 {
            self.byteout();
        }
        self.ct = self.ct.wrapping_sub(1);
        self.reg |= b << self.ct;
    }

    pub fn write(&mut self, v: u32, n: u32) {
        assert!(n > 0 && n <= 32);
        for i in (0..n as i32).rev() {
            self.putbit((v >> i) & 1);
        }
    }

    pub fn flush(&mut self) -> bool {
        if !self.byteout() {
            return false;
        }
        if self.ct == 7 && !self.byteout() {
            return false;
        }
        true
    }
}

/// Big-endian bit reader over a fixed input slice (packet header, etc.).
pub struct BioReader<'a> {
    data: &'a [u8],
    pos: usize,
    reg: u32,
    ct: u32,
}

impl<'a> BioReader<'a> {
    #[inline]
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            reg: 0,
            ct: 0,
        }
    }

    /// # Safety
    /// `ptr` must be valid for `len` bytes (packet header bounds).
    #[inline]
    pub unsafe fn from_raw_parts(ptr: *mut OPJ_BYTE, len: u32) -> Self {
        Self::new(core::slice::from_raw_parts(ptr as *const u8, len as usize))
    }

    #[inline]
    pub fn bytes_consumed(&self) -> usize {
        self.pos
    }

    fn bytein(&mut self) -> bool {
        self.reg = self.reg << 8 & 0xffff;
        self.ct = if self.reg == 0xff00 { 7 } else { 8 };
        if self.pos >= self.data.len() {
            return false;
        }
        self.reg |= self.data[self.pos] as u32;
        self.pos += 1;
        true
    }

    fn getbit(&mut self) -> u32 {
        if self.ct == 0 {
            self.bytein();
        }
        self.ct = self.ct.wrapping_sub(1);
        (self.reg >> self.ct) & 1
    }

    pub fn read(&mut self, n: u32) -> u32 {
        assert!(n > 0);
        let mut v = 0u32;
        for i in (0..n as i32).rev() {
            v |= self.getbit() << i;
        }
        v
    }

    pub fn inalign(&mut self) -> bool {
        if self.reg & 0xff == 0xff && !self.bytein() {
            return false;
        }
        self.ct = 0;
        true
    }
}
