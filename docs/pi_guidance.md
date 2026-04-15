`pi.rs` is actually one of the **best** remaining targets for a full idiomatic-Rust rewrite.

Why? Because unlike `t1`, `tcd`, or `ht_dec`, this is not fundamentally a hot numeric kernel. It is mostly:

* packet-iteration state
* progression-order traversal
* geometry-derived indexing
* POC/window validation
* include-map bookkeeping

That makes it a strong candidate for:

* **100% Rust surface**
* **little or no unsafe**
* **iterator-style APIs**
* **strong enums and structs**
* and maybe **zero unsafe** in the final version

The current file is still very C-shaped:

* `opj_pi_resolution`, `opj_pi_comp`, `opj_pi_iterator`
* raw pointers to `resolutions`, `comps`, `include`
* mutable in-place traversal state
* one function per progression order (`opj_pi_next_lrcp`, `...rlcp`, `...rpcl`, `...pcrl`, `...cprl`)
* out-parameter style encoding-parameter helpers 

So the philosophy here is simpler than the previous files:

## High-level philosophy

**PI should become a pure packet-enumerator subsystem.**

Not a mutable C iterator object with raw pointer internals.
Not a family of “advance state machine in place” functions.
Instead:

* typed packet-iterator config
* typed progression-order enum
* typed component/resolution metadata
* typed packet key
* safe include-map
* ordinary Rust iterator or `next_packet()` method

This is exactly the kind of code Rust is very good at.

---

# The right end-state

I would aim for something like:

```rust id="7jbj1r"
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgressionOrder {
    LRCP,
    RLCP,
    RPCL,
    PCRL,
    CPRL,
}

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PacketCoord {
    pub layno: u32,
    pub resno: u32,
    pub compno: u32,
    pub precno: u32,
}

#[derive(Debug, Clone)]
pub struct PacketIterator {
    progression: ProgressionOrder,
    poc: PocWindow,
    tile_window: TileWindow,
    components: Vec<PiComponent>,
    include: IncludeMap,
    state: PacketIterState,
}
```

That is the destination.

---

# What to tell an agent, step by step

## Step 1: Stop thinking of PI as a pointer-based iterator object

Current:

* `opj_pi_iterator` stores raw pointers to components and include map
* progression functions mutate the same object in place and return `OPJ_BOOL` 

The agent should immediately reframe this as:

* a **configuration**
* a **window**
* a **cursor/state**
* a **result packet coordinate**

So split the current struct conceptually into:

### static metadata

* tile extents
* poc bounds
* components/resolutions
* step sizes / include-map dimensions

### mutable cursor

* current `layno`, `resno`, `compno`, `precno`
* `x`, `y`
* `dx`, `dy`
* first-iteration flag

This is the biggest conceptual cleanup.

---

## Step 2: Replace the raw C structs with Rust-native types

Current structs:

* `opj_pi_resolution`
* `opj_pi_comp`
* `opj_pi_iterator` 

These should become ordinary Rust types.

### Replace with

```rust id="2lqv6d"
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
```

### Agent instruction

* do not keep `*mut opj_pi_resolution_t` or `*mut opj_pi_comp_t`
* use `Vec<PiResolution>` and `Vec<PiComponent>`
* do not embed an event manager in the iterator itself; return errors instead

---

## Step 3: Replace `include` raw pointer bookkeeping with a safe include map

Current code computes:

* `index = lay*step_l + res*step_r + comp*step_c + prec*step_p`
* checks `index >= include_size`
* sets `include[index] = 1` if not visited yet 

That is perfect for a safe helper type.

### Add

```rust id="lw2vx4"
#[derive(Debug, Clone)]
pub struct IncludeMap {
    entries: Vec<bool>,
    step_l: usize,
    step_r: usize,
    step_c: usize,
    step_p: usize,
}

impl IncludeMap {
    pub fn new(
        num_layers: usize,
        max_resolutions: usize,
        num_components: usize,
        max_precincts: usize,
    ) -> Self {
        let step_p = 1;
        let step_c = max_precincts * step_p;
        let step_r = num_components * step_c;
        let step_l = max_resolutions * step_r;
        let len = num_layers * step_l;

        Self {
            entries: vec![false; len],
            step_l,
            step_r,
            step_c,
            step_p,
        }
    }

    pub fn try_mark(&mut self, coord: PacketCoord) -> Result<bool, PiError> {
        let idx = coord.layno as usize * self.step_l
            + coord.resno as usize * self.step_r
            + coord.compno as usize * self.step_c
            + coord.precno as usize * self.step_p;

        let slot = self.entries.get_mut(idx).ok_or(PiError::IncludeIndexOutOfBounds)?;
        if *slot {
            Ok(false)
        } else {
            *slot = true;
            Ok(true)
        }
    }
}
```

