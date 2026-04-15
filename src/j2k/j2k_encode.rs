use super::*;

pub(super) fn opj_j2k_initialise_4K_poc(
    mut POC: *mut opj_poc_t,
    mut numres: core::ffi::c_int,
) -> core::ffi::c_int {
    unsafe {
        (*POC.offset(0)).tile = 1 as OPJ_UINT32;
        (*POC.offset(0)).resno0 = 0 as OPJ_UINT32;
        (*POC.offset(0)).compno0 = 0 as OPJ_UINT32;
        (*POC.offset(0)).layno1 = 1 as OPJ_UINT32;
        (*POC.offset(0)).resno1 = (numres - 1i32) as OPJ_UINT32;
        (*POC.offset(0)).compno1 = 3 as OPJ_UINT32;
        (*POC.offset(0)).prg1 = OPJ_CPRL;
        (*POC.offset(1)).tile = 1 as OPJ_UINT32;
        (*POC.offset(1)).resno0 = (numres - 1i32) as OPJ_UINT32;
        (*POC.offset(1)).compno0 = 0 as OPJ_UINT32;
        (*POC.offset(1)).layno1 = 1 as OPJ_UINT32;
        (*POC.offset(1)).resno1 = numres as OPJ_UINT32;
        (*POC.offset(1)).compno1 = 3 as OPJ_UINT32;
        (*POC.offset(1)).prg1 = OPJ_CPRL;
        2i32
    }
}

pub(super) fn opj_j2k_set_cinema_parameters(
    mut parameters: &mut EncoderParameters,
    mut image: &mut opj_image,
    mut p_manager: &mut opj_event_mgr,
) {
    /* Configure cinema parameters */
    let mut i: core::ffi::c_int = 0;
    /* No tiling */
    parameters.tile_size_on = 0i32;
    parameters.cp_tdx = 1i32;
    parameters.cp_tdy = 1i32;
    /* One tile part for each component */
    parameters.tp_flag = 'C' as i32 as core::ffi::c_char;
    parameters.tp_on = 1 as core::ffi::c_char;
    /* Tile and Image shall be at (0,0) */
    parameters.cp_tx0 = 0i32;
    parameters.cp_ty0 = 0i32;
    parameters.image_offset_x0 = 0i32;
    parameters.image_offset_y0 = 0i32;
    /* Codeblock size= 32*32 */
    parameters.cblockw_init = 32i32;
    parameters.cblockh_init = 32i32;
    /* Codeblock style: no mode switch enabled */
    parameters.mode = 0i32;
    /* No ROI */
    parameters.roi_compno = -(1i32);
    /* No subsampling */
    parameters.subsampling_dx = 1i32;
    parameters.subsampling_dy = 1i32;
    /* 9-7 transform */
    parameters.irreversible = 1i32;
    /* Number of layers */
    if parameters.tcp_numlayers > 1i32 {
        event_msg!(p_manager, EVT_WARNING,
                  "JPEG 2000 Profile-3 and 4 (2k/4k dc profile) requires:\n1 single quality layer-> Number of layers forced to 1 (rather than %d)\n-> Rate of the last layer (%3.1f) will be used",
                  parameters.tcp_numlayers,
                  parameters.tcp_rates[(parameters.tcp_numlayers -
                                               1i32) as usize]
                      as core::ffi::c_double);
        parameters.tcp_rates[0_usize] =
            parameters.tcp_rates[(parameters.tcp_numlayers - 1i32) as usize];
        parameters.tcp_numlayers = 1i32
    }
    /* Resolution levels */
    match parameters.rsiz as core::ffi::c_int {
        3 => {
            if parameters.numresolution > 6i32 {
                event_msg!(p_manager, EVT_WARNING,
                          "JPEG 2000 Profile-3 (2k dc profile) requires:\nNumber of decomposition levels <= 5\n-> Number of decomposition levels forced to 5 (rather than %d)\n",
                          parameters.numresolution + 1i32);
                parameters.numresolution = 6i32
            }
        }
        4 => {
            if parameters.numresolution < 2i32 {
                event_msg!(p_manager, EVT_WARNING,
                          "JPEG 2000 Profile-4 (4k dc profile) requires:\nNumber of decomposition levels >= 1 && <= 6\n-> Number of decomposition levels forced to 1 (rather than %d)\n",
                          parameters.numresolution + 1i32);
                parameters.numresolution = 1i32
            } else if parameters.numresolution > 7i32 {
                event_msg!(p_manager, EVT_WARNING,
                          "JPEG 2000 Profile-4 (4k dc profile) requires:\nNumber of decomposition levels >= 1 && <= 6\n-> Number of decomposition levels forced to 6 (rather than %d)\n",
                          parameters.numresolution + 1i32);
                parameters.numresolution = 7i32
            }
        }
        _ => {}
    }
    /* Precincts */
    parameters.csty |= 0x1i32;
    if parameters.numresolution == 1i32 {
        parameters.res_spec = 1i32;
        parameters.prcw_init[0_usize] = 128i32;
        parameters.prch_init[0_usize] = 128i32
    } else {
        parameters.res_spec = parameters.numresolution - 1i32;
        i = 0i32;
        while i < parameters.res_spec {
            parameters.prcw_init[i as usize] = 256i32;
            parameters.prch_init[i as usize] = 256i32;
            i += 1
        }
    }
    /* The progression order shall be CPRL */
    parameters.prog_order = OPJ_CPRL;
    /* Progression order changes for 4K, disallowed for 2K */
    if parameters.rsiz as core::ffi::c_int == 0x4i32 {
        parameters.numpocs =
            opj_j2k_initialise_4K_poc(parameters.POC.as_mut_ptr(), parameters.numresolution)
                as OPJ_UINT32
    } else {
        parameters.numpocs = 0 as OPJ_UINT32
    }
    /* Limited bit-rate */
    parameters.cp_disto_alloc = 1i32;
    if parameters.max_cs_size <= 0i32 {
        parameters.max_cs_size = 1302083i32;
        event_msg!(p_manager, EVT_WARNING,
                  "JPEG 2000 Profile-3 and 4 (2k/4k dc profile) requires:\nMaximum 1302083 compressed bytes @ 24fps\nAs no rate has been given, this limit will be used.\n");
    } else if parameters.max_cs_size > 1302083i32 {
        event_msg!(p_manager, EVT_WARNING,
                  "JPEG 2000 Profile-3 and 4 (2k/4k dc profile) requires:\nMaximum 1302083 compressed bytes @ 24fps\n-> Specified rate exceeds this limit. Rate will be forced to 1302083 bytes.\n");
        parameters.max_cs_size = 1302083i32
    }
    if parameters.max_comp_size <= 0i32 {
        parameters.max_comp_size = 1041666i32;
        event_msg!(p_manager, EVT_WARNING,
                  "JPEG 2000 Profile-3 and 4 (2k/4k dc profile) requires:\nMaximum 1041666 compressed bytes @ 24fps\nAs no rate has been given, this limit will be used.\n");
    } else if parameters.max_comp_size > 1041666i32 {
        event_msg!(p_manager, EVT_WARNING,
                  "JPEG 2000 Profile-3 and 4 (2k/4k dc profile) requires:\nMaximum 1041666 compressed bytes @ 24fps\n-> Specified rate exceeds this limit. Rate will be forced to 1041666 bytes.\n");
        parameters.max_comp_size = 1041666i32
    }
    // image.comps is still a raw pointer
    let comp0 = unsafe { &*image.comps.offset(0) };
    parameters.tcp_rates[0_usize] = image
        .numcomps
        .wrapping_mul(comp0.w)
        .wrapping_mul(comp0.h)
        .wrapping_mul(comp0.prec) as OPJ_FLOAT32
        / (parameters.max_cs_size as OPJ_UINT32)
            .wrapping_mul(8u32)
            .wrapping_mul(comp0.dx)
            .wrapping_mul(comp0.dy) as OPJ_FLOAT32;
}

