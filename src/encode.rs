use crate::openjpeg::opj_set_default_encoder_parameters;
use crate::{
    opj_cparameters_t, opj_image, opj_image_comptparm, Codec, Stream, CODEC_FORMAT, OPJ_CLRSPC_SRGB,
};

// ---------------------------------------------------------------------------
// High-level quality & presets (stable facade over `opj_cparameters_t`)
// ---------------------------------------------------------------------------
//
// JPEG 2000 exposes *rates*, *decomposition levels*, and *reversible vs irreversible*
// wavelets—not a single “quality” scalar. The types below are a deliberate, opinionated
// mapping so callers can think in WebP-like terms (0 = smallest files, 100 = lossless)
// while we translate to OpenJPEG fields. The mapping may be refined as the crate evolves;
// semver allows adding fields to `Rgb8EncodeSettings` without breaking callers who use
// struct update syntax or builders.

/// Normalized encoder quality: **0** = smallest output (visible loss), **100** = lossless.
///
/// This is a crate-level convention; internally it maps to OpenJPEG `tcp_rates`,
/// `irreversible`, and related fields (see [`Rgb8EncodeSettings`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EncodeQuality(u8);

impl EncodeQuality {
    pub const MIN: Self = Self(0);
    /// Lossless output (reversible path, `tcp_rates[0] == 0`).
    pub const LOSSLESS: Self = Self(100);

    /// Clamps `level` into `0..=100`.
    #[must_use]
    pub fn new(level: u8) -> Self {
        Self(level.min(100))
    }

    #[must_use]
    pub fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn is_lossless(self) -> bool {
        self.0 >= 100
    }
}

/// Content-oriented defaults (WebP-style **hints**, not magic).
///
/// Presets bias decomposition count, reversible vs irreversible wavelet, and rate skew.
/// They are **non-exhaustive** so new scenarios can be added without a major bump.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EncodePreset {
    /// Balanced default when you have no strong prior.
    #[default]
    General,
    /// Natural images; favors 9/7 wavelet and typical broadcast-style levels.
    Photo,
    /// Screen shots, UI, small type; favors reversible wavelet at high qualities and
    /// slightly lower effective rates (less blurring on edges) for a given slider position.
    Text,
    /// Hero images and mixed content for web; middle ground between Photo and Text.
    Webpage,
    /// Flat color + edges (vector exports, comics); between Photo and Text behavior.
    Illustration,
    /// Large flat areas (slides, sparse scans); allows a stronger rate bias for size.
    BlankPage,
}

/// Settings for RGB8 → JP2 encoding through the safe helper API.
///
/// New optional fields may be added over time; use `..Default::default()` or builder
/// methods when constructing manually so future fields do not break your code.
#[derive(Clone, Debug)]
pub struct Rgb8EncodeSettings {
    pub quality: EncodeQuality,
    pub preset: EncodePreset,
    /// When `Some`, overrides the preset/heuristic choice: `true` = 9/7 (irreversible),
    /// `false` = 5/3 (reversible). Ignored when [`EncodeQuality::LOSSLESS`].
    pub irreversible: Option<bool>,
    /// Decomposition levels (`opj_cparameters_t::numresolution`). Clamped to **1..=7** for JP2.
    pub num_decompositions: Option<u8>,
    /// When `Some`, sets `tcp_rates[0]` directly and **skips** the quality→rate curve
    /// (still applies `tcp_numlayers = 1`, `cp_disto_alloc = 1`).
    ///
    /// OpenJPEG semantics: **smaller** positive rate → **higher** fidelity; **0** = lossless.
    pub raw_tcp_rate_layer0: Option<f32>,
}

impl Default for Rgb8EncodeSettings {
    fn default() -> Self {
        Self {
            quality: EncodeQuality::LOSSLESS,
            preset: EncodePreset::General,
            irreversible: None,
            num_decompositions: None,
            raw_tcp_rate_layer0: None,
        }
    }
}

impl Rgb8EncodeSettings {
    #[must_use]
    pub fn new(quality: EncodeQuality) -> Self {
        Self {
            quality,
            ..Default::default()
        }
    }

    #[must_use]
    pub fn with_preset(mut self, preset: EncodePreset) -> Self {
        self.preset = preset;
        self
    }

    #[must_use]
    pub fn with_irreversible(mut self, irreversible: bool) -> Self {
        self.irreversible = Some(irreversible);
        self
    }

    #[must_use]
    pub fn with_num_decompositions(mut self, levels: u8) -> Self {
        self.num_decompositions = Some(levels);
        self
    }

    /// Expert escape hatch: OpenJPEG `tcp_rates[0]` for layer 0.
    #[must_use]
    pub fn with_raw_tcp_rate_layer0(mut self, rate: f32) -> Self {
        self.raw_tcp_rate_layer0 = Some(rate);
        self
    }

