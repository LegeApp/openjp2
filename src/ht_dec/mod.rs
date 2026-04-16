//! HTJ2K block decoder (split from `ht_dec.rs`).

mod block;
mod buffers;
pub mod errors;
mod frwd;
mod helpers;
mod luts;
mod mel;
mod options;
mod phases;
mod rev;
mod state;
mod types;
pub(crate) mod uvlc;

#[cfg(test)]
mod phase0_tests;

pub(crate) use block::opj_t1_ht_decode_cblk;
pub(crate) use options::HtDecodeOptions;

#[cfg(feature = "bench")]
pub use errors::HtDecodeError;
#[cfg(feature = "bench")]
pub use frwd::ForwardBitReader;
#[cfg(feature = "bench")]
pub use mel::MelReader;
#[cfg(feature = "bench")]
pub use rev::{ReverseBitReader, ReverseFillMode};
#[cfg(feature = "bench")]
pub use state::{HtBlockBuffers, HtBlockDecoder, HtScratchViews};
#[cfg(feature = "bench")]
pub use uvlc::{decode_init_uvlc_pair, UvlcPair};