pub(super) fn opj_j2k_is_cinema_compliant(
    mut image: &mut opj_image,
    mut rsiz: OPJ_UINT16,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        /* Number of components */
        if image.numcomps != 3u32 {
            event_msg!(p_manager, EVT_WARNING,
                      "JPEG 2000 Profile-3 (2k dc profile) requires:\n3 components-> Number of components of input image (%d) is not compliant\n-> Non-profile-3 codestream will be generated\n",
                      image.numcomps);
            return 0i32;
        }
        /* Bitdepth */
        i = 0 as OPJ_UINT32;
        while i < image.numcomps {
            if ((*image.comps.offset(i as isize)).prec != 12u32) as core::ffi::c_uint
                | (*image.comps.offset(i as isize)).sgnd
                != 0
            {
                let tmp_str = if (*image.comps.offset(i as isize)).sgnd != 0 {
                    "signed"
                } else {
                    "unsigned"
                };
                event_msg!(p_manager, EVT_WARNING,
                          "JPEG 2000 Profile-3 (2k dc profile) requires:\nPrecision of each component shall be 12 bits unsigned-> At least component %d of input image (%d bits, %s) is not compliant\n-> Non-profile-3 codestream will be generated\n", i,
                          (*image.comps.offset(i as isize)).prec, tmp_str);
                return 0i32;
            }
            i += 1;
        }
        /* Image size */
        match rsiz as core::ffi::c_int {
            3 => {
                if ((*image.comps.offset(0)).w > 2048u32) as core::ffi::c_int
                    | ((*image.comps.offset(0)).h > 1080u32) as core::ffi::c_int
                    != 0
                {
                    event_msg!(p_manager, EVT_WARNING,
                              "JPEG 2000 Profile-3 (2k dc profile) requires:\nwidth <= 2048 and height <= 1080\n-> Input image size %d x %d is not compliant\n-> Non-profile-3 codestream will be generated\n",
                              (*image.comps.offset(0i32 as
                                                          isize)).w,
                              (*image.comps.offset(0i32 as
                                                          isize)).h);
                    return 0i32;
                }
            }
            4 => {
                if ((*image.comps.offset(0)).w > 4096u32) as core::ffi::c_int
                    | ((*image.comps.offset(0)).h > 2160u32) as core::ffi::c_int
                    != 0
                {
                    event_msg!(p_manager, EVT_WARNING,
                              "JPEG 2000 Profile-4 (4k dc profile) requires:\nwidth <= 4096 and height <= 2160\n-> Image size %d x %d is not compliant\n-> Non-profile-4 codestream will be generated\n",
                              (*image.comps.offset(0i32 as
                                                          isize)).w,
                              (*image.comps.offset(0i32 as
                                                          isize)).h);
                    return 0i32;
                }
            }
            _ => {}
        }
        1i32
    }
}

pub(super) fn opj_j2k_get_imf_max_NL(
    mut parameters: &mut EncoderParameters,
    mut image: &mut opj_image,
) -> core::ffi::c_int {
    /* Decomposition levels */
    let rsiz = parameters.rsiz;
    let profile = (rsiz as core::ffi::c_int & 0xff00i32) as OPJ_UINT16;
    let XTsiz = if parameters.tile_size_on != 0 {
        parameters.cp_tdx as OPJ_UINT32
    } else {
        image.x1
    };
    match profile as core::ffi::c_int {
        1024 => return 5i32,
        1280 => return 6i32,
        1536 => return 7i32,
        1792 => {
            if XTsiz >= 2048u32 {
                return 5i32;
            } else if XTsiz >= 1024u32 {
                return 4i32;
            }
        }
        2048 => {
            if XTsiz >= 4096u32 {
                return 6i32;
            } else if XTsiz >= 2048u32 {
                return 5i32;
            } else if XTsiz >= 1024u32 {
                return 4i32;
            }
        }
        2304 => {
            if XTsiz >= 8192u32 {
                return 7i32;
            } else if XTsiz >= 4096u32 {
                return 6i32;
            } else if XTsiz >= 2048u32 {
                return 5i32;
            } else if XTsiz >= 1024u32 {
                return 4i32;
            }
        }
        _ => {}
    }
    -(1i32)
}

pub(super) fn opj_j2k_set_imf_parameters(
    mut parameters: &mut EncoderParameters,
    mut image: &mut opj_image,
    mut _p_manager: &mut opj_event_mgr,
) {
    let rsiz = parameters.rsiz;
    let profile = (rsiz as core::ffi::c_int & 0xff00i32) as OPJ_UINT16;
    /* Override defaults set by opj_set_default_encoder_parameters */
    if parameters.cblockw_init == 64i32 && parameters.cblockh_init == 64i32 {
        parameters.cblockw_init = 32i32;
        parameters.cblockh_init = 32i32
    }
    /* One tile part for each component */
    parameters.tp_flag = 'C' as i32 as core::ffi::c_char;
    parameters.tp_on = 1 as core::ffi::c_char;
    if parameters.prog_order as core::ffi::c_int == OPJ_LRCP as core::ffi::c_int {
        parameters.prog_order = OPJ_CPRL
    }
    if profile as core::ffi::c_int == 0x400i32
        || profile as core::ffi::c_int == 0x500i32
        || profile as core::ffi::c_int == 0x600i32
    {
        /* 9-7 transform */
        parameters.irreversible = 1i32
    }
    /* Adjust the number of resolutions if set to its defaults */
    if parameters.numresolution == 6i32 && image.x0 == 0u32 && image.y0 == 0u32 {
        let max_NL = opj_j2k_get_imf_max_NL(parameters, image);
        if max_NL >= 0i32 && parameters.numresolution > max_NL {
            parameters.numresolution = max_NL + 1i32
        }
        /* Note: below is generic logic */
        if parameters.tile_size_on == 0 {
            while parameters.numresolution > 0i32 {
                if image.x1 < (1u32) << (parameters.numresolution as OPJ_UINT32).wrapping_sub(1u32)
                {
                    parameters.numresolution -= 1
                } else {
                    if image.y1
                        >= (1u32) << (parameters.numresolution as OPJ_UINT32).wrapping_sub(1u32)
                    {
                        break;
                    }
                    parameters.numresolution -= 1
                }
            }
        }
    }
    /* Set defaults precincts */
    if parameters.csty == 0i32 {
        parameters.csty |= 0x1i32;
        if parameters.numresolution == 1i32 {
            parameters.res_spec = 1i32;
            parameters.prcw_init[0_usize] = 128i32;
            parameters.prch_init[0_usize] = 128i32
        } else {
            let mut i: core::ffi::c_int = 0;
            parameters.res_spec = parameters.numresolution - 1i32;
            i = 0i32;
            while i < parameters.res_spec {
                parameters.prcw_init[i as usize] = 256i32;
                parameters.prch_init[i as usize] = 256i32;
                i += 1
            }
        }
    };
}

