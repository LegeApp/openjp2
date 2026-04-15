use crate::coders::bio::{BioReader, BioWriter};
use crate::event::*;
use crate::openjpeg::*;
use crate::types::{TGT_NO_PARENT, opj_tgt_node_t, opj_tgt_tree_t};

/*
 * Tag-tree coder — nodes are `Vec`-backed with parent indices (no raw parent pointers).
 * Copyright text preserved in repository history (OpenJPEG 2-clause BSD).
 */

#[inline]
fn default_node() -> opj_tgt_node_t {
    opj_tgt_node_t {
        parent: TGT_NO_PARENT,
        value: 0,
        low: 0,
        known: 0,
    }
}

/// Build `numnodes` and per-level counts `nplh` / `nplv`; returns `None` if tree would be empty.
fn tgt_count_nodes(
    numleafsh: OPJ_UINT32,
    numleafsv: OPJ_UINT32,
    nplh: &mut [OPJ_INT32; 32],
    nplv: &mut [OPJ_INT32; 32],
) -> Option<(OPJ_UINT32, OPJ_UINT32)> {
    let mut numlvls: OPJ_UINT32 = 0;
    let mut numnodes: OPJ_UINT32 = 0;
    nplh[0] = numleafsh as OPJ_INT32;
    nplv[0] = numleafsv as OPJ_INT32;
    loop {
        let n = (nplh[numlvls as usize] * nplv[numlvls as usize]) as OPJ_UINT32;
        nplh[numlvls.wrapping_add(1) as usize] = (nplh[numlvls as usize] + 1) / 2;
        nplv[numlvls.wrapping_add(1) as usize] = (nplv[numlvls as usize] + 1) / 2;
        numnodes = numnodes.wrapping_add(n);
        numlvls = numlvls.wrapping_add(1);
        if n <= 1 {
            break;
        }
    }
    if numnodes == 0 {
        None
    } else {
        Some((numnodes, numlvls))
    }
}

/// Link parents for leaf → root; matches original OpenJPEG index walk.
fn tgt_link_parents(
    nodes: &mut [opj_tgt_node_t],
    numleafsh: OPJ_UINT32,
    numleafsv: OPJ_UINT32,
    numlvls: OPJ_UINT32,
    nplh: &[OPJ_INT32; 32],
    nplv: &[OPJ_INT32; 32],
) {
    let mut node_idx: usize = 0;
    let mut l_parent_idx: usize = numleafsh.wrapping_mul(numleafsv) as usize;
    let mut l_parent_idx0 = l_parent_idx;
    let mut i: OPJ_UINT32 = 0;
    while i < numlvls.wrapping_sub(1) {
        let mut j: OPJ_INT32 = 0;
        while j < nplv[i as usize] {
            let mut k = nplh[i as usize];
            loop {
                k -= 1;
                if k < 0 {
                    break;
                }
                nodes[node_idx].parent = l_parent_idx as OPJ_UINT32;
                node_idx += 1;
                k -= 1;
                if k >= 0 {
                    nodes[node_idx].parent = l_parent_idx as OPJ_UINT32;
                    node_idx += 1;
                }
                l_parent_idx += 1;
            }
            if j & 1 != 0 || j == nplv[i as usize] - 1 {
                l_parent_idx0 = l_parent_idx;
            } else {
                l_parent_idx = l_parent_idx0;
                l_parent_idx0 = l_parent_idx0.wrapping_add(nplh[i as usize] as usize);
            }
            j += 1;
        }
        i += 1;
    }
    if node_idx < nodes.len() {
        nodes[node_idx].parent = TGT_NO_PARENT;
    }
}

pub(crate) fn opj_tgt_create(
    numleafsh: OPJ_UINT32,
    numleafsv: OPJ_UINT32,
    _p_manager: &mut opj_event_mgr,
) -> *mut opj_tgt_tree_t {
    let mut nplh: [OPJ_INT32; 32] = [0; 32];
    let mut nplv: [OPJ_INT32; 32] = [0; 32];
    let Some((numnodes, numlvls)) = tgt_count_nodes(numleafsh, numleafsv, &mut nplh, &mut nplv)
    else {
        return std::ptr::null_mut::<opj_tgt_tree_t>();
    };
    let mut nodes = vec![default_node(); numnodes as usize];
    tgt_link_parents(
        &mut nodes,
        numleafsh,
        numleafsv,
        numlvls,
        &nplh,
        &nplv,
    );
    let nodes_size = numnodes.wrapping_mul(core::mem::size_of::<opj_tgt_node_t>() as u32);
    let mut tree = Box::new(opj_tgt_tree_t {
        numleafsh,
        numleafsv,
        numnodes,
        nodes_size,
        nodes,
    });
    opj_tgt_reset(core::ptr::from_mut(&mut *tree));
    Box::into_raw(tree)
}