### Agent instruction

* delete `include: *mut OPJ_INT16`
* delete `include_size`
* delete manual `step_l/step_r/...` exposure unless needed externally
* centralize all visited-packet marking in `IncludeMap`

This alone removes a lot of unsafe.

---

## Step 4: Introduce a real error type

Current code uses `event_msg!()` and returns `0` when:

* POC component bounds are invalid
* include index is invalid
* some geometry degenerates 

That should become a `Result`.

### Add

```rust id="zfvf1w"
#[derive(Debug)]
pub enum PiError {
    InvalidPocComponentRange,
    InvalidPocResolutionRange,
    InvalidPocLayerRange,
    IncludeIndexOutOfBounds,
    InvalidGeometry(&'static str),
    Overflow(&'static str),
}
```

### Agent instruction

* progression functions should stop logging directly
* validate up front, return typed errors
* let outer codec code decide how to surface errors

---

## Step 5: Split static config from mutable cursor

Do not make one giant iterator struct with everything mutable.

### Add

```rust id="9hjekl"
#[derive(Debug, Clone)]
pub struct PacketIterConfig {
    pub progression: ProgressionOrder,
    pub poc: PocWindow,
    pub tile: TileWindow,
    pub tp_on: bool,
    pub components: Vec<PiComponent>,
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
```

Then:

```rust id="2or3rq"
pub struct PacketIterator {
    cfg: PacketIterConfig,
    include: IncludeMap,
    state: PacketIterState,
}
```

### Agent instruction

* treat config as immutable
* treat traversal state as a small mutable cursor
* progression functions should only mutate `state` and `include`

This is a very Rusty split.

---

## Step 6: Wrap repeated component/resolution access in helpers

The current progression functions repeatedly do:

* `comp = &mut *(*pi).comps.offset(compno as isize)`
* check resolution count
* `res = &mut *(*comp).resolutions.offset(resno as isize)` 

That should become helpers.

### Add

```rust id="gbg4hx"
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
```

### Agent instruction

* no repeated raw offset access
* centralize component/resolution lookup
* let `Option` encode validity

---

## Step 7: Introduce a typed packet result

Current functions return `1` or `0` and mutate the iterator’s fields to indicate current packet. 

That is classic C style and should go away.

### Add

```rust id="etj5zc"
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packet {
    pub layno: u32,
    pub resno: u32,
    pub compno: u32,
    pub precno: u32,
}
```

Then the core API becomes:

```rust id="k1l7wl"
impl PacketIterator {
    pub fn next_packet(&mut self) -> Result<Option<Packet>, PiError> {
        match self.cfg.progression {
            ProgressionOrder::LRCP => self.next_lrcp(),
            ProgressionOrder::RLCP => self.next_rlcp(),
            ProgressionOrder::RPCL => self.next_rpcl(),
            ProgressionOrder::PCRL => self.next_pcrl(),
            ProgressionOrder::CPRL => self.next_cprl(),
        }
    }
}
```

### Agent instruction

* do not expose traversal through mutable public fields
* return `Option<Packet>`
* this is the biggest API improvement

---

## Step 8: Rewrite LRCP and RLCP first

These are the easiest progression orders because they are least geometry-heavy.

Current:

* `opj_pi_next_lrcp`
* `opj_pi_next_rlcp` 

These should be the first two full rewrites because they let the agent establish the new pattern.

### Target style

```rust id="7iy905"
impl PacketIterator {
    fn next_lrcp(&mut self) -> Result<Option<Packet>, PiError> {
        self.validate_comp_bounds()?;

        let s = &mut self.state;
        let poc = self.cfg.poc;

        if s.first {
            s.first = false;
            s.layno = poc.layno0;
        } else {
            s.precno += 1;
        }

        while s.layno < poc.layno1 {
            while s.resno < poc.resno1 {
                while s.compno < poc.compno1 {
                    if let Some(res) = self.cfg.resolution(s.compno, s.resno) {
                        let precno1 = if self.cfg.tp_on {
                            poc.precno1
                        } else {
                            res.pw.saturating_mul(res.ph)
                        };

                        while s.precno < precno1 {
                            let coord = PacketCoord {
                                layno: s.layno,
                                resno: s.resno,
                                compno: s.compno,
                                precno: s.precno,
                            };

                            if self.include.try_mark(coord)? {
                                return Ok(Some(Packet {
                                    layno: s.layno,
                                    resno: s.resno,
                                    compno: s.compno,
                                    precno: s.precno,
                                }));
                            }

                            s.precno += 1;
                        }
                    }

                    s.compno += 1;
                    s.precno = poc.precno0;
                }

                s.compno = poc.compno0;
                s.resno += 1;
            }

            s.resno = poc.resno0;
            s.layno += 1;
        }

        Ok(None)
    }
}
```