pub(super) fn opj_j2k_is_imf_compliant(
    mut parameters: &mut EncoderParameters,
    mut image: &mut opj_image,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let rsiz = parameters.rsiz;
        let profile = (rsiz as core::ffi::c_int & 0xff00i32) as OPJ_UINT16;
        let mainlevel = (rsiz as core::ffi::c_int & 0xfi32) as OPJ_UINT16;
        let sublevel = (rsiz as core::ffi::c_int >> 4i32 & 0xfi32) as OPJ_UINT16;
        let NL = parameters.numresolution - 1i32;
        let XTsiz = if parameters.tile_size_on != 0 {
            parameters.cp_tdx as OPJ_UINT32
        } else {
            image.x1
        };
        let mut ret = 1i32;
        /* Validate mainlevel */
        if mainlevel as core::ffi::c_int > 11i32 {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF profile require mainlevel <= 11.\n-> %d is thus not compliant\n-> Non-IMF codestream will be generated\n",
                      mainlevel as core::ffi::c_int);
            ret = 0i32
        } else {
            /* Validate sublevel */
            assert!(
                core::mem::size_of::<[OPJ_UINT16; 12]>()
                    == ((11i32 + 1i32) as usize).wrapping_mul(core::mem::size_of::<OPJ_UINT16>())
            );
            if sublevel as core::ffi::c_int
                > tabMaxSubLevelFromMainLevel[mainlevel as usize] as core::ffi::c_int
            {
                event_msg!(p_manager, EVT_WARNING,
                          "IMF profile require sublevel <= %d for mainlevel = %d.\n-> %d is thus not compliant\n-> Non-IMF codestream will be generated\n",
                          tabMaxSubLevelFromMainLevel[mainlevel as usize] as
                              core::ffi::c_int, mainlevel as core::ffi::c_int,
                          sublevel as core::ffi::c_int);
                ret = 0i32
            }
        }
        /* Number of components */
        if image.numcomps > 3u32 {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF profiles require at most 3 components.\n-> Number of components of input image (%d) is not compliant\n-> Non-IMF codestream will be generated\n",
                      image.numcomps);
            ret = 0i32
        }
        if image.x0 != 0u32 || image.y0 != 0u32 {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF profiles require image origin to be at 0,0.\n-> %d,%d is not compliant\n-> Non-IMF codestream will be generated\n", image.x0,
                      (image.y0 != 0u32) as
                          core::ffi::c_int);
            ret = 0i32
        }
        if parameters.cp_tx0 != 0i32 || parameters.cp_ty0 != 0i32 {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF profiles require tile origin to be at 0,0.\n-> %d,%d is not compliant\n-> Non-IMF codestream will be generated\n",
                      parameters.cp_tx0, parameters.cp_ty0);
            ret = 0i32
        }
        if parameters.tile_size_on != 0 {
            if profile as core::ffi::c_int == 0x400i32
                || profile as core::ffi::c_int == 0x500i32
                || profile as core::ffi::c_int == 0x600i32
            {
                if (parameters.cp_tdx as OPJ_UINT32) < image.x1
                    || (parameters.cp_tdy as OPJ_UINT32) < image.y1
                {
                    event_msg!(p_manager, EVT_WARNING,
                              "IMF 2K/4K/8K single tile profiles require tile to be greater or equal to image size.\n-> %d,%d is lesser than %d,%d\n-> Non-IMF codestream will be generated\n",
                              parameters.cp_tdx, parameters.cp_tdy,
                              image.x1, image.y1);
                    ret = 0i32
                }
            } else if !(parameters.cp_tdx as OPJ_UINT32 >= image.x1
                && parameters.cp_tdy as OPJ_UINT32 >= image.y1)
                && !(parameters.cp_tdx == 1024i32 && parameters.cp_tdy == 1024i32)
                && !(parameters.cp_tdx == 2048i32
                    && parameters.cp_tdy == 2048i32
                    && (profile as core::ffi::c_int == 0x500i32
                        || profile as core::ffi::c_int == 0x600i32))
                && !(parameters.cp_tdx == 4096i32
                    && parameters.cp_tdy == 4096i32
                    && profile as core::ffi::c_int == 0x600i32)
            {
                event_msg!(p_manager, EVT_WARNING,
                                "IMF 2K_R/4K_R/8K_R single/multiple tile profiles require tile to be greater or equal to image size,\nor to be (1024,1024), or (2048,2048) for 4K_R/8K_R or (4096,4096) for 8K_R.\n-> %d,%d is non conformant\n-> Non-IMF codestream will be generated\n",
                                parameters.cp_tdx,
                                parameters.cp_tdy);
                ret = 0i32
            }
        }
        /* Bitdepth */
        i = 0 as OPJ_UINT32;
        while i < image.numcomps {
            if !((*image.comps.offset(i as isize)).prec >= 8u32
                && (*image.comps.offset(i as isize)).prec <= 16u32)
                || (*image.comps.offset(i as isize)).sgnd != 0
            {
                let tmp_str = if (*image.comps.offset(i as isize)).sgnd != 0 {
                    "signed"
                } else {
                    "unsigned"
                };
                event_msg!(p_manager, EVT_WARNING,
                          "IMF profiles require precision of each component to b in [8-16] bits unsigned-> At least component %d of input image (%d bits, %s) is not compliant\n-> Non-IMF codestream will be generated\n", i,
                          (*image.comps.offset(i as isize)).prec, tmp_str);
                ret = 0i32
            }
            i += 1;
        }
        /* Sub-sampling */
        i = 0 as OPJ_UINT32;
        while i < image.numcomps {
            if i == 0u32 && (*image.comps.offset(i as isize)).dx != 1u32 {
                event_msg!(p_manager, EVT_WARNING,
                          "IMF profiles require XRSiz1 == 1. Here it is set to %d.\n-> Non-IMF codestream will be generated\n",
                          (*image.comps.offset(i as isize)).dx);
                ret = 0i32
            }
            if i == 1u32
                && (*image.comps.offset(i as isize)).dx != 1u32
                && (*image.comps.offset(i as isize)).dx != 2u32
            {
                event_msg!(p_manager, EVT_WARNING,
                          "IMF profiles require XRSiz2 == 1 or 2. Here it is set to %d.\n-> Non-IMF codestream will be generated\n",
                          (*image.comps.offset(i as isize)).dx);
                ret = 0i32
            }
            if i > 1u32
                && (*image.comps.offset(i as isize)).dx
                    != (*image.comps.offset(i.wrapping_sub(1u32) as isize)).dx
            {
                event_msg!(p_manager, EVT_WARNING,
                          "IMF profiles require XRSiz%d to be the same as XRSiz2. Here it is set to %d instead of %d.\n-> Non-IMF codestream will be generated\n",
                          i.wrapping_add(1u32),
                          (*image.comps.offset(i as isize)).dx,
                          (*image.comps.offset(i.wrapping_sub(1 as
                                                                     core::ffi::c_int
                                                                     as
                                                                     core::ffi::c_uint)
                                                      as isize)).dx);
                ret = 0i32
            }
            if (*image.comps.offset(i as isize)).dy != 1u32 {
                event_msg!(p_manager, EVT_WARNING,
                          "IMF profiles require YRsiz == 1. Here it is set to %d for component %d.\n-> Non-IMF codestream will be generated\n",
                          (*image.comps.offset(i as isize)).dy, i);
                ret = 0i32
            }
            i += 1;
        }
        /* Image size */
        match profile as core::ffi::c_int {
            1024 | 1792 => {
                if ((*image.comps.offset(0)).w > 2048u32) as core::ffi::c_int
                    | ((*image.comps.offset(0)).h > 1556u32) as core::ffi::c_int
                    != 0
                {
                    event_msg!(p_manager, EVT_WARNING,
                              "IMF 2K/2K_R profile require:\nwidth <= 2048 and height <= 1556\n-> Input image size %d x %d is not compliant\n-> Non-IMF codestream will be generated\n",
                              (*image.comps.offset(0i32 as
                                                          isize)).w,
                              (*image.comps.offset(0i32 as
                                                          isize)).h);
                    ret = 0i32
                }
            }
            1280 | 2048 => {
                if ((*image.comps.offset(0)).w > 4096u32) as core::ffi::c_int
                    | ((*image.comps.offset(0)).h > 3112u32) as core::ffi::c_int
                    != 0
                {
                    event_msg!(p_manager, EVT_WARNING,
                              "IMF 4K/4K_R profile require:\nwidth <= 4096 and height <= 3112\n-> Input image size %d x %d is not compliant\n-> Non-IMF codestream will be generated\n",
                              (*image.comps.offset(0i32 as
                                                          isize)).w,
                              (*image.comps.offset(0i32 as
                                                          isize)).h);
                    ret = 0i32
                }
            }
            1536 | 2304 => {
                if ((*image.comps.offset(0)).w > 8192u32) as core::ffi::c_int
                    | ((*image.comps.offset(0)).h > 6224u32) as core::ffi::c_int
                    != 0
                {
                    event_msg!(p_manager, EVT_WARNING,
                              "IMF 8K/8K_R profile require:\nwidth <= 8192 and height <= 6224\n-> Input image size %d x %d is not compliant\n-> Non-IMF codestream will be generated\n",
                              (*image.comps.offset(0i32 as
                                                          isize)).w,
                              (*image.comps.offset(0i32 as
                                                          isize)).h);
                    ret = 0i32
                }
            }
            _ => {
                panic!("Unknown OPJ_PROFILE");
                //C: assert(0);
            }
        }
        if parameters.roi_compno != -(1i32) {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF profile forbid RGN / region of interest marker.\n-> Compression parameters specify a ROI\n-> Non-IMF codestream will be generated\n");
            ret = 0i32
        }
        if parameters.cblockw_init != 32i32 || parameters.cblockh_init != 32i32 {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF profile require code block size to be 32x32.\n-> Compression parameters set it to %dx%d.\n-> Non-IMF codestream will be generated\n",
                      parameters.cblockw_init, parameters.cblockh_init);
            ret = 0i32
        }
        if parameters.prog_order as core::ffi::c_int != OPJ_CPRL as core::ffi::c_int {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF profile require progression order to be CPRL.\n-> Compression parameters set it to %d.\n-> Non-IMF codestream will be generated\n",
                      parameters.prog_order as core::ffi::c_int);
            ret = 0i32
        }
        if parameters.numpocs != 0u32 {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF profile forbid POC markers.\n-> Compression parameters set %d POC.\n-> Non-IMF codestream will be generated\n",
                      parameters.numpocs);
            ret = 0i32
        }
        /* Codeblock style: no mode switch enabled */
        if parameters.mode != 0i32 {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF profile forbid mode switch in code block style.\n-> Compression parameters set code block style to %d.\n-> Non-IMF codestream will be generated\n",
                      parameters.mode);
            ret = 0i32
        }
        if profile as core::ffi::c_int == 0x400i32
            || profile as core::ffi::c_int == 0x500i32
            || profile as core::ffi::c_int == 0x600i32
        {
            /* Expect 9-7 transform */
            if parameters.irreversible != 1i32 {
                event_msg!(p_manager, EVT_WARNING,
                          "IMF 2K/4K/8K profiles require 9-7 Irreversible Transform.\n-> Compression parameters set it to reversible.\n-> Non-IMF codestream will be generated\n");
                ret = 0i32
            }
        } else if parameters.irreversible != 0i32 {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF 2K/4K/8K profiles require 5-3 reversible Transform.\n-> Compression parameters set it to irreversible.\n-> Non-IMF codestream will be generated\n");
            ret = 0i32
        }
        /* Expect 5-3 transform */
        /* Number of layers */
        if parameters.tcp_numlayers != 1i32 {
            event_msg!(p_manager, EVT_WARNING,
                      "IMF 2K/4K/8K profiles require 1 single quality layer.\n-> Number of layers is %d.\n-> Non-IMF codestream will be generated\n",
                      parameters.tcp_numlayers);
            ret = 0i32
        }
        /* Decomposition levels */
        match profile as core::ffi::c_int {
            1024 => {
                if !(1i32..=5i32).contains(&NL) {
                    event_msg!(p_manager, EVT_WARNING,
                              "IMF 2K profile requires 1 <= NL <= 5:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n", NL);
                    ret = 0i32
                }
            }
            1280 => {
                if !(1i32..=6i32).contains(&NL) {
                    event_msg!(p_manager, EVT_WARNING,
                              "IMF 4K profile requires 1 <= NL <= 6:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n", NL);
                    ret = 0i32
                }
            }
            1536 => {
                if !(1i32..=7i32).contains(&NL) {
                    event_msg!(p_manager, EVT_WARNING,
                              "IMF 8K profile requires 1 <= NL <= 7:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n", NL);
                    ret = 0i32
                }
            }
            1792 => {
                if XTsiz >= 2048u32 {
                    if !(1i32..=5i32).contains(&NL) {
                        event_msg!(p_manager, EVT_WARNING,
                                  "IMF 2K_R profile requires 1 <= NL <= 5 for XTsiz >= 2048:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n",
                                  NL);
                        ret = 0i32
                    }
                } else if XTsiz >= 1024u32 && !(1i32..=4i32).contains(&NL) {
                    event_msg!(p_manager, EVT_WARNING,
                                "IMF 2K_R profile requires 1 <= NL <= 4 for XTsiz in [1024,2048[:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n",
                                NL);
                    ret = 0i32
                }
            }
            2048 => {
                if XTsiz >= 4096u32 {
                    if !(1i32..=6i32).contains(&NL) {
                        event_msg!(p_manager, EVT_WARNING,
                                  "IMF 4K_R profile requires 1 <= NL <= 6 for XTsiz >= 4096:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n",
                                  NL);
                        ret = 0i32
                    }
                } else if XTsiz >= 2048u32 {
                    if !(1i32..=5i32).contains(&NL) {
                        event_msg!(p_manager, EVT_WARNING,
                                  "IMF 4K_R profile requires 1 <= NL <= 5 for XTsiz in [2048,4096[:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n",
                                  NL);
                        ret = 0i32
                    }
                } else if XTsiz >= 1024u32 && !(1i32..=4i32).contains(&NL) {
                    event_msg!(p_manager, EVT_WARNING,
                                "IMF 4K_R profile requires 1 <= NL <= 4 for XTsiz in [1024,2048[:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n",
                                NL);
                    ret = 0i32
                }
            }
            2304 => {
                if XTsiz >= 8192u32 {
                    if !(1i32..=7i32).contains(&NL) {
                        event_msg!(p_manager, EVT_WARNING,
                                  "IMF 4K_R profile requires 1 <= NL <= 7 for XTsiz >= 8192:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n",
                                  NL);
                        ret = 0i32
                    }
                } else if XTsiz >= 4096u32 {
                    if !(1i32..=6i32).contains(&NL) {
                        event_msg!(p_manager, EVT_WARNING,
                                  "IMF 4K_R profile requires 1 <= NL <= 6 for XTsiz in [4096,8192[:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n",
                                  NL);
                        ret = 0i32
                    }
                } else if XTsiz >= 2048u32 {
                    if !(1i32..=5i32).contains(&NL) {
                        event_msg!(p_manager, EVT_WARNING,
                                  "IMF 4K_R profile requires 1 <= NL <= 5 for XTsiz in [2048,4096[:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n",
                                  NL);
                        ret = 0i32
                    }
                } else if XTsiz >= 1024u32 && !(1i32..=4i32).contains(&NL) {
                    event_msg!(p_manager, EVT_WARNING,
                                "IMF 4K_R profile requires 1 <= NL <= 4 for XTsiz in [1024,2048[:\n-> Number of decomposition levels is %d.\n-> Non-IMF codestream will be generated\n",
                                NL);
                    ret = 0i32
                }
            }
            _ => {}
        }
        if parameters.numresolution == 1i32 {
            if parameters.res_spec != 1i32
                || parameters.prcw_init[0_usize] != 128i32
                || parameters.prch_init[0_usize] != 128i32
            {
                event_msg!(p_manager, EVT_WARNING,
                          "IMF profiles require PPx = PPy = 7 for NLLL band, else 8.\n-> Supplied values are different from that.\n-> Non-IMF codestream will be generated\n");
                ret = 0i32
            }
        } else {
            let mut i_0: core::ffi::c_int = 0;
            i_0 = 0i32;
            while i_0 < parameters.res_spec {
                if parameters.prcw_init[i_0 as usize] != 256i32
                    || parameters.prch_init[i_0 as usize] != 256i32
                {
                    event_msg!(p_manager, EVT_WARNING,
                              "IMF profiles require PPx = PPy = 7 for NLLL band, else 8.\n-> Supplied values are different from that.\n-> Non-IMF codestream will be generated\n");
                    ret = 0i32
                }
                i_0 += 1
            }
        }
        ret
    }
}

