use core::fmt;

pub(crate) type Jp2Result<T> = Result<T, Jp2Error>;

#[derive(Debug)]
pub(crate) enum Jp2Error {
    Truncated(&'static str),
    InvalidBox(&'static str),
    InvalidField(String),
    StreamError(&'static str),
    UnsupportedFeature(&'static str),
}

impl fmt::Display for Jp2Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Jp2Error::Truncated(ctx) => write!(f, "Truncated {}", ctx),
            Jp2Error::InvalidBox(msg) => write!(f, "{}", msg),
            Jp2Error::InvalidField(msg) => write!(f, "{}", msg),
            Jp2Error::StreamError(msg) => write!(f, "Stream error: {}", msg),
            Jp2Error::UnsupportedFeature(msg) => write!(f, "Unsupported: {}", msg),
        }
    }
}
