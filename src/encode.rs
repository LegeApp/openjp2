use crate::openjpeg::opj_set_default_encoder_parameters;
use crate::{opj_cparameters_t, opj_image, opj_image_comptparm, Codec, Stream, CODEC_FORMAT, OPJ_CLRSPC_SRGB};

#[cfg(feature = "file-io")]
use std::path::PathBuf;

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

#[cfg(feature = "file-io")]
fn unique_temp_path(suffix: &str) -> PathBuf {
  use std::sync::atomic::{AtomicU64, Ordering};
  static CTR: AtomicU64 = AtomicU64::new(0);
  let n = CTR.fetch_add(1, Ordering::Relaxed);
  let pid = std::process::id();
  let mut p = std::env::temp_dir();
  p.push(format!("openjp2_encode_{pid}_{n}{suffix}"));
  p
}

/// Encode an RGB8 raster to a JP2 container and return the bytes.
///
/// This is a **tempfile-backed** implementation (encode-to-file then read bytes) to
/// keep behavior aligned with the known-good file stream path while the in-memory
/// stream path is hardened separately.
#[cfg(feature = "file-io")]
pub fn encode_rgb8_to_jp2_vec(
  width: u32,
  height: u32,
  rgb_pixels: &[u8],
  options: EncodeRgb8Options,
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

  let out_path = unique_temp_path(".jp2");
  let res = (|| {
    let mut stream = Stream::new_file(&out_path, 1 << 20, false).map_err(|e| e.to_string())?;
    let mut codec = Codec::new_encoder(CODEC_FORMAT::OPJ_CODEC_JP2)
      .ok_or_else(|| "failed to create JP2 encoder".to_string())?;

    let mut params = opj_cparameters_t::default();
    unsafe { opj_set_default_encoder_parameters(&mut params) };

    if let Some(nr) = options.num_resolutions {
      params.numresolution = nr;
    }
    if let Some(rate) = options.rate {
      params.tcp_numlayers = 1;
      params.tcp_rates[0] = rate;
      // Mirror the existing tester defaults: cp_disto_alloc=1 for rate-based allocation.
      params.cp_disto_alloc = 1;
    }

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
    Ok::<(), String>(())
  })();

  // Best-effort cleanup no matter what.
  let bytes = if res.is_ok() {
    std::fs::read(&out_path).map_err(|e| e.to_string())?
  } else {
    Vec::new()
  };
  let _ = std::fs::remove_file(&out_path);

  res?;
  Ok(bytes)
}

