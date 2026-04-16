//! Phase 0 behavior locks: UVLC pure functions and scratch view split.

use super::helpers::{count_leading_zeros, population_count};
use super::mel::MelReader;
use super::rev::ReverseBitReader;
use super::state::HtScratchViews;
use super::uvlc::{decode_init_uvlc_pair, decode_noninit_uvlc_pair};

#[test]
fn uvlc_init_pure_twice_identical() {
    let a = decode_init_uvlc_pair(0x12345678, 3);
    let b = decode_init_uvlc_pair(0x12345678, 3);
    assert_eq!(a, b);
}

#[test]
fn uvlc_noninit_pure_twice_identical() {
    let a = decode_noninit_uvlc_pair(0xABCDEF01, 2);
    let b = decode_noninit_uvlc_pair(0xABCDEF01, 2);
    assert_eq!(a, b);
}

#[test]
fn ht_scratch_views_split_matches_block_layout() {
    let mut words = vec![0u32; 660];
    let v = HtScratchViews::from_flags_words(&mut words).expect("split");
    assert_eq!(v.sigma1.len(), 132);
    assert_eq!(v.sigma2.len(), 132);
    assert_eq!(v.mbr1.len(), 132);
    assert_eq!(v.mbr2.len(), 132);
    assert_eq!(v.line_state.len(), 528);
}

#[test]
fn mel_reader_and_reverse_reader_construct() {
    let _ = core::mem::size_of::<MelReader<'_>>();
    let _ = ReverseBitReader::new_uninit();
}

#[test]
fn helpers_population_count_matches_count_ones() {
    assert_eq!(population_count(0b1011), 3);
    assert_eq!(population_count(0u32), 0);
}

#[test]
fn helpers_count_leading_zeros_matches_builtin() {
    assert_eq!(count_leading_zeros(1u32), 31);
    assert_eq!(count_leading_zeros(0u32), 32);
}
