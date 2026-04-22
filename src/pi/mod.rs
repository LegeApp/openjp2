//! Packet iterator (PI). See `pi_guidance.md`.
//!
//! - `packet_iter` — safe iterator API (`PacketIterator`, `IncludeMap`, …).
//! - `opj_pi` — OpenJPEG `opj_pi_*` types and functions (used by `j2k`, `t2`).

mod opj_pi;
pub use opj_pi::*;

mod packet_iter;

// Safe iterator API (`crate::pi::…`); not referenced inside this crate yet besides unit tests.
#[allow(unused_imports)]
pub use packet_iter::{
    validate_poc, IncludeMap, Packet, PacketCoord, PacketIterConfig, PacketIterState,
    PacketIterator, PacketProgressionOrder, PiComponent, PiError, PiResolution, PocWindow,
    TileWindow,
};
