use crate::openjpeg::*;

#[derive(Copy, Clone, Default)]
pub struct opj_bio {
    pub start: *mut OPJ_BYTE,
    pub end: *mut OPJ_BYTE,
    pub bp: *mut OPJ_BYTE,
    pub buf: OPJ_UINT32,
    pub ct: OPJ_UINT32,
}
pub type opj_bio_t = opj_bio;

// ===================================================================
//  Safe &mut self methods on opj_bio
// ===================================================================
impl opj_bio {
    /// Write a byte from the bit buffer to the output stream.
    fn byteout(&mut self) -> bool {
        unsafe {
            self.buf = self.buf << 8 & 0xffff;
            self.ct = if self.buf == 0xff00 { 7 } else { 8 };
            if self.bp as usize >= self.end as usize {
                return false;
            }
            *self.bp = (self.buf >> 8) as OPJ_BYTE;
            self.bp = self.bp.offset(1);
            true
        }
    }

    /// Read a byte from the input stream into the bit buffer.
    fn bytein(&mut self) -> bool {
        unsafe {
            self.buf = self.buf << 8 & 0xffff;
            self.ct = if self.buf == 0xff00 { 7 } else { 8 };
            if self.bp as usize >= self.end as usize {
                return false;
            }
            self.buf |= *self.bp as u32;
            self.bp = self.bp.offset(1);
            true
        }
    }

    /// Read a single bit.
    fn getbit(&mut self) -> u32 {
        if self.ct == 0 {
            self.bytein();
        }
        self.ct -= 1;
        (self.buf >> self.ct) & 1
    }

    /// Write a single bit.
    pub fn putbit(&mut self, b: u32) {
        if self.ct == 0 {
            self.byteout();
        }
        self.ct -= 1;
        self.buf |= b << self.ct;
    }

    /// Number of bytes written/read so far.
    pub fn numbytes(&self) -> isize {
        unsafe { self.bp.offset_from(self.start) }
    }

    /// Initialize for encoding into the given buffer.
    pub fn init_enc(&mut self, bp: *mut OPJ_BYTE, len: u32) {
        unsafe {
            self.start = bp;
            self.end = bp.offset(len as isize);
            self.bp = bp;
            self.buf = 0;
            self.ct = 8;
        }
    }

    /// Initialize for decoding from the given buffer.
    pub fn init_dec(&mut self, bp: *mut OPJ_BYTE, len: u32) {
        unsafe {
            self.start = bp;
            self.end = bp.offset(len as isize);
            self.bp = bp;
            self.buf = 0;
            self.ct = 0;
        }
    }

    /// Write `n` bits (MSB-first) from value `v`.
    pub fn write(&mut self, v: u32, n: u32) {
        assert!(n > 0 && n <= 32);
        for i in (0..n as i32).rev() {
            self.putbit((v >> i) & 1);
        }
    }

    /// Read `n` bits (MSB-first) and return the value.
    pub fn read(&mut self, n: u32) -> u32 {
        assert!(n > 0);
        let mut v = 0u32;
        for i in (0..n as i32).rev() {
            v |= self.getbit() << i;
        }
        v
    }

    /// Flush the bit buffer to the output stream.
    pub fn flush(&mut self) -> bool {
        if !self.byteout() {
            return false;
        }
        if self.ct == 7 && !self.byteout() {
            return false;
        }
        true
    }

    /// Align the bit stream for reading (input alignment).
    pub fn inalign(&mut self) -> bool {
        if self.buf & 0xff == 0xff && !self.bytein() {
            return false;
        }
        self.ct = 0;
        true
    }
}

// All callers now use opj_bio methods directly — legacy wrappers removed.