### Agent instruction

* do not preserve the `current_block` spaghetti control flow
* rewrite as plain nested loops
* this is safe and clearer

That same pattern applies to RLCP.

---

## Step 9: Extract shared geometry helpers for RPCL/PCRL/CPRL

The spatial progression orders all repeat tricky geometry:

* deriving `dx`, `dy`
* computing `trx0`, `try0`, `trx1`, `try1`
* deriving `rpx`, `rpy`
* checking alignment conditions
* computing `prci`, `prcj`, `precno` 

Do **not** duplicate that logic in each progression-order rewrite.

### Add helpers like

```rust id="33xewl"
fn min_dx_dy(components: &[PiComponent]) -> Result<(u32, u32), PiError> {
    let mut dx_min = 0;
    let mut dy_min = 0;

    for comp in components {
        for (resno, res) in comp.resolutions.iter().enumerate() {
            let levelno = comp.resolutions.len() - 1 - resno;
            let dx = checked_shift_mul(comp.dx, res.pdx as usize + levelno)?;
            let dy = checked_shift_mul(comp.dy, res.pdy as usize + levelno)?;
            dx_min = if dx_min == 0 { dx } else { dx_min.min(dx) };
            dy_min = if dy_min == 0 { dy } else { dy_min.min(dy) };
        }
    }

    if dx_min == 0 || dy_min == 0 {
        return Err(PiError::InvalidGeometry("dx/dy minimum became zero"));
    }

    Ok((dx_min, dy_min))
}
```

And:

```rust id="g01wes"
fn compute_precinct_index_for_position(
    tile: TileWindow,
    poc: PocWindow,
    comp: &PiComponent,
    resno: u32,
    res: &PiResolution,
    x: u32,
    y: u32,
) -> Result<Option<u32>, PiError> {
    // port exact ISO/OpenJPEG math faithfully
    // return Ok(None) when the position does not hit a valid packet
    todo!()
}
```

### Agent instruction

* factor geometry math once
* RPCL/PCRL/CPRL should call helpers, not each carry their own bitshift jungle
* preserve exact math, but isolate it

This is the single most important cleanliness improvement for the spatial orders.

---

## Step 10: Replace C-style `first` semantics with explicit initialization

Current progression functions have:

* if `first == 0` then continue from current state, else initialize state differently depending on order 

That is workable, but Rust can make it cleaner.

### Use

```rust id="0yrpqb"
impl PacketIterator {
    pub fn new(cfg: PacketIterConfig, include: IncludeMap) -> Result<Self, PiError> {
        validate_poc(&cfg)?;
        let state = initial_state_for(cfg.progression, cfg.poc, &cfg.components)?;
        Ok(Self { cfg, include, state })
    }
}
```

If you still want lazy-first behavior, keep it explicit:

```rust id="e9a7qi"
#[derive(Debug, Clone, Copy)]
pub struct PacketIterState {
    pub initialized: bool,
    // ...
}
```

### Agent instruction

* do not keep “0 means true / first iteration” C-style boolean confusion
* initialization should be explicit and typed

---

## Step 11: Convert parameter-out functions into Rust return structs

The current file has:

* `opj_get_encoding_parameters(...)`
* `opj_get_all_encoding_parameters(...)`
  with many out-pointers. 

These are excellent candidates for immediate full-Rust cleanup.

### Replace with

```rust id="7i8agq"
#[derive(Debug, Clone)]
pub struct EncodingParameters {
    pub tx0: u32,
    pub tx1: u32,
    pub ty0: u32,
    pub ty1: u32,
    pub dx_min: u32,
    pub dy_min: u32,
    pub max_prec: u32,
    pub max_res: u32,
}

#[derive(Debug, Clone)]
pub struct ComponentResolutionInfo {
    pub pdx: u32,
    pub pdy: u32,
    pub dx: u32,
    pub dy: u32,
    pub pw: u32,
    pub ph: u32,
}

#[derive(Debug, Clone)]
pub struct AllEncodingParameters {
    pub tile: EncodingParameters,
    pub per_component: Vec<Vec<ComponentResolutionInfo>>,
}
```

Then:

