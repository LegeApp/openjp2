//! Spatial progression orders (RPCL, PCRL, CPRL) for [`super::PacketIterator`].
//! Logic matches `opj_pi_next_rpcl` / `opj_pi_next_pcrl` / `opj_pi_next_cprl` in `opj_pi.rs`.

use crate::foundation::math::{opj_uint64_ceildiv_res_uint32, opj_uint_floordivpow2, opj_uint_min};

use super::{accumulate_min_dx_dy, Packet, PacketCoord, PacketIterator, PiError};

pub(crate) fn next_rpcl(pi: &mut PacketIterator) -> Result<Option<Packet>, PiError> {
    let mut levelno: u32 = 0;
    let mut trx0: u32 = 0;
    let mut try0: u32 = 0;
    let mut trx1: u32 = 0;
    let mut try1: u32 = 0;
    let mut rpx: u32 = 0;
    let mut rpy: u32 = 0;
    let mut prci: u32 = 0;
    let mut prcj: u32 = 0;
    let mut current_block: u64;

    let tile = pi.cfg.tile;
    let w = pi.spatial_scan_window();
    let poc = pi.cfg.poc;

    if !pi.state.first {
        current_block = 129780949503461575;
    } else {
        pi.state.first = false;
        let (dx, dy) = accumulate_min_dx_dy(&pi.cfg.components)?;
        pi.state.dx = dx;
        pi.state.dy = dy;
        pi.state.resno = poc.resno0;
        current_block = 11385396242402735691;
    }

    'outer: loop {
        match current_block {
            129780949503461575 => {
                pi.state.layno = pi.state.layno.wrapping_add(1);
                current_block = 2606304779496145856;
            }
            _ => {
                if pi.state.resno >= poc.resno1 {
                    return Ok(None);
                }
                pi.state.y = w.ty0;
                current_block = 6450636197030046351;
            }
        }
        'inner1: loop {
            match current_block {
                6450636197030046351 => {
                    if pi.state.y < w.ty1 {
                        pi.state.x = w.tx0;
                    } else {
                        pi.state.resno = pi.state.resno.wrapping_add(1);
                        current_block = 11385396242402735691;
                        break 'inner1;
                    }
                    current_block = 3123434771885419771;
                }
                _ => {
                    if pi.state.layno < poc.layno1 {
                        let coord = PacketCoord {
                            layno: pi.state.layno,
                            resno: pi.state.resno,
                            compno: pi.state.compno,
                            precno: pi.state.precno,
                        };
                        if pi.include.try_mark(coord)? {
                            return Ok(Some(Packet::from(coord)));
                        }
                        current_block = 129780949503461575;
                        continue 'inner1;
                    } else {
                        current_block = 10891380440665537214;
                    }
                }
            }
            'inner2: loop {
                match current_block {
                    10891380440665537214 => {
                        pi.state.compno = pi.state.compno.wrapping_add(1);
                    }
                    _ => {
                        if pi.state.x < w.tx1 {
                            pi.state.compno = poc.compno0;
                        } else {
                            pi.state.y = pi.state.y.wrapping_add(
                                pi.state
                                    .dy
                                    .wrapping_sub(pi.state.y.wrapping_rem(pi.state.dy)),
                            );
                            current_block = 6450636197030046351;
                            break 'inner2;
                        }
                    }
                }
                if pi.state.compno < poc.compno1 {
                    levelno = 0;
                    trx0 = 0;
                    try0 = 0;
                    trx1 = 0;
                    try1 = 0;
                    rpx = 0;
                    rpy = 0;
                    prci = 0;
                    prcj = 0;
                    let Some(comp) = pi.cfg.component(pi.state.compno) else {
                        current_block = 10891380440665537214;
                        continue;
                    };
                    let numres = comp.resolutions.len() as u32;
                    if pi.state.resno >= numres {
                        current_block = 10891380440665537214;
                        continue;
                    }
                    let res = &comp.resolutions[pi.state.resno as usize];
                    levelno = numres - 1 - pi.state.resno;
                    let dx = comp.dx as u64;
                    let dy = comp.dy as u64;

                    if ((dx << levelno) >> levelno) != dx || ((dy << levelno) >> levelno) != dy {
                        current_block = 10891380440665537214;
                        continue;
                    }

                    trx0 = opj_uint64_ceildiv_res_uint32(tile.tx0 as u64, dx << levelno);
                    try0 = opj_uint64_ceildiv_res_uint32(tile.ty0 as u64, dy << levelno);
                    trx1 = opj_uint64_ceildiv_res_uint32(tile.tx1 as u64, dx << levelno);
                    try1 = opj_uint64_ceildiv_res_uint32(tile.ty1 as u64, dy << levelno);
                    rpx = res.pdx.wrapping_add(levelno);
                    rpy = res.pdy.wrapping_add(levelno);

                    if ((dx << rpx) >> rpx) != dx || ((dy << rpy) >> rpy) != dy {
                        current_block = 10891380440665537214;
                        continue;
                    }

                    if !((pi.state.y as u64 % (dy << rpy)) == 0
                        || (pi.state.y == tile.ty0
                            && (((try0 as u64) << levelno) % (1u64 << rpy)) != 0))
                    {
                        current_block = 10891380440665537214;
                        continue;
                    }
                    if !((pi.state.x as u64 % (dx << rpx)) == 0
                        || (pi.state.x == tile.tx0
                            && (((trx0 as u64) << levelno) % (1u64 << rpx)) != 0))
                    {
                        current_block = 10891380440665537214;
                        continue;
                    }
                    if res.pw == 0 || res.ph == 0 {
                        current_block = 10891380440665537214;
                        continue;
                    }
                    if trx0 == trx1 || try0 == try1 {
                        current_block = 10891380440665537214;
                        continue;
                    }
                    prci = opj_uint_floordivpow2(
                        opj_uint64_ceildiv_res_uint32(pi.state.x as u64, dx << levelno),
                        res.pdx,
                    )
                    .wrapping_sub(opj_uint_floordivpow2(trx0, res.pdx));
                    prcj = opj_uint_floordivpow2(
                        opj_uint64_ceildiv_res_uint32(pi.state.y as u64, dy << levelno),
                        res.pdy,
                    )
                    .wrapping_sub(opj_uint_floordivpow2(try0, res.pdy));
                    pi.state.precno = prci.wrapping_add(prcj.wrapping_mul(res.pw));
                    pi.state.layno = poc.layno0;
                    current_block = 2606304779496145856;
                    continue 'outer;
                } else {
                    pi.state.x = pi.state.x.wrapping_add(
                        pi.state
                            .dx
                            .wrapping_sub(pi.state.x.wrapping_rem(pi.state.dx)),
                    );
                    current_block = 3123434771885419771;
                }
            }
        }
    }
}

