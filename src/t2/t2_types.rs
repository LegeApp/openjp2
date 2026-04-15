use crate::openjpeg::*;

/// Typed mode for T2 encode operations (replaces `J2K_T2_MODE` / `THRESH_CALC` / `FINAL_PASS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum T2Mode {
    ThresholdCalc,
    FinalPass,
}

impl T2Mode {
    /// Convert from the legacy `J2K_T2_MODE` constant.
    #[inline]
    pub fn from_legacy(mode: super::J2K_T2_MODE) -> Self {
        if mode == super::FINAL_PASS {
            T2Mode::FinalPass
        } else {
            T2Mode::ThresholdCalc
        }
    }

    /// Convert back to the legacy constant (for transitional call sites).
    #[inline]
    pub fn to_legacy(self) -> super::J2K_T2_MODE {
        match self {
            T2Mode::ThresholdCalc => super::THRESH_CALC,
            T2Mode::FinalPass => super::FINAL_PASS,
        }
    }
}

/// Owning T2 codec handle. Replaces the heap-allocated `opj_t2` + `opj_t2_create/destroy`.
///
/// During the transition period the fields remain raw pointers (matching how callers supply them),
/// but the struct is stack-allocated and Drop is a no-op (the pointers are borrowed from TCD).
#[derive(Copy, Clone, Default)]
pub(crate) struct T2Codec {
    pub image: *mut opj_image_t,
    pub cp: *mut opj_cp_t,
}

impl T2Codec {
    #[inline]
    pub fn new(image: *mut opj_image_t, cp: *mut opj_cp_t) -> Self {
        Self { image, cp }
    }
}

// Legacy aliases (so existing `opj_t2_t` / `opj_t2` references keep compiling).
pub(crate) type opj_t2 = T2Codec;
pub(crate) type opj_t2_t = T2Codec;