pub(crate) fn opj_tgt_init(
    p_tree: *mut opj_tgt_tree_t,
    p_num_leafs_h: OPJ_UINT32,
    p_num_leafs_v: OPJ_UINT32,
    _p_manager: &mut opj_event_mgr,
) -> *mut opj_tgt_tree_t {
    unsafe {
        if p_tree.is_null() {
            return std::ptr::null_mut::<opj_tgt_tree_t>();
        }
        if (*p_tree).numleafsh != p_num_leafs_h || (*p_tree).numleafsv != p_num_leafs_v {
            let mut l_nplh: [OPJ_INT32; 32] = [0; 32];
            let mut l_nplv: [OPJ_INT32; 32] = [0; 32];
            let Some((numnodes, l_num_levels)) =
                tgt_count_nodes(p_num_leafs_h, p_num_leafs_v, &mut l_nplh, &mut l_nplv)
            else {
                opj_tgt_destroy(p_tree);
                return std::ptr::null_mut::<opj_tgt_tree_t>();
            };
            let l_node_size = numnodes.wrapping_mul(core::mem::size_of::<opj_tgt_node_t>() as u32);
            (*p_tree).numleafsh = p_num_leafs_h;
            (*p_tree).numleafsv = p_num_leafs_v;
            (*p_tree).numnodes = numnodes;
            (*p_tree).nodes_size = l_node_size;
            (*p_tree).nodes.resize(numnodes as usize, default_node());
            tgt_link_parents(
                &mut (*p_tree).nodes,
                p_num_leafs_h,
                p_num_leafs_v,
                l_num_levels,
                &l_nplh,
                &l_nplv,
            );
        }
        opj_tgt_reset(p_tree);
        p_tree
    }
}

pub(crate) fn opj_tgt_destroy(p_tree: *mut opj_tgt_tree_t) {
    if p_tree.is_null() {
        return;
    }
    unsafe {
        drop(Box::from_raw(p_tree));
    }
}

pub(crate) fn opj_tgt_reset(p_tree: *mut opj_tgt_tree_t) {
    unsafe {
        if p_tree.is_null() {
            return;
        }
        for node in &mut (*p_tree).nodes {
            node.value = 999i32;
            node.low = 0i32;
            node.known = 0;
        }
    }
}

pub(crate) fn opj_tgt_setvalue(tree: *mut opj_tgt_tree_t, leafno: OPJ_UINT32, value: OPJ_INT32) {
    unsafe {
        if tree.is_null() {
            return;
        }
        let nodes = &mut (*tree).nodes;
        let mut idx = leafno as usize;
        loop {
            let node = &mut nodes[idx];
            if node.value <= value {
                break;
            }
            node.value = value;
            if node.parent == TGT_NO_PARENT {
                break;
            }
            idx = node.parent as usize;
        }
    }
}

pub(crate) fn opj_tgt_encode(
    bio: &mut BioWriter<'_>,
    tree: *mut opj_tgt_tree_t,
    leafno: OPJ_UINT32,
    threshold: OPJ_INT32,
) {
    unsafe {
        if tree.is_null() {
            return;
        }
        let nodes = &mut (*tree).nodes;
        let mut stk: [usize; 31] = [0; 31];
        let mut depth: usize = 0;
        let mut node_idx = leafno as usize;
        while nodes[node_idx].parent != TGT_NO_PARENT {
            stk[depth] = node_idx;
            depth += 1;
            node_idx = nodes[node_idx].parent as usize;
        }
        let mut low: OPJ_INT32 = 0;
        loop {
            {
                let node = &mut nodes[node_idx];
                if low > node.low {
                    node.low = low;
                } else {
                    low = node.low;
                }
                while low < threshold {
                    if low >= node.value {
                        if node.known == 0 {
                            bio.putbit(1);
                            node.known = 1;
                        }
                        break;
                    } else {
                        bio.putbit(0);
                        low += 1;
                    }
                }
                node.low = low;
            }
            if depth == 0 {
                break;
            }
            depth -= 1;
            node_idx = stk[depth];
        }
    }
}

pub(crate) fn opj_tgt_decode(
    bio: &mut BioReader<'_>,
    tree: *mut opj_tgt_tree_t,
    leafno: OPJ_UINT32,
    threshold: OPJ_INT32,
) -> OPJ_UINT32 {
    unsafe {
        if tree.is_null() {
            return 0;
        }
        let nodes = &mut (*tree).nodes;
        let mut stk: [usize; 31] = [0; 31];
        let mut depth: usize = 0;
        let mut node_idx = leafno as usize;
        while nodes[node_idx].parent != TGT_NO_PARENT {
            stk[depth] = node_idx;
            depth += 1;
            node_idx = nodes[node_idx].parent as usize;
        }
        let mut low: OPJ_INT32 = 0;
        loop {
            {
                let node = &mut nodes[node_idx];
                if low > node.low {
                    node.low = low;
                } else {
                    low = node.low;
                }
                while low < threshold && low < node.value {
                    if bio.read(1) != 0 {
                        node.value = low;
                    } else {
                        low += 1;
                    }
                }
                node.low = low;
            }
            if depth == 0 {
                break;
            }
            depth -= 1;
            node_idx = stk[depth];
        }
        let root_val = nodes[node_idx].value;
        (if root_val < threshold { 1i32 } else { 0i32 }) as OPJ_UINT32
    }
}