pub(crate) fn next_pcrl(pi: &mut PacketIterator) -> Result<Option<Packet>, PiError> {
    let mut levelno: u32 = 0;
    let mut trx0: u32 = 0;
    let mut try0: u32 = 0;
    let mut trx1: u32 = 0;
    let mut try1: u32 = 0;
    let mut rpx: u32 = 0;
    let mut rpy: u32 = 0;
    let mut prci: u32 = 0;
    let mut prcj: u32 = 0;
    let mut current_block: u64;

    let tile = pi.cfg.tile;
    let w = pi.spatial_scan_window();
    let poc = pi.cfg.poc;

    if !pi.state.first {
        current_block = 10853015579903106591;
    } else {
        pi.state.first = false;
        let (dx, dy) = accumulate_min_dx_dy(&pi.cfg.components)?;
        pi.state.dx = dx;
        pi.state.dy = dy;
        pi.state.y = w.ty0;
        current_block = 7245201122033322888;
    }

    'outer: loop {
        match current_block {
            10853015579903106591 => {
                pi.state.layno = pi.state.layno.wrapping_add(1);
                current_block = 6281126495347172768;
            }
            _ => {
                if pi.state.y >= w.ty1 {
                    return Ok(None);
                }
                pi.state.x = w.tx0;
                current_block = 8845338526596852646;
            }
        }
        'inner1: loop {
            match current_block {
                8845338526596852646 => {
                    if pi.state.x < w.tx1 {
                        pi.state.compno = poc.compno0;
                    } else {
                        pi.state.y = pi.state.y.wrapping_add(
                            pi.state
                                .dy
                                .wrapping_sub(pi.state.y.wrapping_rem(pi.state.dy)),
                        );
                        current_block = 7245201122033322888;
                        break 'inner1;
                    }
                    current_block = 980989089337379490;
                }
                _ => {
                    if pi.state.layno < poc.layno1 {
                        let coord = PacketCoord {
                            layno: pi.state.layno,
                            resno: pi.state.resno,
                            compno: pi.state.compno,
                            precno: pi.state.precno,
                        };
                        if pi.include.try_mark(coord)? {
                            return Ok(Some(Packet::from(coord)));
                        }
                        current_block = 10853015579903106591;
                        continue 'inner1;
                    } else {
                        current_block = 15512526488502093901;
                    }
                }
            }
            'inner2: loop {
                match current_block {
                    15512526488502093901 => {
                        pi.state.resno = pi.state.resno.wrapping_add(1);
                    }
                    _ => {
                        if pi.state.compno < poc.compno1 {
                            pi.state.resno = poc.resno0;
                        } else {
                            pi.state.x = pi.state.x.wrapping_add(
                                pi.state
                                    .dx
                                    .wrapping_sub(pi.state.x.wrapping_rem(pi.state.dx)),
                            );
                            current_block = 8845338526596852646;
                            break 'inner2;
                        }
                    }
                }
                let Some(comp) = pi.cfg.component(pi.state.compno) else {
                    pi.state.compno = pi.state.compno.wrapping_add(1);
                    current_block = 980989089337379490;
                    continue;
                };
                let numres = comp.resolutions.len() as u32;
                if pi.state.resno < opj_uint_min(poc.resno1, numres) {
                    levelno = 0;
                    trx0 = 0;
                    try0 = 0;
                    trx1 = 0;
                    try1 = 0;
                    rpx = 0;
                    rpy = 0;
                    prci = 0;
                    prcj = 0;
                    let res = &comp.resolutions[pi.state.resno as usize];
                    levelno = numres - 1 - pi.state.resno;

                    if ((comp.dx as u64) << levelno) >> levelno != comp.dx as u64
                        || ((comp.dy as u64) << levelno) >> levelno != comp.dy as u64
                    {
                        current_block = 15512526488502093901;
                        continue;
                    }

                    trx0 =
                        opj_uint64_ceildiv_res_uint32(tile.tx0 as u64, (comp.dx as u64) << levelno);
                    try0 =
                        opj_uint64_ceildiv_res_uint32(tile.ty0 as u64, (comp.dy as u64) << levelno);
                    trx1 =
                        opj_uint64_ceildiv_res_uint32(tile.tx1 as u64, (comp.dx as u64) << levelno);
                    try1 =
                        opj_uint64_ceildiv_res_uint32(tile.ty1 as u64, (comp.dy as u64) << levelno);
                    rpx = res.pdx.wrapping_add(levelno);
                    rpy = res.pdy.wrapping_add(levelno);

                    if ((comp.dx as u64) << rpx) >> rpx != comp.dx as u64
                        || ((comp.dy as u64) << rpy) >> rpy != comp.dy as u64
                    {
                        current_block = 15512526488502093901;
                        continue;
                    }
                    if !((pi.state.y as u64 % ((comp.dy as u64) << rpy)) == 0
                        || (pi.state.y == tile.ty0
                            && (((try0 as u64) << levelno) % (1u64 << rpy)) != 0))
                    {
                        current_block = 15512526488502093901;
                        continue;
                    }
                    if !((pi.state.x as u64 % ((comp.dx as u64) << rpx)) == 0
                        || (pi.state.x == tile.tx0
                            && (((trx0 as u64) << levelno) % (1u64 << rpx)) != 0))
                    {
                        current_block = 15512526488502093901;
                        continue;
                    }
                    if res.pw == 0 || res.ph == 0 {
                        current_block = 15512526488502093901;
                        continue;
                    }
                    if trx0 == trx1 || try0 == try1 {
                        current_block = 15512526488502093901;
                        continue;
                    }
                    prci = opj_uint_floordivpow2(
                        opj_uint64_ceildiv_res_uint32(
                            pi.state.x as u64,
                            (comp.dx as u64) << levelno,
                        ),
                        res.pdx,
                    )
                    .wrapping_sub(opj_uint_floordivpow2(trx0, res.pdx));
                    prcj = opj_uint_floordivpow2(
                        opj_uint64_ceildiv_res_uint32(
                            pi.state.y as u64,
                            (comp.dy as u64) << levelno,
                        ),
                        res.pdy,
                    )
                    .wrapping_sub(opj_uint_floordivpow2(try0, res.pdy));
                    pi.state.precno = prci.wrapping_add(prcj.wrapping_mul(res.pw));
                    pi.state.layno = poc.layno0;
                    current_block = 6281126495347172768;
                    continue 'outer;
                } else {
                    pi.state.compno = pi.state.compno.wrapping_add(1);
                    current_block = 980989089337379490;
                }
            }
        }
    }
}