```rust id="n4v7v5"
pub fn get_encoding_parameters(
    image: &opj_image_t,
    cp: &opj_cp_t,
    tileno: u32,
) -> Result<EncodingParameters, PiError> {
    // port logic, but return a struct
    todo!()
}

pub fn get_all_encoding_parameters(
    image: &opj_image_t,
    cp: &opj_cp_t,
    tileno: u32,
) -> Result<AllEncodingParameters, PiError> {
    todo!()
}
```

### Agent instruction

* this is low-risk and very valuable
* no output pointers
* return owned Rust structs

---

## Step 12: Replace `event_msg!` validation with up-front validators

All progression functions currently re-check some of the same things:

* invalid `compno0/compno1`
* invalid geometry
* invalid include index 

Make validation a separate phase.

### Add

```rust id="3fqcwf"
fn validate_poc(cfg: &PacketIterConfig) -> Result<(), PiError> {
    if cfg.poc.compno0 >= cfg.components.len() as u32
        || cfg.poc.compno1 > cfg.components.len() as u32
        || cfg.poc.compno0 >= cfg.poc.compno1
    {
        return Err(PiError::InvalidPocComponentRange);
    }

    if cfg.poc.layno0 >= cfg.poc.layno1 {
        return Err(PiError::InvalidPocLayerRange);
    }

    if cfg.poc.resno0 >= cfg.poc.resno1 {
        return Err(PiError::InvalidPocResolutionRange);
    }

    Ok(())
}
```

### Agent instruction

* validate once in constructor
* progression functions should assume valid config
* keep runtime checks only for true dynamic bounds, like include-map access if any

---

## Step 13: Make PI implement `Iterator` if it fits cleanly

After the refactor stabilizes, this is a nice final step.

### Example

```rust id="46mb7u"
impl Iterator for PacketIterator {
    type Item = Result<Packet, PiError>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.next_packet() {
            Ok(Some(pkt)) => Some(Ok(pkt)),
            Ok(None) => None,
            Err(err) => Some(Err(err)),
        }
    }
}
```

This is exactly the sort of API Rust users expect.

### Agent instruction

* this is optional until the core logic is correct
* but it is a strong final polish step

---

## Step 14: File/module layout

`pi.rs` is small enough that it may not need many files, but I would still split it a little.

### Recommended layout

* `pi/mod.rs`
* `pi/types.rs`
* `pi/include_map.rs`
* `pi/progression.rs`
* `pi/encoding_params.rs`

### What goes where

#### `types.rs`

* `PiResolution`
* `PiComponent`
* `TileWindow`
* `PocWindow`
* `Packet`
* `PacketIterConfig`
* `PacketIterState`
* `PiError`

#### `include_map.rs`

* `IncludeMap`

#### `progression.rs`

* `PacketIterator`
* `next_lrcp`, `next_rlcp`, `next_rpcl`, `next_pcrl`, `next_cprl`
* shared geometry helpers

#### `encoding_params.rs`

* `get_encoding_parameters`
* `get_all_encoding_parameters`
* returned parameter structs

### Agent instruction

* one file is fine during transition
* but this split mirrors real concepts and keeps it clean

---

## Step 15: What **not** to do

Tell the agent **not** to:

* preserve the `current_block` spaghetti control-flow style
* keep raw-pointer structs around “for convenience”
* expose mutable traversal fields publicly
* log errors directly from PI
* duplicate RPCL/PCRL/CPRL geometry logic three times
* keep out-parameter APIs in the final Rust surface

This file is much more amenable to a clean break than TCD or HT decode.

---

# The concise guide I would hand the agent

1. Replace `opj_pi_resolution`, `opj_pi_comp`, `opj_pi_iterator` with Rust-native structs. 
2. Introduce `ProgressionOrder`, `Packet`, `PacketIterConfig`, `PacketIterState`.
3. Replace raw `include` + `step_*` logic with `IncludeMap`.
4. Introduce `PiError` and validate POC/config up front.
5. Rewrite `opj_pi_next_lrcp` and `opj_pi_next_rlcp` first as clean loop-based methods.
6. Extract shared spatial-geometry helpers for RPCL/PCRL/CPRL.
7. Rewrite spatial progression orders on top of those helpers.
8. Replace `opj_get_encoding_parameters` and `opj_get_all_encoding_parameters` with return-struct APIs.
9. Remove `event_msg!` from PI internals; return errors instead.
10. Optionally make `PacketIterator` implement `Iterator`.

---

# The one-sentence philosophy

**PI should stop being “a mutable C packet walker” and become “a safe Rust packet enumerator over typed tile/component/resolution metadata.”**

That is the right way to get to 100% idiomatic Rust here. 

If you want, I can turn this into the same kind of **agent handoff plan with exact target signatures and rewrite order** for each existing PI function.