    /// Applies these settings to encoder parameters after
    /// `opj_set_default_encoder_parameters` has been called.
    pub fn apply_to_cparameters(&self, params: &mut opj_cparameters_t) {
        let q = self.quality.get();

        let numres = self
            .num_decompositions
            .map(|n| n.clamp(1, 7) as i32)
            .unwrap_or_else(|| default_numresolution(self.preset, q));
        params.numresolution = numres;

        if q >= 100 {
            params.tcp_numlayers = 1;
            params.tcp_rates[0] = 0.0;
            params.cp_disto_alloc = 1;
            params.irreversible = 0;
            return;
        }

        let ir = self
            .irreversible
            .unwrap_or_else(|| default_irreversible(self.preset, q));
        params.irreversible = if ir { 1 } else { 0 };

        params.tcp_numlayers = 1;
        params.cp_disto_alloc = 1;
        params.tcp_rates[0] = self
            .raw_tcp_rate_layer0
            .unwrap_or_else(|| tcp_rate_from_quality_and_preset(q, self.preset));
    }
}

fn default_irreversible(preset: EncodePreset, quality: u8) -> bool {
    match preset {
        EncodePreset::General => quality < 95,
        EncodePreset::Photo => quality < 98,
        EncodePreset::Text => quality < 88,
        EncodePreset::Webpage => quality < 96,
        EncodePreset::Illustration => quality < 92,
        EncodePreset::BlankPage => true,
    }
}

fn default_numresolution(preset: EncodePreset, quality: u8) -> i32 {
    let base = match preset {
        EncodePreset::General => 6,
        EncodePreset::Photo => 6,
        EncodePreset::Text => {
            if quality >= 90 {
                7
            } else {
                6
            }
        }
        EncodePreset::Webpage => 5,
        EncodePreset::Illustration => 6,
        EncodePreset::BlankPage => {
            if quality >= 90 {
                5
            } else {
                4
            }
        }
    };
    base.clamp(1, 7)
}

/// Bias multiplied onto the interpolated rate (higher → smaller files for the same quality index).
fn preset_rate_multiplier(preset: EncodePreset) -> f32 {
    match preset {
        EncodePreset::General => 1.0,
        EncodePreset::Photo => 1.0,
        EncodePreset::Text => 0.88,
        EncodePreset::Webpage => 0.96,
        EncodePreset::Illustration => 0.93,
        EncodePreset::BlankPage => 1.22,
    }
}

/// Maps `quality` in **0..=99** (lossy branch only; caller handles **100** = lossless) to `tcp_rates[0]`.
/// OpenJPEG: smaller positive values → higher fidelity; this function is monotone decreasing in `quality`.
fn tcp_rate_from_quality_and_preset(quality: u8, preset: EncodePreset) -> f32 {
    let q = quality.min(99) as f32;
    let t = (q + 0.5) / 99.5;
    // Bracket typical useful single-layer rates (tunable).
    const RATE_HIGH_COMPRESSION: f32 = 42.0;
    const RATE_NEAR_LOSSLESS: f32 = 0.35;
    let mut rate = RATE_HIGH_COMPRESSION * (1.0 - t) + RATE_NEAR_LOSSLESS * t;
    rate *= preset_rate_multiplier(preset);
    if !rate.is_finite() || rate < RATE_NEAR_LOSSLESS {
        rate = RATE_NEAR_LOSSLESS;
    }
    rate.min(RATE_HIGH_COMPRESSION * 1.35)
        .max(RATE_NEAR_LOSSLESS)
}

#[derive(Debug, Clone, Copy)]
pub struct EncodeRgb8Options {
    /// If `None`, uses OpenJPEG defaults (lossy/lossless depends on other fields).
    pub num_resolutions: Option<i32>,
    /// If `Some(0.0)`, requests lossless.
    /// If `Some(x>0.0)`, uses OpenJPEG rate semantics (lower == higher quality).
    pub rate: Option<f32>,
}

impl Default for EncodeRgb8Options {
    fn default() -> Self {
        Self {
            num_resolutions: Some(3),
            rate: Some(0.0),
        }
    }
}

/// Encode an RGB8 raster to a JP2 container using [`Rgb8EncodeSettings`]
/// (quality 0–100, optional presets, expert overrides).
///
#[cfg(feature = "file-io")]
pub fn encode_rgb8_to_jp2_with_settings(
    width: u32,
    height: u32,
    rgb_pixels: &[u8],
    settings: &Rgb8EncodeSettings,
) -> Result<Vec<u8>, String> {
    encode_rgb8_to_jp2_inner(width, height, rgb_pixels, |params| {
        settings.apply_to_cparameters(params);
    })
}

