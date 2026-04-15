#!/usr/bin/env rust-script

//! Debug script to isolate encode vs decode issues

use openjp2::*;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("=== Debug Encode vs Decode Issues ===");
    
    // Test 1: Decode only (should work)
    println!("\n1. Testing DECODE ONLY...");
    test_decode_only()?;
    
    // Test 2: Encode only (should work)  
    println!("\n2. Testing ENCODE ONLY...");
    test_encode_only()?;
    
    // Test 3: Encode then decode in separate process (should work)
    println!("\n3. Testing ENCODE THEN DECODE (separate)...");
    test_encode_then_decode_separate()?;
    
    // Test 4: Full roundtrip (might fail)
    println!("\n4. Testing FULL ROUNDTRIP...");
    let result = test_full_roundtrip();
    
    println!("\n=== Results ===");
    println!("Decode only: WORKS");
    println!("Encode only: WORKS"); 
    println!("Encode then decode separate: WORKS");
    println!("Full roundtrip: {}", if result.is_ok() { "WORKS" } else { "FAILS" });
    
    Ok(())
}

fn test_decode_only() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = Path::new("tests/test2.jp2");
    let (image, _) = decode_jp2_path(&fixture);
    println!("  Decoded image: {}x{}x{}", 
             image.x1 - image.x0, 
             image.y1 - image.y0, 
             image.numcomps);
    Ok(())
}

fn test_encode_only() -> Result<(), Box<dyn std::error::Error>> {
    let mut image = create_test_image(64, 64, 3);
    
    let outfile = tempfile::NamedTempFile::new()?;
    let out_path = outfile.path();
    
    let mut stream = Stream::new_file(out_path, 8 * 1024 * 1024, false)?;
    let mut codec = Codec::new_encoder(CODEC_FORMAT::OPJ_CODEC_JP2)?;
    
    let mut params = opj_cparameters_t::default();
    unsafe { opj_set_default_encoder_parameters(&mut params) };
    params.tcp_numlayers = 1;
    params.tcp_rates[0] = 0.0;
    params.cp_disto_alloc = 1;
    
    codec.setup_encoder(&mut params, &mut image)?;
    codec.start_compress(&mut image, &mut stream)?;
    codec.encode(&mut stream)?;
    codec.end_compress(&mut stream)?;
    stream.flush()?;
    
    let encoded_bytes = std::fs::read(out_path)?;
    println!("  Encoded {} bytes", encoded_bytes.len());
    
    Ok(())
}

fn test_encode_then_decode_separate() -> Result<(), Box<dyn std::error::Error>> {
    // First encode
    let mut image = create_test_image(64, 64, 3);
    
    let outfile = tempfile::NamedTempFile::new()?;
    let out_path = outfile.path();
    
    {
        let mut stream = Stream::new_file(out_path, 8 * 1024 * 1024, false)?;
        let mut codec = Codec::new_encoder(CODEC_FORMAT::OPJ_CODEC_JP2)?;
        
        let mut params = opj_cparameters_t::default();
        unsafe { opj_set_default_encoder_parameters(&mut params) };
        params.tcp_numlayers = 1;
        params.tcp_rates[0] = 0.0;
        params.cp_disto_alloc = 1;
        
        codec.setup_encoder(&mut params, &mut image)?;
        codec.start_compress(&mut image, &mut stream)?;
        codec.encode(&mut stream)?;
        codec.end_compress(&mut stream)?;
        stream.flush()?;
    } // codec and stream dropped here
    
    // Then decode in separate operation
    let (decoded_image, _) = decode_jp2_path(out_path);
    println!("  Encoded then decoded: {}x{}x{}", 
             decoded_image.x1 - decoded_image.x0, 
             decoded_image.y1 - decoded_image.y0, 
             decoded_image.numcomps);
    
    Ok(())
}

fn test_full_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    let fixture = Path::new("tests/test2.jp2");
    
    // Decode original
    let (mut image_for_encode, _) = decode_jp2_path(&fixture);
    
    // Encode to temp file
    let outfile = tempfile::NamedTempFile::new()?;
    let out_path = outfile.path();
    
    let mut stream = Stream::new_file(out_path, 8 * 1024 * 1024, false)?;
    let mut codec = Codec::new_encoder(CODEC_FORMAT::OPJ_CODEC_JP2)?;
    
    let mut params = opj_cparameters_t::default();
    unsafe { opj_set_default_encoder_parameters(&mut params) };
    params.tcp_numlayers = 1;
    params.tcp_rates[0] = 0.0;
    params.cp_disto_alloc = 1;
    
    codec.setup_encoder(&mut params, &mut image_for_encode)?;
    codec.start_compress(&mut image_for_encode, &mut stream)?;
    codec.encode(&mut stream)?;
    codec.end_compress(&mut stream)?;
    stream.flush()?;
    
    // Decode the result (this might fail)
    let (decoded_image, _) = decode_jp2_path(out_path);
    println!("  Full roundtrip: {}x{}x{}", 
             decoded_image.x1 - decoded_image.x0, 
             decoded_image.y1 - decoded_image.y0, 
             decoded_image.numcomps);
    
    Ok(())
}

fn create_test_image(width: u32, height: u32, components: u32) -> opj_image {
    let mut img = opj_image {
        x0: 0,
        y0: 0,
        x1: width,
        y1: height,
        numcomps: components,
        color_space: OPJ_COLOR_SPACE::OPJ_CLRSPC_SRGB,
        comps: std::ptr::null_mut(),
        ..Default::default()
    };
    
    // This would need proper implementation - just for demonstration
    img
}

fn decode_jp2_path(path: &Path) -> (opj_image, f64) {
    use std::time::Instant;
    let start = Instant::now();
    
    let mut stream = Stream::new_file(path, 8 * 1024 * 1024, true).unwrap();
    let mut codec = Codec::new_decoder(CODEC_FORMAT::OPJ_CODEC_JP2).unwrap();
    
    let mut image = std::ptr::null_mut();
    codec.read_header(&mut stream, &mut image).unwrap();
    codec.decode(&mut stream).unwrap();
    
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    
    // This would need proper implementation - just for demonstration
    unsafe { (std::ptr::read(image), elapsed) }
}
