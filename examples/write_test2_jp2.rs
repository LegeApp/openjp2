//! One-shot: writes `tests/test2.jp2` (256×256 RGB) for CI until you replace it with a larger fixture.
//! Run from crate root: `cargo run --example write_test2_jp2`

fn main() {
    let w = 256u32;
    let h = 256u32;
    let mut rgb = vec![0u8; (w * h * 3) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 3) as usize;
            rgb[i] = (x & 0xff) as u8;
            rgb[i + 1] = (y & 0xff) as u8;
            rgb[i + 2] = ((x ^ y) & 0xff) as u8;
        }
    }
    let bytes = openjp2::encode_rgb8_to_jp2_vec(w, h, &rgb, openjp2::EncodeRgb8Options::default())
        .expect("encode_rgb8_to_jp2_vec");
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/test2.jp2");
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    std::fs::write(&path, &bytes).expect("write tests/test2.jp2");
    eprintln!(
        "Wrote {} ({} bytes). Replace with your large Arcadian/test corpus file if desired.",
        path.display(),
        bytes.len()
    );
}
