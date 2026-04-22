//! Idiomatic packet iterator: [`PacketIterator`], [`IncludeMap`], [`PacketProgressionOrder`].
//!
//! Submodule `spatial` implements RPCL / PCRL / CPRL. The OpenJPEG-compatible iterator is the
//! `opj_pi` sibling module (re-exported from `crate::pi`).

mod spatial;

use alloc::vec::Vec;
use core::fmt;

use crate::c_api_types::opj_poc_t;
use crate::foundation::math::opj_uint_min;

// ---------------------------------------------------------------------------
// Progression & packet coordinates (guidance § end-state)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketProgressionOrder {
    LRCP,
    RLCP,
    RPCL,
    PCRL,
    CPRL,
}

impl PacketProgressionOrder {
    /// Matches `opj_pi_next` / `(*pi).poc.prg as i32`.
    #[inline]
    pub fn from_pi_prg(prg: i32) -> Option<Self> {
        match prg {
            0 => Some(Self::LRCP),
            1 => Some(Self::RLCP),
            2 => Some(Self::RPCL),
            3 => Some(Self::PCRL),
            4 => Some(Self::CPRL),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PacketCoord {
    pub layno: u32,
    pub resno: u32,
    pub compno: u32,
    pub precno: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packet {
    pub layno: u32,
    pub resno: u32,
    pub compno: u32,
    pub precno: u32,
}

impl From<PacketCoord> for Packet {
    fn from(c: PacketCoord) -> Self {
        Self {
            layno: c.layno,
            resno: c.resno,
            compno: c.compno,
            precno: c.precno,
        }
    }
}

// ---------------------------------------------------------------------------
// Tile / component metadata
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PiResolution {
    pub pdx: u32,
    pub pdy: u32,
    pub pw: u32,
    pub ph: u32,
}

#[derive(Debug, Clone)]
pub struct PiComponent {
    pub dx: u32,
    pub dy: u32,
    pub resolutions: Vec<PiResolution>,
}

#[derive(Debug, Clone, Copy)]
pub struct TileWindow {
    pub tx0: u32,
    pub ty0: u32,
    pub tx1: u32,
    pub ty1: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct PocWindow {
    pub layno0: u32,
    pub layno1: u32,
    pub resno0: u32,
    pub resno1: u32,
    pub compno0: u32,
    pub compno1: u32,
    pub precno0: u32,
    pub precno1: u32,
    pub tx0: u32,
    pub ty0: u32,
    pub tx1: u32,
    pub ty1: u32,
}

impl PocWindow {
    pub fn from_opj_poc(poc: &opj_poc_t) -> Self {
        Self {
            layno0: poc.layno0,
            layno1: poc.layno1,
            resno0: poc.resno0,
            resno1: poc.resno1,
            compno0: poc.compno0,
            compno1: poc.compno1,
            precno0: poc.precno0,
            precno1: poc.precno1,
            tx0: poc.tx0,
            ty0: poc.ty0,
            tx1: poc.tx1,
            ty1: poc.ty1,
        }
    }
}

// ---------------------------------------------------------------------------
// Errors (guidance § step 4) — no `event_msg!` inside PI once ported
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PiError {
    InvalidPocComponentRange,
    InvalidPocResolutionRange,
    InvalidPocLayerRange,
    InvalidPocPrecinctRange,
    IncludeIndexOutOfBounds,
    InvalidGeometry(&'static str),
    Overflow(&'static str),
    UnsupportedProgression,
}

impl fmt::Display for PiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PiError::InvalidPocComponentRange => write!(f, "invalid POC component range"),
            PiError::InvalidPocResolutionRange => write!(f, "invalid POC resolution range"),
            PiError::InvalidPocLayerRange => write!(f, "invalid POC layer range"),
            PiError::InvalidPocPrecinctRange => write!(f, "invalid POC precinct range"),
            PiError::IncludeIndexOutOfBounds => write!(f, "include map index out of bounds"),
            PiError::InvalidGeometry(m) => write!(f, "invalid geometry: {}", m),
            PiError::Overflow(m) => write!(f, "overflow: {}", m),
            PiError::UnsupportedProgression => write!(f, "unsupported progression order"),
        }
    }
}

// ---------------------------------------------------------------------------
// Include map (guidance § step 3) — same indexing as `opj_pi` (`opj_pi_*`)
// index = lay * step_l + res * step_r + comp * step_c + prec * step_p
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct IncludeMap {
    entries: Vec<bool>,
    pub step_l: usize,
    pub step_r: usize,
    pub step_c: usize,
    pub step_p: usize,
}

impl IncludeMap {
    /// Raw constructor when strides are already known (OpenJPEG-compatible).
    pub fn new_zeroed(
        num_entries: usize,
        step_l: usize,
        step_r: usize,
        step_c: usize,
        step_p: usize,
    ) -> Result<Self, PiError> {
        if num_entries == 0 {
            return Err(PiError::InvalidGeometry("include map length zero"));
        }
        Ok(Self {
            entries: vec![false; num_entries],
            step_l,
            step_r,
            step_c,
            step_p,
        })
    }

    /// Decode path: `include_size = (numlayers + 1) * step_l` with
    /// `step_p=1`, `step_c=max_prec`, `step_r=numcomps*step_c`, `step_l=max_res*step_r`.
    pub fn from_decode_steps(
        num_layers_plus1: u32,
        max_res: u32,
        numcomps: u32,
        max_prec: u32,
    ) -> Result<Self, PiError> {
        let step_p = 1usize;
        let step_c = max_prec as usize * step_p;
        let step_r = numcomps as usize * step_c;
        let step_l = max_res as usize * step_r;
        let n = (num_layers_plus1 as usize)
            .checked_mul(step_l)
            .ok_or(PiError::Overflow("include map length"))?;
        Self::new_zeroed(n, step_l, step_r, step_c, step_p)
    }

    /// Encode path: `include_size = numlayers * step_l` (see `opj_pi_initialise_encode`).
    pub fn from_encode_steps(
        num_layers: u32,
        max_res: u32,
        numcomps: u32,
        max_prec: u32,
    ) -> Result<Self, PiError> {
        let step_p = 1usize;
        let step_c = max_prec as usize * step_p;
        let step_r = numcomps as usize * step_c;
        let step_l = max_res as usize * step_r;
        let n = (num_layers as usize)
            .checked_mul(step_l)
            .ok_or(PiError::Overflow("include map length"))?;
        Self::new_zeroed(n, step_l, step_r, step_c, step_p)
    }

    #[inline]
    fn index_of(&self, coord: PacketCoord) -> Result<usize, PiError> {
        let i = (coord.layno as usize)
            .checked_mul(self.step_l)
            .and_then(|x| x.checked_add(coord.resno as usize * self.step_r))
            .and_then(|x| x.checked_add(coord.compno as usize * self.step_c))
            .and_then(|x| x.checked_add(coord.precno as usize * self.step_p))
            .ok_or(PiError::Overflow("include index"))?;
        if i >= self.entries.len() {
            return Err(PiError::IncludeIndexOutOfBounds);
        }
        Ok(i)
    }

    /// `Ok(true)` if newly marked; `Ok(false)` if already visited (skip packet).
    pub fn try_mark(&mut self, coord: PacketCoord) -> Result<bool, PiError> {
        let i = self.index_of(coord)?;
        let slot = &mut self.entries[i];
        if *slot {
            Ok(false)
        } else {
            *slot = true;
            Ok(true)
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

// ---------------------------------------------------------------------------
// Config + cursor (guidance § step 5)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct PacketIterConfig {
    pub progression: PacketProgressionOrder,
    pub poc: PocWindow,
    pub tile: TileWindow,
    pub tp_on: bool,
    pub components: Vec<PiComponent>,
}

impl PacketIterConfig {
    #[inline]
    pub fn component(&self, compno: u32) -> Option<&PiComponent> {
        self.components.get(compno as usize)
    }

    #[inline]
    pub fn resolution(&self, compno: u32, resno: u32) -> Option<&PiResolution> {
        self.component(compno)?.resolutions.get(resno as usize)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PacketIterState {
    pub first: bool,
    pub layno: u32,
    pub resno: u32,
    pub compno: u32,
    pub precno: u32,
    pub x: u32,
    pub y: u32,
    pub dx: u32,
    pub dy: u32,
}

#[derive(Debug)]
pub struct PacketIterator {
    pub cfg: PacketIterConfig,
    pub include: IncludeMap,
    pub state: PacketIterState,
}

impl PacketIterator {
    pub fn new(cfg: PacketIterConfig, include: IncludeMap) -> Result<Self, PiError> {
        validate_poc(&cfg)?;
        Ok(Self {
            cfg,
            include,
            state: PacketIterState {
                first: true,
                ..Default::default()
            },
        })
    }

    /// Dispatch by progression order (`opj_pi_next` / `poc.prg`).
    pub fn next_packet(&mut self) -> Result<Option<Packet>, PiError> {
        match self.cfg.progression {
            PacketProgressionOrder::LRCP => self.next_lrcp(),
            PacketProgressionOrder::RLCP => self.next_rlcp(),
            PacketProgressionOrder::RPCL => spatial::next_rpcl(self),
            PacketProgressionOrder::PCRL => spatial::next_pcrl(self),
            PacketProgressionOrder::CPRL => spatial::next_cprl(self),
        }
    }

    /// Tile / POC rectangle used for spatial scans (`!tp_on` → tile; else POC tx/ty fields).
    #[inline]
    pub(crate) fn spatial_scan_window(&self) -> TileWindow {
        let poc = self.cfg.poc;
        let t = self.cfg.tile;
        if self.cfg.tp_on {
            TileWindow {
                tx0: poc.tx0,
                ty0: poc.ty0,
                tx1: poc.tx1,
                ty1: poc.ty1,
            }
        } else {
            t
        }
    }

    fn next_lrcp(&mut self) -> Result<Option<Packet>, PiError> {
        let poc = self.cfg.poc;
        let tp_on = self.cfg.tp_on;
        if self.state.first {
            self.state.first = false;
            self.state.layno = poc.layno0;
            self.state.resno = poc.resno0;
            self.state.compno = poc.compno0;
            self.state.precno = poc.precno0;
        } else {
            self.state.precno = self.state.precno.wrapping_add(1);
        }
        loop {
            normalize_lrcp_cursor(self, poc, tp_on)?;
            if self.state.layno >= poc.layno1 {
                return Ok(None);
            }
            let comp = self
                .cfg
                .component(self.state.compno)
                .ok_or(PiError::InvalidPocComponentRange)?;
            if self.state.resno >= comp.resolutions.len() as u32 {
                self.state.compno = self.state.compno.wrapping_add(1);
                self.state.precno = poc.precno0;
                continue;
            }
            let res = &comp.resolutions[self.state.resno as usize];
            let precno1 = if tp_on {
                poc.precno1
            } else {
                res.pw.wrapping_mul(res.ph)
            };
            if self.state.precno < precno1 {
                let coord = PacketCoord {
                    layno: self.state.layno,
                    resno: self.state.resno,
                    compno: self.state.compno,
                    precno: self.state.precno,
                };
                if self.include.try_mark(coord)? {
                    return Ok(Some(Packet::from(coord)));
                }
                self.state.precno = self.state.precno.wrapping_add(1);
                continue;
            }
            self.state.compno = self.state.compno.wrapping_add(1);
            self.state.precno = poc.precno0;
        }
    }

    fn next_rlcp(&mut self) -> Result<Option<Packet>, PiError> {
        let poc = self.cfg.poc;
        let tp_on = self.cfg.tp_on;
        if self.state.first {
            self.state.first = false;
            self.state.resno = poc.resno0;
            self.state.layno = poc.layno0;
            self.state.compno = poc.compno0;
            self.state.precno = poc.precno0;
        } else {
            self.state.precno = self.state.precno.wrapping_add(1);
        }
        loop {
            normalize_rlcp_cursor(self, poc, tp_on)?;
            if self.state.resno >= poc.resno1 {
                return Ok(None);
            }
            let comp = self
                .cfg
                .component(self.state.compno)
                .ok_or(PiError::InvalidPocComponentRange)?;
            if self.state.resno >= comp.resolutions.len() as u32 {
                self.state.compno = self.state.compno.wrapping_add(1);
                self.state.precno = poc.precno0;
                continue;
            }
            let res = &comp.resolutions[self.state.resno as usize];
            let precno1 = if tp_on {
                poc.precno1
            } else {
                res.pw.wrapping_mul(res.ph)
            };
            if self.state.precno < precno1 {
                let coord = PacketCoord {
                    layno: self.state.layno,
                    resno: self.state.resno,
                    compno: self.state.compno,
                    precno: self.state.precno,
                };
                if self.include.try_mark(coord)? {
                    return Ok(Some(Packet::from(coord)));
                }
                self.state.precno = self.state.precno.wrapping_add(1);
                continue;
            }
            self.state.compno = self.state.compno.wrapping_add(1);
            self.state.precno = poc.precno0;
        }
    }
}

/// Advance `(layno,resno,compno,precno)` for LRCP until `precno` is in range or tile exhausted.
fn normalize_lrcp_cursor(
    pi: &mut PacketIterator,
    poc: PocWindow,
    tp_on: bool,
) -> Result<(), PiError> {
    let s = &mut pi.state;
    loop {
        if s.layno >= poc.layno1 {
            return Ok(());
        }
        if s.resno >= poc.resno1 {
            s.layno = s.layno.wrapping_add(1);
            s.resno = poc.resno0;
            s.compno = poc.compno0;
            s.precno = poc.precno0;
            continue;
        }
        if s.compno >= poc.compno1 {
            s.resno = s.resno.wrapping_add(1);
            s.compno = poc.compno0;
            s.precno = poc.precno0;
            continue;
        }
        let comp = match pi.cfg.component(s.compno) {
            Some(c) => c,
            None => {
                s.compno = s.compno.wrapping_add(1);
                s.precno = poc.precno0;
                continue;
            }
        };
        if s.resno >= comp.resolutions.len() as u32 {
            s.compno = s.compno.wrapping_add(1);
            s.precno = poc.precno0;
            continue;
        }
        let res = &comp.resolutions[s.resno as usize];
        let precno1 = if tp_on {
            poc.precno1
        } else {
            res.pw.wrapping_mul(res.ph)
        };
        if s.precno >= precno1 {
            s.compno = s.compno.wrapping_add(1);
            s.precno = poc.precno0;
            continue;
        }
        return Ok(());
    }
}

fn normalize_rlcp_cursor(
    pi: &mut PacketIterator,
    poc: PocWindow,
    tp_on: bool,
) -> Result<(), PiError> {
    let s = &mut pi.state;
    loop {
        if s.resno >= poc.resno1 {
            return Ok(());
        }
        if s.layno >= poc.layno1 {
            s.resno = s.resno.wrapping_add(1);
            s.layno = poc.layno0;
            s.compno = poc.compno0;
            s.precno = poc.precno0;
            continue;
        }
        if s.compno >= poc.compno1 {
            s.layno = s.layno.wrapping_add(1);
            s.compno = poc.compno0;
            s.precno = poc.precno0;
            continue;
        }
        let comp = match pi.cfg.component(s.compno) {
            Some(c) => c,
            None => {
                s.compno = s.compno.wrapping_add(1);
                s.precno = poc.precno0;
                continue;
            }
        };
        if s.resno >= comp.resolutions.len() as u32 {
            s.compno = s.compno.wrapping_add(1);
            s.precno = poc.precno0;
            continue;
        }
        let res = &comp.resolutions[s.resno as usize];
        let precno1 = if tp_on {
            poc.precno1
        } else {
            res.pw.wrapping_mul(res.ph)
        };
        if s.precno >= precno1 {
            s.compno = s.compno.wrapping_add(1);
            s.precno = poc.precno0;
            continue;
        }
        return Ok(());
    }
}

/// Global minimum step `(dx,dy)` over all components/resolutions (RPCL/PCRL/CPRL init).
pub(crate) fn accumulate_min_dx_dy(components: &[PiComponent]) -> Result<(u32, u32), PiError> {
    let mut dx_acc: u32 = 0;
    let mut dy_acc: u32 = 0;
    for comp in components {
        let num_res = comp.resolutions.len() as u32;
        for resno in 0..num_res {
            let res = &comp.resolutions[resno as usize];
            let exp_x = res
                .pdx
                .wrapping_add(num_res)
                .wrapping_sub(1)
                .wrapping_sub(resno);
            if exp_x < 32 {
                let denom = (1u32)
                    .checked_shl(exp_x)
                    .ok_or(PiError::Overflow("dx shift"))?;
                if comp.dx <= u32::MAX / denom {
                    let ddx = comp.dx.wrapping_mul(1u32 << exp_x);
                    dx_acc = if dx_acc == 0 {
                        ddx
                    } else {
                        opj_uint_min(dx_acc, ddx)
                    };
                }
            }
            let exp_y = res
                .pdy
                .wrapping_add(num_res)
                .wrapping_sub(1)
                .wrapping_sub(resno);
            if exp_y < 32 {
                let denom = (1u32)
                    .checked_shl(exp_y)
                    .ok_or(PiError::Overflow("dy shift"))?;
                if comp.dy <= u32::MAX / denom {
                    let ddy = comp.dy.wrapping_mul(1u32 << exp_y);
                    dy_acc = if dy_acc == 0 {
                        ddy
                    } else {
                        opj_uint_min(dy_acc, ddy)
                    };
                }
            }
        }
    }
    if dx_acc == 0 || dy_acc == 0 {
        return Err(PiError::InvalidGeometry("dx/dy minimum"));
    }
    Ok((dx_acc, dy_acc))
}

// ---------------------------------------------------------------------------
// POC validation (guidance § step 12; aligned with `opj_pi_next_*` checks)
// ---------------------------------------------------------------------------

pub fn validate_poc(cfg: &PacketIterConfig) -> Result<(), PiError> {
    let n = cfg.components.len() as u32;
    if cfg.poc.compno0 >= n || cfg.poc.compno1 >= n.wrapping_add(1) {
        return Err(PiError::InvalidPocComponentRange);
    }
    if cfg.poc.layno0 >= cfg.poc.layno1 {
        return Err(PiError::InvalidPocLayerRange);
    }
    if cfg.poc.resno0 >= cfg.poc.resno1 {
        return Err(PiError::InvalidPocResolutionRange);
    }
    if cfg.poc.precno0 >= cfg.poc.precno1 {
        return Err(PiError::InvalidPocPrecinctRange);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn include_map_strides_match_pi_decode_formula() {
        let mut m = IncludeMap::from_decode_steps(5, 4, 3, 10).expect("map");
        assert_eq!(m.step_p, 1);
        assert_eq!(m.step_c, 10);
        assert_eq!(m.step_r, 30);
        assert_eq!(m.step_l, 120);
        assert_eq!(m.len(), 5 * 120);
    }

    #[test]
    fn include_map_mark_once() {
        let mut m = IncludeMap::from_decode_steps(2, 1, 1, 2).expect("map");
        let c = PacketCoord {
            layno: 0,
            resno: 0,
            compno: 0,
            precno: 0,
        };
        assert!(m.try_mark(c).expect("mark"));
        assert!(!m.try_mark(c).expect("mark2"));
    }

    fn smoke_one_precinct_config(prg: PacketProgressionOrder) -> PacketIterator {
        let poc = PocWindow {
            layno0: 0,
            layno1: 1,
            resno0: 0,
            resno1: 1,
            compno0: 0,
            compno1: 1,
            precno0: 0,
            precno1: 1,
            tx0: 0,
            ty0: 0,
            tx1: 1,
            ty1: 1,
        };
        let tile = TileWindow {
            tx0: 0,
            ty0: 0,
            tx1: 1,
            ty1: 1,
        };
        let components = vec![PiComponent {
            dx: 1,
            dy: 1,
            resolutions: vec![PiResolution {
                pdx: 0,
                pdy: 0,
                pw: 1,
                ph: 1,
            }],
        }];
        let include = IncludeMap::from_decode_steps(2, 1, 1, 1).expect("include");
        let cfg = PacketIterConfig {
            progression: prg,
            poc,
            tile,
            tp_on: false,
            components,
        };
        PacketIterator::new(cfg, include).expect("iter")
    }

    fn drain_one_layer_packet(it: &mut PacketIterator, label: PacketProgressionOrder) {
        const MAX_STEPS: usize = 10_000;
        let mut n = 0usize;
        let mut finished = false;
        for _ in 0..MAX_STEPS {
            match it.next_packet().expect("step") {
                None => {
                    finished = true;
                    break;
                }
                Some(p) => {
                    n += 1;
                    assert_eq!(p.layno, 0, "{:?}", label);
                    assert_eq!(p.resno, 0, "{:?}", label);
                    assert_eq!(p.compno, 0, "{:?}", label);
                    assert_eq!(p.precno, 0, "{:?}", label);
                    assert!(n <= 1, "{:?}: more than one packet", label);
                }
            }
        }
        assert!(
            finished,
            "{:?}: did not reach end in {} steps",
            label, MAX_STEPS
        );
        assert_eq!(n, 1, "{:?}", label);
    }

    #[test]
    fn packet_iterator_smoke_lrcp_one_precinct() {
        drain_one_layer_packet(
            &mut smoke_one_precinct_config(PacketProgressionOrder::LRCP),
            PacketProgressionOrder::LRCP,
        );
    }

    #[test]
    fn packet_iterator_smoke_rlcp_one_precinct() {
        drain_one_layer_packet(
            &mut smoke_one_precinct_config(PacketProgressionOrder::RLCP),
            PacketProgressionOrder::RLCP,
        );
    }

    #[test]
    fn validate_poc_rejects_bad_comp_range() {
        let cfg = PacketIterConfig {
            progression: PacketProgressionOrder::LRCP,
            poc: PocWindow {
                layno0: 0,
                layno1: 1,
                resno0: 0,
                resno1: 1,
                compno0: 0,
                compno1: 2,
                precno0: 0,
                precno1: 1,
                tx0: 0,
                ty0: 0,
                tx1: 1,
                ty1: 1,
            },
            tile: TileWindow {
                tx0: 0,
                ty0: 0,
                tx1: 1,
                ty1: 1,
            },
            tp_on: false,
            components: vec![PiComponent {
                dx: 1,
                dy: 1,
                resolutions: Vec::new(),
            }],
        };
        assert_eq!(validate_poc(&cfg), Err(PiError::InvalidPocComponentRange));
    }
}
