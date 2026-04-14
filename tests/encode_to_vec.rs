use openjp2::{detect_format, encode_rgb8_to_jp2_vec, EncodeRgb8Options, J2KFormat};

#[test]
fn encode_rgb8_to_vec_produces_jp2_magic() {
    let width = 64u32;
    let height = 64u32;
    let mut rgb = vec![0u8; (width * height * 3) as usize];
    for y in 0..height {
        for x in 0..width {
            let i = ((y * width + x) * 3) as usize;
            rgb[i] = (x as u8).wrapping_mul(3);
            rgb[i + 1] = (y as u8).wrapping_mul(5);
            rgb[i + 2] = (x as u8) ^ (y as u8);
        }
    }

    let bytes = encode_rgb8_to_jp2_vec(width, height, &rgb, EncodeRgb8Options::default())
        .expect("encode_rgb8_to_jp2_vec");

    assert!(bytes.len() > 16, "jp2 output too small");
    assert_eq!(detect_format(&bytes).unwrap(), J2KFormat::JP2);
}

#[test]
fn encode_rgb8_to_vec_repeated_calls() {
    let width = 64u32;
    let height = 64u32;
    let rgb = vec![128u8; (width * height * 3) as usize];
    for _ in 0..20 {
        let bytes = encode_rgb8_to_jp2_vec(width, height, &rgb, EncodeRgb8Options::default())
            .expect("encode_rgb8_to_jp2_vec");
        assert_eq!(detect_format(&bytes).unwrap(), J2KFormat::JP2);
    }
}
