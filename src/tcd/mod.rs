//! Tile coder/decoder (TCD): per-tile workspace, geometry init, and encode/decode orchestration.

use crate::openjpeg::*;

/// Matches legacy `opj_calloc(100, sizeof(...))` for encoder code-block side tables.
pub(crate) const TCD_ENC_CBLK_LAYERS_CAP: usize = 100;
pub(crate) const TCD_ENC_CBLK_PASSES_CAP: usize = 100;

mod cblk;
mod free_tile;
mod marker_info;
mod query;
mod rate_alloc;
mod tcd_decode;
mod tcd_encode;
mod tile_init;

pub(crate) use cblk::{opj_tcd_get_decoded_tile_size, opj_tcd_reinit_segment};
pub(crate) use marker_info::{opj_tcd_marker_info_create, opj_tcd_marker_info_destroy};
pub(crate) use query::{opj_tcd_is_band_empty, opj_tcd_is_subband_area_of_interest};
pub(crate) use tcd_decode::{opj_tcd_decode_tile, opj_tcd_update_tile_data};
pub(crate) use tcd_encode::{
    opj_tcd_copy_tile_data, opj_tcd_encode_tile, opj_tcd_get_encoder_input_buffer_size,
};
pub(crate) use tile_init::{
    opj_alloc_tile_component_data, opj_tcd_init, opj_tcd_init_decode_tile, opj_tcd_init_encode_tile,
};

/* ----------------------------------------------------------------------- */
impl opj_tcd {
    pub fn new(m_is_decoder: bool) -> Self {
        let mut s = Self::default();
        s.m_is_decoder = m_is_decoder;
        s
    }
}

impl Drop for opj_tcd {
    fn drop(&mut self) {
        free_tile::opj_tcd_free_tile(self);
        self.used_component_owned = None;
        self.used_component = std::ptr::null_mut();
    }
}
