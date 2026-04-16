//! HT block / bitstream decode errors (HTJ2K Tier-1).

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HtDecodeError {
    InvalidLengths,
    BitUnderflow,
    UnexpectedEndOfMel,
    UnexpectedEndOfVlc,
    UnexpectedEndOfMagSgn,
    InvalidUnstuffSequence,
    InvalidCodeblock,
    UnsupportedMode,
    InternalInvariant(&'static str),
}

impl core::fmt::Display for HtDecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self, f)
    }
}

#[cfg(feature = "std")]
impl std::error::Error for HtDecodeError {}
