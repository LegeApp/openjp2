use openjp2::openjpeg::{
    opj_create_compress, opj_destroy_codec, opj_encode, opj_end_compress, opj_image_create,
    opj_image_destroy, opj_set_default_decoder_parameters, opj_set_default_encoder_parameters,
    opj_setup_encoder, opj_start_compress, opj_stream_create_default_file_stream,
    opj_stream_destroy,
};
use openjp2::*;
use std::env;
use std::ffi::CString;
use std::mem::MaybeUninit;
use std::path::PathBuf;
use tempfile::NamedTempFile;

fn iters() -> usize {
    env::var("OPENJP2_STRESS_ITERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(200)
}

fn decode_iters() -> usize {
    env::var("OPENJP2_DECODE_STRESS_ITERS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(30)
}

fn test_fixture_path() -> PathBuf {
    let cwd = std::env::current_dir().expect("cwd");
    let candidate = cwd.join("tests/test2.jp2");
    if candidate.exists() {
        return candidate;
    }
    PathBuf::from("tests/test2.jp2")
}

fn make_rgb_image(width: u32, height: u32) -> (Vec<u8>, Box<opj_image>) {
    let mut pixels = Vec::with_capacity((width * height * 3) as usize);
    for y in 0..height {
        for x in 0..width {
            pixels.push(((x * 3) & 0xff) as u8);
            pixels.push(((y * 5) & 0xff) as u8);
            pixels.push((((x ^ y) * 7) & 0xff) as u8);
        }
    }

    let mut cmpts = Vec::with_capacity(3);
    for _ in 0..3 {
        cmpts.push(opj_image_comptparm {
            dx: 1,
            dy: 1,
            w: width,
            h: height,
            x0: 0,
            y0: 0,
            prec: 8,
            bpp: 8,
            sgnd: 0,
        });
    }

    let mut image = opj_image::create(&cmpts, OPJ_CLRSPC_SRGB);
    image.x0 = 0;
    image.y0 = 0;
    image.x1 = width;
    image.y1 = height;

    if let Some(comps) = image.comps_data_mut_iter() {
        for (c, buf) in comps.enumerate() {
            for (i, pix) in buf.iter_mut().enumerate() {
                *pix = pixels[3 * i + c] as i32;
            }
        }
    } else {
        panic!("failed to access components");
    }

    (pixels, image)
}

fn encode_once_safe_api(out_path: &std::path::Path, width: u32, height: u32) {
    let (_pixels, mut image) = make_rgb_image(width, height);

    let mut enc_stream = Stream::new_file(out_path, 1 << 20, false).unwrap();
    let mut codec = Codec::new_encoder(CODEC_FORMAT::OPJ_CODEC_JP2).unwrap();

    let mut enc_params = opj_cparameters_t::default();
    unsafe { openjp2::openjpeg::opj_set_default_encoder_parameters(&mut enc_params) };
    enc_params.numresolution = 3;
    enc_params.tcp_numlayers = 1;
    enc_params.tcp_rates[0] = 0.0;
    enc_params.cp_disto_alloc = 1;

    assert_ne!(codec.setup_encoder(&mut enc_params, &mut image), 0);
    assert_ne!(codec.start_compress(&mut image, &mut enc_stream), 0);
    assert_ne!(codec.encode(&mut enc_stream), 0);
    assert_ne!(codec.end_compress(&mut enc_stream), 0);
    enc_stream.flush().unwrap();
}

fn encode_once_safe_api_and_control_drops(
    out_path: &std::path::Path,
    width: u32,
    height: u32,
    forget_codec: bool,
    forget_stream: bool,
    forget_image: bool,
) {
    let (_pixels, mut image) = make_rgb_image(width, height);
    let mut enc_stream = Stream::new_file(out_path, 1 << 20, false).unwrap();
    let mut codec = Codec::new_encoder(CODEC_FORMAT::OPJ_CODEC_JP2).unwrap();

    let mut enc_params = opj_cparameters_t::default();
    unsafe { openjp2::openjpeg::opj_set_default_encoder_parameters(&mut enc_params) };
    enc_params.numresolution = 3;
    enc_params.tcp_numlayers = 1;
    enc_params.tcp_rates[0] = 0.0;
    enc_params.cp_disto_alloc = 1;

    assert_ne!(codec.setup_encoder(&mut enc_params, &mut image), 0);
    assert_ne!(codec.start_compress(&mut image, &mut enc_stream), 0);
    assert_ne!(codec.encode(&mut enc_stream), 0);
    assert_ne!(codec.end_compress(&mut enc_stream), 0);
    enc_stream.flush().unwrap();

    // These are intentionally surgical to pinpoint which destructor triggers corruption.
    if forget_codec {
        std::mem::forget(codec);
    }
    if forget_stream {
        std::mem::forget(enc_stream);
    }
    if forget_image {
        std::mem::forget(image);
    }
}

unsafe fn encode_once_c_api(out_path: &std::path::Path, width: u32, height: u32) {
    // Minimal RGB image through the C-API to exercise opj_* lifecycle directly.
    let mut cmpts: [openjp2::image::opj_image_cmptparm_t; 3] = [
        MaybeUninit::zeroed().assume_init(),
        MaybeUninit::zeroed().assume_init(),
        MaybeUninit::zeroed().assume_init(),
    ];
    for c in &mut cmpts {
        c.dx = 1;
        c.dy = 1;
        c.w = width;
        c.h = height;
        c.prec = 8;
        c.bpp = 8;
        c.sgnd = 0;
        c.x0 = 0;
        c.y0 = 0;
    }
    let img = opj_image_create(
        3,
        cmpts.as_mut_ptr(),
        openjp2::c_api_types::OPJ_COLOR_SPACE::OPJ_CLRSPC_SRGB,
    );
    assert!(!img.is_null(), "opj_image_create returned null");
    (*img).x0 = 0;
    (*img).y0 = 0;
    (*img).x1 = width;
    (*img).y1 = height;

    // Fill components with a simple pattern.
    let n = (width * height) as usize;
    for i in 0..n {
        *(*(*img).comps.add(0)).data.add(i) = ((i * 3) & 0xff) as i32;
        *(*(*img).comps.add(1)).data.add(i) = ((i * 5) & 0xff) as i32;
        *(*(*img).comps.add(2)).data.add(i) = ((i * 7) & 0xff) as i32;
    }

    let mut enc_params: openjp2::opj_cparameters_t = MaybeUninit::zeroed().assume_init();
    opj_set_default_encoder_parameters(&mut enc_params);
    enc_params.numresolution = 3;
    enc_params.tcp_numlayers = 1;
    enc_params.tcp_rates[0] = 0.0;
    enc_params.cp_disto_alloc = 1;

    let codec = opj_create_compress(OPJ_CODEC_FORMAT::OPJ_CODEC_JP2);
    assert!(!codec.is_null(), "opj_create_compress returned null");
    assert_ne!(opj_setup_encoder(codec, &mut enc_params, img), 0);

    let cpath = CString::new(out_path.to_string_lossy().as_bytes()).unwrap();
    let stream = opj_stream_create_default_file_stream(cpath.as_ptr(), 0);
    assert!(
        !stream.is_null(),
        "opj_stream_create_default_file_stream returned null"
    );

    assert_ne!(opj_start_compress(codec, img, stream), 0);
    assert_ne!(opj_encode(codec, stream), 0);
    assert_ne!(opj_end_compress(codec, stream), 0);

    // Destroy in the canonical order (stream, codec, image) for this baseline helper.
    opj_stream_destroy(stream);
    opj_destroy_codec(codec);
    opj_image_destroy(img);
}

#[test]
fn repeat_encode_safe_api_64x64() {
    let n = iters();
    for _ in 0..n {
        let outfile = NamedTempFile::new().unwrap();
        encode_once_safe_api(outfile.path(), 64, 64);
    }
}

#[test]
fn repeat_encode_safe_api_drop_order_variants() {
    let n = iters();
    for _ in 0..n {
        let outfile = NamedTempFile::new().unwrap();
        let (_pixels, mut image) = make_rgb_image(128, 96);
        let mut enc_stream = Stream::new_file(outfile.path(), 1 << 20, false).unwrap();
        let mut codec = Codec::new_encoder(CODEC_FORMAT::OPJ_CODEC_JP2).unwrap();
        let mut enc_params = opj_cparameters_t::default();
        unsafe { openjp2::openjpeg::opj_set_default_encoder_parameters(&mut enc_params) };
        enc_params.numresolution = 3;
        enc_params.tcp_numlayers = 1;
        enc_params.tcp_rates[0] = 0.0;
        enc_params.cp_disto_alloc = 1;

        assert_ne!(codec.setup_encoder(&mut enc_params, &mut image), 0);
        assert_ne!(codec.start_compress(&mut image, &mut enc_stream), 0);
        assert_ne!(codec.encode(&mut enc_stream), 0);
        assert_ne!(codec.end_compress(&mut enc_stream), 0);
        enc_stream.flush().unwrap();

        // Variant A: drop codec first.
        drop(codec);
        drop(enc_stream);
        drop(image);

        // Variant B: do another encode and drop stream first.
        let (_pixels, mut image2) = make_rgb_image(128, 96);
        let mut enc_stream2 = Stream::new_file(outfile.path(), 1 << 20, false).unwrap();
        let mut codec2 = Codec::new_encoder(CODEC_FORMAT::OPJ_CODEC_JP2).unwrap();
        assert_ne!(codec2.setup_encoder(&mut enc_params, &mut image2), 0);
        assert_ne!(codec2.start_compress(&mut image2, &mut enc_stream2), 0);
        assert_ne!(codec2.encode(&mut enc_stream2), 0);
        assert_ne!(codec2.end_compress(&mut enc_stream2), 0);
        enc_stream2.flush().unwrap();

        drop(enc_stream2);
        drop(codec2);
        drop(image2);
    }
}

#[test]
fn repeat_encode_c_api_64x64() {
    let n = iters();
    for _ in 0..n {
        let outfile = NamedTempFile::new().unwrap();
        unsafe { encode_once_c_api(outfile.path(), 64, 64) };
    }
}

#[test]
fn smoke_teardown_which_drop_crashes_safe_api() {
    // Single-iteration probe to narrow down the crashing Drop impl.
    //
    // Select a variant with `OPENJP2_DROP_PROBE`:
    // - "baseline"      => drop everything normally
    // - "forget_codec"  => leak codec, drop stream+image
    // - "forget_stream" => leak stream, drop codec+image
    // - "forget_image"  => leak image, drop codec+stream
    let variant = env::var("OPENJP2_DROP_PROBE").unwrap_or_else(|_| "baseline".to_string());
    let outfile = NamedTempFile::new().unwrap();

    match variant.as_str() {
        "baseline" => encode_once_safe_api(outfile.path(), 64, 64),
        "forget_codec" => {
            encode_once_safe_api_and_control_drops(outfile.path(), 64, 64, true, false, false)
        }
        "forget_stream" => {
            encode_once_safe_api_and_control_drops(outfile.path(), 64, 64, false, true, false)
        }
        "forget_image" => {
            encode_once_safe_api_and_control_drops(outfile.path(), 64, 64, false, false, true)
        }
        other => panic!("Unknown OPENJP2_DROP_PROBE variant: {other}"),
    }
}

#[test]
fn repeat_decode_safe_api_test2_fixture() {
    let fixture = test_fixture_path();
    let n = decode_iters();
    for _ in 0..n {
        let mut stream = Stream::new_file(&fixture, 1 << 20, true).expect("open stream");
        let mut dec_codec = Codec::new_decoder(CODEC_FORMAT::OPJ_CODEC_JP2).unwrap();
        let mut dec_params = opj_dparameters_t::default();
        unsafe { opj_set_default_decoder_parameters(&mut dec_params) };
        assert_ne!(dec_codec.setup_decoder(&mut dec_params), 0);
        let mut image = dec_codec.read_header(&mut stream).expect("read_header");
        assert_ne!(
            dec_codec.decode(&mut stream, &mut image),
            0,
            "decode failed"
        );
        assert_ne!(dec_codec.end_decompress(&mut stream), 0);
    }
}
