#![allow(dead_code)]
// Lightweight feature-gated profiler for hotpath timing.
// Enable with `--features profiler`.
// Usage: let _span = prof_span!(Section::DecodeTotal); timings accumulated globally.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
pub enum Section {
    DecodeTotal = 0,
    TileLoop = 1,
    Tier1All = 2,
    Tier1Block = 3,
    Dwt = 4,
    Mct = 5,
    PostAssemble = 6,
    J2kDecode = 7,
    T2Decode = 8,
    TcdDecode = 9,
}

const SLOTS: usize = 10; // a little padding
static TIMINGS_NS: [AtomicU64; SLOTS] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];
static COUNTS: [AtomicU64; SLOTS] = [
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
    AtomicU64::new(0),
];

#[inline]
fn idx(s: Section) -> usize {
    s as usize
}

pub struct Span {
    section: Section,
    start: Instant,
}
impl Span {
    pub fn new(section: Section) -> Self {
        Self {
            section,
            start: Instant::now(),
        }
    }
}
impl Drop for Span {
    fn drop(&mut self) {
        let dt = self.start.elapsed().as_nanos() as u64;
        let i = idx(self.section);
        TIMINGS_NS[i].fetch_add(dt, Ordering::Relaxed);
        COUNTS[i].fetch_add(1, Ordering::Relaxed);
    }
}

pub fn take_snapshot() -> Vec<(Section, u64, u64)> {
    let mut out = Vec::new();
    for s in [
        Section::DecodeTotal,
        Section::TileLoop,
        Section::Tier1All,
        Section::Tier1Block,
        Section::Dwt,
        Section::Mct,
        Section::PostAssemble,
        Section::J2kDecode,
        Section::T2Decode,
        Section::TcdDecode,
    ] {
        let i = idx(s);
        out.push((
            s,
            TIMINGS_NS[i].load(Ordering::Relaxed),
            COUNTS[i].load(Ordering::Relaxed),
        ));
    }
    out
}

pub fn print_report() {
    eprintln!("-- openjp2 profiler report (ns / count / avg us) --");
    for (s, total, count) in take_snapshot() {
        if count > 0 {
            let avg = (total as f64) / (count as f64) / 1000.0;
            eprintln!(
                "{:?}: {:>12} ns  {:>8}  avg {:>8.2} us",
                s, total, count, avg
            );
        }
    }
}

#[macro_export]
macro_rules! prof_span {
    ($sec:expr) => {
        #[cfg(feature = "profiler")]
        let _prof_span = $crate::profiler::Span::new($sec);
        #[cfg(not(feature = "profiler"))]
        let _prof_span = ();
        _prof_span
    };
}