pub(super) fn opj_j2k_encoding_validation(
    mut p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_is_valid = 1i32;
    /* preconditions */

    /* STATE checking */
    /* make sure the state is at 0 (decoder field only exists on the decode side) */
    let state_ok = match &p_j2k.m_specific_param {
        J2kSpecificParam::Decoder(d) => d.m_state == J2KState::NONE,
        J2kSpecificParam::Encoder(_) => true,
    };
    l_is_valid &= state_ok as core::ffi::c_int;
    /* ISO 15444-1:2004 states between 1 & 33 (0 -> 32) */
    /* 33 (32) would always fail the check below (if a cast to 64bits was done) */
    /* FIXME Shall we change OPJ_J2K_MAXRLVLS to 32 ? */
    if p_j2k.m_cp.tcps[0].tccps[0].numresolutions <= 0u32
        || p_j2k.m_cp.tcps[0].tccps[0].numresolutions > 32u32
    {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Number of resolutions is too high in comparison to the size of tiles\n",
        );
        return 0i32;
    }
    if p_j2k.m_cp.tdx
        < ((1i32)
            << p_j2k.m_cp.tcps[0].tccps[0]
                .numresolutions
                .wrapping_sub(1u32)) as OPJ_UINT32
    {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Number of resolutions is too high in comparison to the size of tiles\n",
        );
        return 0i32;
    }
    if p_j2k.m_cp.tdy
        < ((1i32)
            << p_j2k.m_cp.tcps[0].tccps[0]
                .numresolutions
                .wrapping_sub(1u32)) as OPJ_UINT32
    {
        event_msg!(
            p_manager,
            EVT_ERROR,
            "Number of resolutions is too high in comparison to the size of tiles\n",
        );
        return 0i32;
    }
    /* PARAMETER VALIDATION */
    l_is_valid
}