/// Encode an RGB8 raster to a JP2 container and return the bytes.
///
/// Prefer [`encode_rgb8_to_jp2_with_settings`] when you want the 0–100 quality scale or presets.
/// This entry point keeps direct control over OpenJPEG `numresolution` / `tcp_rates`.
///
#[cfg(feature = "file-io")]
pub fn encode_rgb8_to_jp2_vec(
    width: u32,
    height: u32,
    rgb_pixels: &[u8],
    options: EncodeRgb8Options,
) -> Result<Vec<u8>, String> {
    encode_rgb8_to_jp2_inner(width, height, rgb_pixels, |params| {
        if let Some(nr) = options.num_resolutions {
            params.numresolution = nr.clamp(1, 7);
        }
        if let Some(rate) = options.rate {
            params.tcp_numlayers = 1;
            params.tcp_rates[0] = rate;
            params.cp_disto_alloc = 1;
        }
    })
}

#[cfg(feature = "file-io")]
fn encode_rgb8_to_jp2_inner(
    width: u32,
    height: u32,
    rgb_pixels: &[u8],
    configure: impl FnOnce(&mut opj_cparameters_t),
) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("width/height must be non-zero".into());
    }
    let expected_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|x| x.checked_mul(3))
        .ok_or_else(|| "image too large".to_string())?;
    if rgb_pixels.len() != expected_len {
        return Err(format!(
            "rgb_pixels length mismatch: got {}, expected {}",
            rgb_pixels.len(),
            expected_len
        ));
    }

    let cmpts = [
        opj_image_comptparm {
            dx: 1,
            dy: 1,
            w: width,
            h: height,
            x0: 0,
            y0: 0,
            prec: 8,
            bpp: 8,
            sgnd: 0,
        },
        opj_image_comptparm {
            dx: 1,
            dy: 1,
            w: width,
            h: height,
            x0: 0,
            y0: 0,
            prec: 8,
            bpp: 8,
            sgnd: 0,
        },
        opj_image_comptparm {
            dx: 1,
            dy: 1,
            w: width,
            h: height,
            x0: 0,
            y0: 0,
            prec: 8,
            bpp: 8,
            sgnd: 0,
        },
    ];

    let mut image = opj_image::create(&cmpts, OPJ_CLRSPC_SRGB);
    image.x0 = 0;
    image.y0 = 0;
    image.x1 = width;
    image.y1 = height;

    let Some(comps) = image.comps_data_mut_iter() else {
        return Err("failed to access image components".into());
    };
    for (c, buf) in comps.enumerate() {
        for (i, pix) in buf.iter_mut().enumerate() {
            *pix = rgb_pixels[3 * i + c] as i32;
        }
    }

    let res = (|| {
        let mut stream = Stream::new_memory_writer(1 << 20);
        let mut codec = Codec::new_encoder(CODEC_FORMAT::OPJ_CODEC_JP2)
            .ok_or_else(|| "failed to create JP2 encoder".to_string())?;

        let mut params = opj_cparameters_t::default();
        unsafe { opj_set_default_encoder_parameters(&mut params) };
        configure(&mut params);

        if codec.setup_encoder(&mut params, &mut image) == 0 {
            return Err("setup_encoder failed".into());
        }
        if codec.start_compress(&mut image, &mut stream) == 0 {
            return Err("start_compress failed".into());
        }
        if codec.encode(&mut stream) == 0 {
            return Err("encode failed".into());
        }
        if codec.end_compress(&mut stream) == 0 {
            return Err("end_compress failed".into());
        }
        stream.flush().map_err(|e| e.to_string())?;
        Ok::<Vec<u8>, String>(stream.into_bytes().map_err(|e| e.to_string())?)
    })();
    res
}

#[cfg(all(test, feature = "file-io"))]
mod quality_tests {
    use super::*;

    #[test]
    fn tcp_rate_decreases_as_quality_increases() {
        let mut prev = f32::INFINITY;
        for q in (0u8..100).step_by(5) {
            let r = tcp_rate_from_quality_and_preset(q, EncodePreset::General);
            assert!(
                r <= prev,
                "quality {q}: rate {r} should not increase vs previous {prev}"
            );
            prev = r;
        }
    }

    #[test]
    fn blank_page_preset_requests_higher_rates_than_general() {
        let r_blank = tcp_rate_from_quality_and_preset(50, EncodePreset::BlankPage);
        let r_gen = tcp_rate_from_quality_and_preset(50, EncodePreset::General);
        assert!(
            r_blank >= r_gen,
            "blank page should skew toward smaller files (higher tcp_rate): {r_blank} vs {r_gen}"
        );
    }
}