/// Per-component minimum `(dx,dy)` over resolutions (CPRL inner init).
fn min_dx_dy_for_component(comp: &super::PiComponent) -> Result<(u32, u32), PiError> {
    let mut dx_acc: u32 = 0;
    let mut dy_acc: u32 = 0;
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
    if dx_acc == 0 || dy_acc == 0 {
        return Err(PiError::InvalidGeometry("dx/dy minimum (component)"));
    }
    Ok((dx_acc, dy_acc))
}

pub(crate) fn next_cprl(pi: &mut PacketIterator) -> Result<Option<Packet>, PiError> {
    let mut levelno: u32 = 0;
    let mut trx0: u32 = 0;
    let mut try0: u32 = 0;
    let mut trx1: u32 = 0;
    let mut try1: u32 = 0;
    let mut rpx: u32 = 0;
    let mut rpy: u32 = 0;
    let mut prci: u32 = 0;
    let mut prcj: u32 = 0;
    let mut current_block: u64;

    let tile = pi.cfg.tile;
    let w = pi.spatial_scan_window();
    let poc = pi.cfg.poc;

    if !pi.state.first {
        current_block = 13707613154239713890;
    } else {
        pi.state.first = false;
        pi.state.compno = poc.compno0;
        current_block = 3640593987805443782;
    }

    'outer: loop {
        match current_block {
            13707613154239713890 => {
                pi.state.layno = pi.state.layno.wrapping_add(1);
                current_block = 15594839951440953787;
            }
            _ => {
                if pi.state.compno >= poc.compno1 {
                    return Ok(None);
                }
                let Some(comp) = pi.cfg.component(pi.state.compno) else {
                    pi.state.compno = pi.state.compno.wrapping_add(1);
                    current_block = 3640593987805443782;
                    continue 'outer;
                };
                let (dx, dy) = min_dx_dy_for_component(comp)?;
                pi.state.dx = dx;
                pi.state.dy = dy;
                pi.state.y = w.ty0;
                current_block = 18153031941552419006;
            }
        }
        'inner1: loop {
            match current_block {
                18153031941552419006 => {
                    if pi.state.y < w.ty1 {
                        pi.state.x = w.tx0;
                    } else {
                        pi.state.compno = pi.state.compno.wrapping_add(1);
                        current_block = 3640593987805443782;
                        break 'inner1;
                    }
                    current_block = 10692455896603418738;
                }
                _ => {
                    if pi.state.layno < poc.layno1 {
                        let coord = PacketCoord {
                            layno: pi.state.layno,
                            resno: pi.state.resno,
                            compno: pi.state.compno,
                            precno: pi.state.precno,
                        };
                        if pi.include.try_mark(coord)? {
                            return Ok(Some(Packet::from(coord)));
                        }
                        current_block = 13707613154239713890;
                        continue 'inner1;
                    } else {
                        current_block = 3123434771885419771;
                    }
                }
            }
            'inner2: loop {
                match current_block {
                    3123434771885419771 => {
                        pi.state.resno = pi.state.resno.wrapping_add(1);
                    }
                    _ => {
                        if pi.state.x < w.tx1 {
                            pi.state.resno = poc.resno0;
                        } else {
                            pi.state.y = pi.state.y.wrapping_add(
                                pi.state
                                    .dy
                                    .wrapping_sub(pi.state.y.wrapping_rem(pi.state.dy)),
                            );
                            current_block = 18153031941552419006;
                            break 'inner2;
                        }
                    }
                }
                let Some(comp) = pi.cfg.component(pi.state.compno) else {
                    pi.state.compno = pi.state.compno.wrapping_add(1);
                    current_block = 3640593987805443782;
                    continue 'outer;
                };
                let numres = comp.resolutions.len() as u32;
                let max_res = opj_uint_min(poc.resno1, numres);
                if pi.state.resno < max_res {
                    levelno = 0;
                    trx0 = 0;
                    try0 = 0;
                    trx1 = 0;
                    try1 = 0;
                    rpx = 0;
                    rpy = 0;
                    prci = 0;
                    prcj = 0;
                    let res = &comp.resolutions[pi.state.resno as usize];
                    levelno = numres - 1 - pi.state.resno;

                    if ((comp.dx as u64) << levelno) >> levelno != comp.dx as u64
                        || ((comp.dy as u64) << levelno) >> levelno != comp.dy as u64
                    {
                        current_block = 3123434771885419771;
                        continue;
                    }

                    trx0 =
                        opj_uint64_ceildiv_res_uint32(tile.tx0 as u64, (comp.dx as u64) << levelno);
                    try0 =
                        opj_uint64_ceildiv_res_uint32(tile.ty0 as u64, (comp.dy as u64) << levelno);
                    trx1 =
                        opj_uint64_ceildiv_res_uint32(tile.tx1 as u64, (comp.dx as u64) << levelno);
                    try1 =
                        opj_uint64_ceildiv_res_uint32(tile.ty1 as u64, (comp.dy as u64) << levelno);
                    rpx = res.pdx.wrapping_add(levelno);
                    rpy = res.pdy.wrapping_add(levelno);

                    if ((comp.dx as u64) << rpx) >> rpx != comp.dx as u64
                        || ((comp.dy as u64) << rpy) >> rpy != comp.dy as u64
                    {
                        current_block = 3123434771885419771;
                        continue;
                    }
                    if !((pi.state.y as u64 % ((comp.dy as u64) << rpy)) == 0
                        || (pi.state.y == tile.ty0
                            && (((try0 as u64) << levelno) % (1u64 << rpy)) != 0))
                    {
                        current_block = 3123434771885419771;
                        continue;
                    }
                    if !((pi.state.x as u64 % ((comp.dx as u64) << rpx)) == 0
                        || (pi.state.x == tile.tx0
                            && (((trx0 as u64) << levelno) % (1u64 << rpx)) != 0))
                    {
                        current_block = 3123434771885419771;
                        continue;
                    }
                    if res.pw == 0 || res.ph == 0 {
                        current_block = 3123434771885419771;
                        continue;
                    }
                    if trx0 == trx1 || try0 == try1 {
                        current_block = 3123434771885419771;
                        continue;
                    }
                    prci = opj_uint_floordivpow2(
                        opj_uint64_ceildiv_res_uint32(
                            pi.state.x as u64,
                            (comp.dx as u64) << levelno,
                        ),
                        res.pdx,
                    )
                    .wrapping_sub(opj_uint_floordivpow2(trx0, res.pdx));
                    prcj = opj_uint_floordivpow2(
                        opj_uint64_ceildiv_res_uint32(
                            pi.state.y as u64,
                            (comp.dy as u64) << levelno,
                        ),
                        res.pdy,
                    )
                    .wrapping_sub(opj_uint_floordivpow2(try0, res.pdy));
                    pi.state.precno = prci.wrapping_add(prcj.wrapping_mul(res.pw));
                    pi.state.layno = poc.layno0;
                    current_block = 15594839951440953787;
                    continue 'outer;
                } else {
                    pi.state.x = pi.state.x.wrapping_add(
                        pi.state
                            .dx
                            .wrapping_sub(pi.state.x.wrapping_rem(pi.state.dx)),
                    );
                    current_block = 10692455896603418738;
                }
            }
        }
    }
}