pub(super) fn opj_j2k_pre_write_tile(
    mut p_j2k: &mut opj_j2k,
    mut p_tile_index: OPJ_UINT32,
    mut _p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    if p_tile_index != p_j2k.m_current_tile_number {
        event_msg!(p_manager, EVT_ERROR, "The given tile index does not match.",);
        return 0i32;
    }
    event_msg!(
        p_manager,
        EVT_INFO,
        "tile number %d / %d\n",
        p_j2k.m_current_tile_number.wrapping_add(1u32),
        p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th),
    );
    p_j2k.encoder().m_current_tile_part_number = 0 as OPJ_UINT32;
    p_j2k.m_tcd.cur_totnum_tp = p_j2k.m_cp.tcps[p_tile_index as usize].m_nb_tile_parts;
    p_j2k.encoder().m_current_poc_tile_part_number = 0 as OPJ_UINT32;
    /* initialisation before tile encoding  */
    if opj_tcd_init_encode_tile(&mut p_j2k.m_tcd, p_j2k.m_current_tile_number, p_manager) == 0 {
        return 0i32;
    } /* (/8) */
    1i32 /* (%8) */
}

pub(super) fn opj_j2k_get_tile_data(mut p_tcd: &mut opj_tcd, mut p_data: &mut [u8]) {
    unsafe {
        let mut l_image = (*p_tcd).image;
        let numcomps = (*p_tcd.image).numcomps as usize;
        let mut l_tilec = std::slice::from_raw_parts(p_tcd.tcd_image.tiles.comps, numcomps);
        let mut l_img_comp = std::slice::from_raw_parts((*l_image).comps, numcomps);
        for (l_tilec, l_img_comp) in l_tilec.iter().zip(l_img_comp.iter()) {
            let mut l_size_comp: OPJ_UINT32 = 0;
            let mut l_width: OPJ_UINT32 = 0;
            let mut l_height: OPJ_UINT32 = 0;
            let mut l_offset_x: OPJ_UINT32 = 0;
            let mut l_offset_y: OPJ_UINT32 = 0;
            let mut l_image_width: OPJ_UINT32 = 0;
            let mut l_stride: OPJ_UINT32 = 0;
            let mut l_tile_offset: OPJ_UINT32 = 0;
            opj_get_tile_dimensions(
                &mut *l_image,
                l_tilec,
                l_img_comp,
                &mut l_size_comp,
                &mut l_width,
                &mut l_height,
                &mut l_offset_x,
                &mut l_offset_y,
                &mut l_image_width,
                &mut l_stride,
                &mut l_tile_offset,
            );
            let l_img_data = (*l_img_comp).data();
            let mut l_src: &[i32] = match l_img_data {
                Some(data) => &data[l_tile_offset as usize..],
                None => &[],
            };
            let l_height = l_height as usize;
            let l_width = l_width as usize;
            let l_stride = l_stride as usize;
            let l_nb_elem = l_height * l_width;
            l_src = &l_src[..l_nb_elem + (l_height * l_stride)];
            match l_size_comp {
                1 => {
                    let (dest, remain) = p_data.split_at_mut(l_nb_elem);
                    p_data = remain;
                    if l_img_comp.sgnd != 0 {
                        for (src, dest) in l_src
                            .chunks_exact(l_width + l_stride)
                            .zip(dest.chunks_exact_mut(l_width))
                        {
                            let src = &src[0..l_width];
                            for (src, dest) in src.iter().zip(dest.iter_mut()) {
                                *dest = *src as i8 as u8;
                            }
                        }
                    } else {
                        for (src, dest) in l_src
                            .chunks_exact(l_width + l_stride)
                            .zip(dest.chunks_exact_mut(l_width))
                        {
                            let src = &src[0..l_width];
                            for (src, dest) in src.iter().zip(dest.iter_mut()) {
                                *dest = (*src & 0xffi32) as u8;
                            }
                        }
                    }
                }
                2 => {
                    let (dest, remain) = p_data.split_at_mut(l_nb_elem as usize * 2);
                    p_data = remain;
                    if l_img_comp.sgnd != 0 {
                        for (src, dest) in l_src
                            .chunks_exact(l_width + l_stride)
                            .zip(dest.chunks_exact_mut(l_width * 2))
                        {
                            let src = &src[0..l_width];
                            for (src, dest) in src.iter().zip(dest.chunks_exact_mut(2)) {
                                let val = *src as i16;
                                dest.copy_from_slice(&val.to_ne_bytes());
                            }
                        }
                    } else {
                        for (src, dest) in l_src
                            .chunks_exact(l_width + l_stride)
                            .zip(dest.chunks_exact_mut(l_width * 2))
                        {
                            let src = &src[0..l_width];
                            for (src, dest) in src.iter().zip(dest.chunks_exact_mut(2)) {
                                let val = (*src & 0xffffi32) as i16;
                                dest.copy_from_slice(&val.to_ne_bytes());
                            }
                        }
                    }
                }
                4 => {
                    let (dest, remain) = p_data.split_at_mut(l_nb_elem as usize * 4);
                    p_data = remain;
                    for (src, dest) in l_src
                        .chunks_exact(l_width + l_stride)
                        .zip(dest.chunks_exact_mut(l_width * 4))
                    {
                        let src = &src[0..l_width];
                        for (src, dest) in src.iter().zip(dest.chunks_exact_mut(4)) {
                            dest.copy_from_slice(&src.to_ne_bytes());
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

pub(super) fn opj_j2k_post_write_tile(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_nb_bytes_written: OPJ_UINT32 = 0;
        let mut l_current_data = std::ptr::null_mut::<OPJ_BYTE>();
        let mut l_tile_size = 0 as OPJ_UINT32;
        let mut l_available_data: OPJ_UINT32 = 0;
        /* preconditions */
        assert!(!p_j2k.encoder().m_encoded_tile_data.is_empty());
        l_tile_size = p_j2k.encoder().m_encoded_tile_size;
        l_available_data = l_tile_size;
        l_current_data = p_j2k.encoder().m_encoded_tile_data.as_mut_ptr();
        l_nb_bytes_written = 0 as OPJ_UINT32;
        if opj_j2k_write_first_tile_part(
            p_j2k,
            l_current_data,
            &mut l_nb_bytes_written,
            l_available_data,
            p_stream,
            p_manager,
        ) == 0
        {
            return 0i32;
        }
        l_current_data = l_current_data.offset(l_nb_bytes_written as isize);
        l_available_data =
            (l_available_data as core::ffi::c_uint).wrapping_sub(l_nb_bytes_written) as OPJ_UINT32;
        l_nb_bytes_written = 0 as OPJ_UINT32;
        if opj_j2k_write_all_tile_parts(
            p_j2k,
            l_current_data,
            &mut l_nb_bytes_written,
            l_available_data,
            p_stream,
            p_manager,
        ) == 0
        {
            return 0i32;
        }
        l_available_data =
            (l_available_data as core::ffi::c_uint).wrapping_sub(l_nb_bytes_written) as OPJ_UINT32;
        l_nb_bytes_written = l_tile_size.wrapping_sub(l_available_data);
        if opj_stream_write_data(
            p_stream,
            p_j2k.encoder().m_encoded_tile_data.as_ptr(),
            l_nb_bytes_written as OPJ_SIZE_T,
            p_manager,
        ) != l_nb_bytes_written as usize
        {
            return 0i32;
        }
        p_j2k.m_current_tile_number = p_j2k.m_current_tile_number.wrapping_add(1);
        1i32
    }
}

pub(super) fn opj_j2k_setup_end_compress(
    p_j2k: &mut opj_j2k,
    list: &mut opj_j2k_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* DEVELOPER CORNER, insert your custom procedures */
    list.add(opj_j2k_write_eoc);
    if p_j2k.encoder().m_TLM != 0 {
        list.add(opj_j2k_write_updated_tlm);
    }
    list.add(opj_j2k_write_epc);
    list.add(opj_j2k_end_encoding);
    list.add(opj_j2k_destroy_header_memory);
    1i32
}

pub(super) fn opj_j2k_setup_encoding_validation(
    _p_j2k: &mut opj_j2k,
    list: &mut opj_j2k_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(opj_j2k_build_encoder);
    list.add(opj_j2k_encoding_validation);
    /* DEVELOPER CORNER, add your custom validation procedure */
    list.add(opj_j2k_mct_validation);
    1i32
}

pub(super) fn opj_j2k_setup_header_writing(
    p_j2k: &mut opj_j2k,
    list: &mut opj_j2k_proc_list_t,
    _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.add(opj_j2k_init_info);
    list.add(opj_j2k_write_soc);
    list.add(opj_j2k_write_siz);
    list.add(opj_j2k_write_cod);
    list.add(opj_j2k_write_qcd);
    list.add(opj_j2k_write_all_coc);
    list.add(opj_j2k_write_all_qcc);
    if p_j2k.encoder().m_TLM != 0 {
        list.add(opj_j2k_write_tlm);
        if p_j2k.m_cp.rsiz as core::ffi::c_int == 0x4i32 {
            list.add(opj_j2k_write_poc);
        }
    }
    list.add(opj_j2k_write_regions);
    if p_j2k.m_cp.comment.is_some() {
        list.add(opj_j2k_write_com);
    }
    /* DEVELOPER CORNER, insert your custom procedures */
    if p_j2k.m_cp.rsiz as core::ffi::c_int & (0x8000i32 | 0x100i32) == 0x8000i32 | 0x100i32 {
        list.add(opj_j2k_write_mct_data_group);
    }
    /* End of Developer Corner */
    if p_j2k.cstr_index.is_some() {
        list.add(opj_j2k_get_end_header);
    }
    list.add(opj_j2k_create_tcd);
    list.add(opj_j2k_update_rates);
    1i32
}

pub(super) fn opj_j2k_write_first_tile_part(
    mut p_j2k: &mut opj_j2k,
    mut p_data: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut total_data_size: OPJ_UINT32,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_nb_bytes_written = 0 as OPJ_UINT32;
        let mut l_current_nb_bytes_written: OPJ_UINT32 = 0;
        let mut l_begin_data = std::ptr::null_mut::<OPJ_BYTE>();
        let mut l_cp = std::ptr::null_mut::<opj_cp_t>();
        l_cp = &mut p_j2k.m_cp;
        p_j2k.m_tcd.cur_pino = 0 as OPJ_UINT32;
        /*Get number of tile parts*/
        p_j2k.encoder().m_current_poc_tile_part_number = 0 as OPJ_UINT32;
        /* INDEX >> */
        /* << INDEX */
        l_current_nb_bytes_written = 0 as OPJ_UINT32;
        l_begin_data = p_data;
        if opj_j2k_write_sot(
            p_j2k,
            p_data,
            total_data_size,
            &mut l_current_nb_bytes_written,
            p_stream,
            p_manager,
        ) == 0
        {
            return 0i32;
        }
        l_nb_bytes_written = (l_nb_bytes_written as core::ffi::c_uint)
            .wrapping_add(l_current_nb_bytes_written) as OPJ_UINT32;
        p_data = p_data.offset(l_current_nb_bytes_written as isize);
        total_data_size = (total_data_size as core::ffi::c_uint)
            .wrapping_sub(l_current_nb_bytes_written) as OPJ_UINT32;
        if !((*l_cp).rsiz as core::ffi::c_int >= 0x3i32
            && (*l_cp).rsiz as core::ffi::c_int <= 0x6i32)
            && (&(*l_cp).tcps)[p_j2k.m_current_tile_number as usize].POC
        {
            l_current_nb_bytes_written = 0 as OPJ_UINT32;
            opj_j2k_write_poc_in_memory(p_j2k, p_data, &mut l_current_nb_bytes_written, p_manager);
            l_nb_bytes_written = (l_nb_bytes_written as core::ffi::c_uint)
                .wrapping_add(l_current_nb_bytes_written)
                as OPJ_UINT32 as OPJ_UINT32;
            p_data = p_data.offset(l_current_nb_bytes_written as isize);
            total_data_size = (total_data_size as core::ffi::c_uint)
                .wrapping_sub(l_current_nb_bytes_written)
                as OPJ_UINT32
        }
        l_current_nb_bytes_written = 0 as OPJ_UINT32;
        if opj_j2k_write_sod(
            p_j2k,
            p_data,
            &mut l_current_nb_bytes_written,
            total_data_size,
            p_stream,
            p_manager,
        ) == 0
        {
            return 0i32;
        }
        l_nb_bytes_written = (l_nb_bytes_written as core::ffi::c_uint)
            .wrapping_add(l_current_nb_bytes_written) as OPJ_UINT32;
        *p_data_written = l_nb_bytes_written;
        /* Writing Psot in SOT marker */
        opj_write_bytes(l_begin_data.offset(6), l_nb_bytes_written, 4 as OPJ_UINT32); /* PSOT */
        if p_j2k.encoder().m_TLM != 0 {
            opj_j2k_update_tlm(p_j2k, l_nb_bytes_written);
        }
        1i32
    }
}

pub(super) fn opj_j2k_write_all_tile_parts(
    mut p_j2k: &mut opj_j2k,
    mut p_data: *mut OPJ_BYTE,
    mut p_data_written: *mut OPJ_UINT32,
    mut total_data_size: OPJ_UINT32,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut tilepartno = 0 as OPJ_UINT32;
        let mut l_nb_bytes_written = 0 as OPJ_UINT32;
        let mut l_current_nb_bytes_written: OPJ_UINT32 = 0;
        let mut l_part_tile_size: OPJ_UINT32 = 0;
        let mut tot_num_tp: OPJ_UINT32 = 0;
        let mut pino: OPJ_UINT32 = 0;
        let mut l_begin_data = std::ptr::null_mut::<OPJ_BYTE>();
        let mut l_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_cp = std::ptr::null_mut::<opj_cp_t>();
        l_cp = &mut p_j2k.m_cp;
        l_tcp = &mut (&mut (*l_cp).tcps)[p_j2k.m_current_tile_number as usize] as *mut opj_tcp_t;
        /*Get number of tile parts*/
        tot_num_tp = opj_j2k_get_num_tp(l_cp, 0 as OPJ_UINT32, p_j2k.m_current_tile_number);
        /* start writing remaining tile parts */
        p_j2k.encoder().m_current_tile_part_number =
            p_j2k.encoder().m_current_tile_part_number.wrapping_add(1);
        tilepartno = 1 as OPJ_UINT32;
        while tilepartno < tot_num_tp {
            p_j2k.encoder().m_current_poc_tile_part_number = tilepartno;
            l_current_nb_bytes_written = 0 as OPJ_UINT32;
            l_part_tile_size = 0 as OPJ_UINT32;
            l_begin_data = p_data;
            if opj_j2k_write_sot(
                p_j2k,
                p_data,
                total_data_size,
                &mut l_current_nb_bytes_written,
                p_stream,
                p_manager,
            ) == 0
            {
                return 0i32;
            }
            l_nb_bytes_written = (l_nb_bytes_written as core::ffi::c_uint)
                .wrapping_add(l_current_nb_bytes_written)
                as OPJ_UINT32 as OPJ_UINT32;
            p_data = p_data.offset(l_current_nb_bytes_written as isize);
            total_data_size = (total_data_size as core::ffi::c_uint)
                .wrapping_sub(l_current_nb_bytes_written)
                as OPJ_UINT32;
            l_part_tile_size = (l_part_tile_size as core::ffi::c_uint)
                .wrapping_add(l_current_nb_bytes_written)
                as OPJ_UINT32;
            l_current_nb_bytes_written = 0 as OPJ_UINT32;
            if opj_j2k_write_sod(
                p_j2k,
                p_data,
                &mut l_current_nb_bytes_written,
                total_data_size,
                p_stream,
                p_manager,
            ) == 0
            {
                return 0i32;
            }
            p_data = p_data.offset(l_current_nb_bytes_written as isize);
            l_nb_bytes_written = (l_nb_bytes_written as core::ffi::c_uint)
                .wrapping_add(l_current_nb_bytes_written)
                as OPJ_UINT32 as OPJ_UINT32;
            total_data_size = (total_data_size as core::ffi::c_uint)
                .wrapping_sub(l_current_nb_bytes_written)
                as OPJ_UINT32;
            l_part_tile_size = (l_part_tile_size as core::ffi::c_uint)
                .wrapping_add(l_current_nb_bytes_written)
                as OPJ_UINT32;
            /* Writing Psot in SOT marker */
            opj_write_bytes(l_begin_data.offset(6), l_part_tile_size, 4 as OPJ_UINT32); /* PSOT */
            if p_j2k.encoder().m_TLM != 0 {
                opj_j2k_update_tlm(p_j2k, l_part_tile_size);
            }
            p_j2k.encoder().m_current_tile_part_number =
                p_j2k.encoder().m_current_tile_part_number.wrapping_add(1);
            tilepartno += 1;
        }
        pino = 1 as OPJ_UINT32;
        while pino <= (*l_tcp).numpocs {
            p_j2k.m_tcd.cur_pino = pino;
            /*Get number of tile parts*/
            tot_num_tp = opj_j2k_get_num_tp(l_cp, pino, p_j2k.m_current_tile_number);
            tilepartno = 0 as OPJ_UINT32;
            while tilepartno < tot_num_tp {
                p_j2k.encoder().m_current_poc_tile_part_number = tilepartno;
                l_current_nb_bytes_written = 0 as OPJ_UINT32;
                l_part_tile_size = 0 as OPJ_UINT32;
                l_begin_data = p_data;
                if opj_j2k_write_sot(
                    p_j2k,
                    p_data,
                    total_data_size,
                    &mut l_current_nb_bytes_written,
                    p_stream,
                    p_manager,
                ) == 0
                {
                    return 0i32;
                }
                l_nb_bytes_written = (l_nb_bytes_written as core::ffi::c_uint)
                    .wrapping_add(l_current_nb_bytes_written)
                    as OPJ_UINT32 as OPJ_UINT32;
                p_data = p_data.offset(l_current_nb_bytes_written as isize);
                total_data_size = (total_data_size as core::ffi::c_uint)
                    .wrapping_sub(l_current_nb_bytes_written)
                    as OPJ_UINT32;
                l_part_tile_size = (l_part_tile_size as core::ffi::c_uint)
                    .wrapping_add(l_current_nb_bytes_written)
                    as OPJ_UINT32;
                l_current_nb_bytes_written = 0 as OPJ_UINT32;
                if opj_j2k_write_sod(
                    p_j2k,
                    p_data,
                    &mut l_current_nb_bytes_written,
                    total_data_size,
                    p_stream,
                    p_manager,
                ) == 0
                {
                    return 0i32;
                }
                l_nb_bytes_written = (l_nb_bytes_written as core::ffi::c_uint)
                    .wrapping_add(l_current_nb_bytes_written)
                    as OPJ_UINT32 as OPJ_UINT32;
                p_data = p_data.offset(l_current_nb_bytes_written as isize);
                total_data_size = (total_data_size as core::ffi::c_uint)
                    .wrapping_sub(l_current_nb_bytes_written)
                    as OPJ_UINT32;
                l_part_tile_size = (l_part_tile_size as core::ffi::c_uint)
                    .wrapping_add(l_current_nb_bytes_written)
                    as OPJ_UINT32;
                /* Writing Psot in SOT marker */
                opj_write_bytes(l_begin_data.offset(6), l_part_tile_size, 4 as OPJ_UINT32); /* PSOT */
                if p_j2k.encoder().m_TLM != 0 {
                    opj_j2k_update_tlm(p_j2k, l_part_tile_size);
                }
                p_j2k.encoder().m_current_tile_part_number =
                    p_j2k.encoder().m_current_tile_part_number.wrapping_add(1);
                tilepartno += 1;
            }
            pino += 1;
        }
        *p_data_written = l_nb_bytes_written;
        1i32
    }
}

pub(super) fn opj_j2k_write_updated_tlm(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut l_tlm_size: OPJ_UINT32 = 0;
    let mut l_tlm_position: OPJ_OFF_T = 0;
    let mut l_current_position: OPJ_OFF_T = 0;
    let mut size_per_tile_part: OPJ_UINT32 = 0;
    /* preconditions */

    size_per_tile_part = if p_j2k.encoder().m_Ttlmi_is_byte != 0 {
        5i32
    } else {
        6i32
    } as OPJ_UINT32;
    l_tlm_size = size_per_tile_part.wrapping_mul(p_j2k.encoder().m_total_tile_parts);
    l_tlm_position = 6i64 + p_j2k.encoder().m_tlm_start;
    l_current_position = opj_stream_tell(p_stream);
    if opj_stream_seek(p_stream, l_tlm_position, p_manager) == 0 {
        return 0i32;
    }
    if opj_stream_write_data(
        p_stream,
        p_j2k.encoder().m_tlm_sot_offsets_buffer.as_ptr(),
        l_tlm_size as OPJ_SIZE_T,
        p_manager,
    ) != l_tlm_size as usize
    {
        return 0i32;
    }
    if opj_stream_seek(p_stream, l_current_position, p_manager) == 0 {
        return 0i32;
    }
    1i32
}

pub(super) fn opj_j2k_end_encoding(
    mut p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* preconditions */
    p_j2k.encoder().m_tlm_sot_offsets_buffer.clear();
    p_j2k.encoder().m_tlm_sot_offsets_current = 0;
    p_j2k.encoder().m_encoded_tile_data.clear();
    p_j2k.encoder().m_encoded_tile_size = 0 as OPJ_UINT32;
    1i32
}

pub(super) fn opj_j2k_destroy_header_memory(
    mut p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* preconditions */

    p_j2k.encoder().m_header_tile_data.clear();
    p_j2k.encoder().m_header_tile_data_size = 0 as OPJ_UINT32;
    1i32
}

pub(super) fn opj_j2k_init_info(
    mut p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* preconditions */

    unsafe {
        /* TODO mergeV2: check this part which use cstr_info */
        // SAFETY: disjoint borrow — m_cp, m_specific_param, and m_private_image are independent fields.
        let priv_img = p_j2k.m_private_image.as_deref_mut().unwrap() as *mut opj_image;
        opj_j2k_calculate_tp(
            &mut p_j2k.m_cp,
            &mut p_j2k.encoder().m_total_tile_parts,
            &mut *priv_img,
            p_manager,
        )
    }
}

pub(super) fn opj_j2k_create_tcd(
    mut p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    /* preconditions */

    let l_image = p_j2k.private_image_ptr();
    if opj_tcd_init(&mut p_j2k.m_tcd, l_image, &mut p_j2k.m_cp) == 0 {
        return 0i32;
    }
    1i32
}
