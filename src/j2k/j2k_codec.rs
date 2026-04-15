use super::*;

/* ----------------------------------------------------------------------- */
/* J2K / JPT decoder interface                                             */
/* ----------------------------------------------------------------------- */
pub(crate) fn opj_j2k_setup_decoder(mut j2k: &mut opj_j2k, mut parameters: &mut opj_dparameters_t) {
    j2k.m_cp.m_specific_param.dec_mut().m_layer = parameters.cp_layer;
    j2k.m_cp.m_specific_param.dec_mut().m_reduce = parameters.cp_reduce;
    j2k.dump_state = parameters.flags & 0x2u32
}

pub(crate) fn opj_j2k_decoder_set_strict_mode(mut j2k: &mut opj_j2k, mut strict: OPJ_BOOL) {
    j2k.m_cp.strict = strict
}

pub(crate) fn opj_j2k_set_threads(
    mut _j2k: &mut opj_j2k,
    mut _num_threads: OPJ_UINT32,
) -> OPJ_BOOL {
    0i32
}

/* ----------------------------------------------------------------------- */
/* J2K encoder interface                                                       */
/* ----------------------------------------------------------------------- */
pub(crate) fn opj_j2k_create_compress() -> Option<opj_j2k> {
    let mut l_j2k = opj_j2k::new(0);
    l_j2k.m_cp.m_specific_param = CpSpecificParam::Encoder(opj_encoding_param::default());
    {
        let enc = l_j2k.encoder();
        enc.m_header_tile_data.resize(1000usize, 0);
        if enc.m_header_tile_data.is_empty() {
            return None;
        }
        enc.m_header_tile_data_size = 1000 as OPJ_UINT32;
    }
    Some(l_j2k)
}

/* Table A.53 from JPEG2000 standard */
pub(super) static mut tabMaxSubLevelFromMainLevel: [OPJ_UINT16; 12] = [
    15 as OPJ_UINT16,
    1 as OPJ_UINT16,
    1 as OPJ_UINT16,
    1 as OPJ_UINT16,
    2 as OPJ_UINT16,
    3 as OPJ_UINT16,
    4 as OPJ_UINT16,
    5 as OPJ_UINT16,
    6 as OPJ_UINT16,
    7 as OPJ_UINT16,
    8 as OPJ_UINT16,
    9 as OPJ_UINT16,
];

pub(crate) fn opj_j2k_setup_encoder(
    mut p_j2k: &mut opj_j2k,
    mut parameters: &mut EncoderParameters,
    mut image: &mut opj_image,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut j: OPJ_UINT32 = 0;
        let mut tileno: OPJ_UINT32 = 0;
        let mut numpocs_tile: OPJ_UINT32 = 0;
        let mut cp = std::ptr::null_mut::<opj_cp_t>();
        let mut cblkw: OPJ_UINT32 = 0;
        let mut cblkh: OPJ_UINT32 = 0;
        if parameters.numresolution <= 0i32 || parameters.numresolution > 33i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Invalid number of resolutions : %d not in range [1,%d]\n",
                parameters.numresolution,
                33i32,
            );
            return 0i32;
        }
        if parameters.cblockw_init < 4i32 || parameters.cblockw_init > 1024i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Invalid value for cblockw_init: %d not a power of 2 in range [4,1024]\n",
                parameters.cblockw_init,
            );
            return 0i32;
        }
        if parameters.cblockh_init < 4i32 || parameters.cblockh_init > 1024i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Invalid value for cblockh_init: %d not a power of 2 not in range [4,1024]\n",
                parameters.cblockh_init,
            );
            return 0i32;
        }
        if parameters.cblockw_init * parameters.cblockh_init > 4096i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Invalid value for cblockw_init * cblockh_init: should be <= 4096\n",
            );
            return 0i32;
        }
        cblkw = opj_int_floorlog2(parameters.cblockw_init) as OPJ_UINT32;
        cblkh = opj_int_floorlog2(parameters.cblockh_init) as OPJ_UINT32;
        if parameters.cblockw_init != (1i32) << cblkw {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Invalid value for cblockw_init: %d not a power of 2 in range [4,1024]\n",
                parameters.cblockw_init,
            );
            return 0i32;
        }
        if parameters.cblockh_init != (1i32) << cblkh {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Invalid value for cblockw_init: %d not a power of 2 in range [4,1024]\n",
                parameters.cblockh_init,
            );
            return 0i32;
        }

        if parameters.cp_fixed_alloc != 0 {
            if parameters.cp_matrice.is_empty() {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "cp_fixed_alloc set, but cp_matrice missing\n"
                );
                return 0;
            }

            if parameters.tcp_numlayers > j2k::J2K_TCD_MATRIX_MAX_LAYER_COUNT {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "tcp_numlayers when cp_fixed_alloc set should not exceed %d\n",
                    j2k::J2K_TCD_MATRIX_MAX_LAYER_COUNT
                );
                return 0;
            }
            if parameters.numresolution > j2k::J2K_TCD_MATRIX_MAX_RESOLUTION_COUNT {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "numresolution when cp_fixed_alloc set should not exceed %d\n",
                    j2k::J2K_TCD_MATRIX_MAX_RESOLUTION_COUNT
                );
                return 0;
            }
        }

        p_j2k.encoder().m_nb_comps = image.numcomps;
        /* keep a link to cp so that we can destroy it later in j2k_destroy_compress */
        cp = &mut p_j2k.m_cp;
        /* set default values for cp */
        (*cp).tw = 1 as OPJ_UINT32;
        (*cp).th = 1 as OPJ_UINT32;
        /* FIXME ADE: to be removed once deprecated cp_cinema and cp_rsiz have been removed */
        if parameters.rsiz as core::ffi::c_int == 0i32 {
            /* consider deprecated fields only if RSIZ has not been set */
            let mut deprecated_used = 0i32;
            match parameters.cp_cinema as core::ffi::c_uint {
                1 => {
                    parameters.rsiz = 0x3 as OPJ_UINT16;
                    parameters.max_cs_size = 1302083i32;
                    parameters.max_comp_size = 1041666i32;
                    deprecated_used = 1i32
                }
                2 => {
                    parameters.rsiz = 0x3 as OPJ_UINT16;
                    parameters.max_cs_size = 651041i32;
                    parameters.max_comp_size = 520833i32;
                    deprecated_used = 1i32
                }
                3 => {
                    parameters.rsiz = 0x4 as OPJ_UINT16;
                    parameters.max_cs_size = 1302083i32;
                    parameters.max_comp_size = 1041666i32;
                    deprecated_used = 1i32
                }
                0 | _ => {}
            }
            match parameters.cp_rsiz as core::ffi::c_uint {
                3 => {
                    parameters.rsiz = 0x3 as OPJ_UINT16;
                    deprecated_used = 1i32
                }
                4 => {
                    parameters.rsiz = 0x4 as OPJ_UINT16;
                    deprecated_used = 1i32
                }
                33024 => {
                    parameters.rsiz = (0x8000i32 | 0x100i32) as OPJ_UINT16;
                    deprecated_used = 1i32
                }
                0 | _ => {}
            }
            if deprecated_used != 0 {
                event_msg!(p_manager, EVT_WARNING,
                          "Deprecated fields cp_cinema or cp_rsiz are used\nPlease consider using only the rsiz field\nSee openjpeg.h documentation for more details\n");
            }
        }
        /* If no explicit layers are provided, use lossless settings */
        if parameters.tcp_numlayers == 0i32 {
            parameters.tcp_numlayers = 1i32;
            parameters.cp_disto_alloc = 1i32;
            parameters.tcp_rates[0_usize] = 0 as core::ffi::c_float
        }
        if parameters.cp_disto_alloc != 0 {
            /* Emit warnings if tcp_rates are not decreasing */
            i = 1 as OPJ_UINT32;
            while i < parameters.tcp_numlayers as OPJ_UINT32 {
                let mut rate_i_corr = parameters.tcp_rates[i as usize];
                let mut rate_i_m_1_corr = parameters.tcp_rates[i.wrapping_sub(1u32) as usize];
                if rate_i_corr as core::ffi::c_double <= 1.0f64 {
                    rate_i_corr = 1.0f64 as OPJ_FLOAT32
                }
                if rate_i_m_1_corr as core::ffi::c_double <= 1.0f64 {
                    rate_i_m_1_corr = 1.0f64 as OPJ_FLOAT32
                }
                if rate_i_corr >= rate_i_m_1_corr {
                    if rate_i_corr != parameters.tcp_rates[i as usize]
                        && rate_i_m_1_corr != parameters.tcp_rates[i.wrapping_sub(1u32) as usize]
                    {
                        event_msg!(p_manager, EVT_WARNING,
                                  "tcp_rates[%d]=%f (corrected as %f) should be strictly lesser than tcp_rates[%d]=%f (corrected as %f)\n", i,
                                  parameters.tcp_rates[i as usize] as
                                      core::ffi::c_double,
                                  rate_i_corr as core::ffi::c_double,
                                  i.wrapping_sub(1i32 as
                                                     core::ffi::c_uint),
                                  parameters.tcp_rates[i.wrapping_sub(1 as
                                                                             core::ffi::c_int
                                                                             as
                                                                             core::ffi::c_uint)
                                                              as usize] as
                                      core::ffi::c_double,
                                  rate_i_m_1_corr as core::ffi::c_double);
                    } else if rate_i_corr != parameters.tcp_rates[i as usize] {
                        event_msg!(
            p_manager,
            EVT_WARNING,
            "tcp_rates[%d]=%f (corrected as %f) should be strictly lesser than tcp_rates[%d]=%f\n",
            i,
            parameters.tcp_rates[i as usize] as core::ffi::c_double,
            rate_i_corr as core::ffi::c_double,
            i.wrapping_sub(1i32 as core::ffi::c_uint),
            parameters.tcp_rates
              [i.wrapping_sub(1 as core::ffi::c_int as core::ffi::c_uint) as usize]
              as core::ffi::c_double
          );
                    } else if rate_i_m_1_corr != parameters.tcp_rates[i.wrapping_sub(1u32) as usize]
                    {
                        event_msg!(
            p_manager,
            EVT_WARNING,
            "tcp_rates[%d]=%f should be strictly lesser than tcp_rates[%d]=%f (corrected as %f)\n",
            i,
            parameters.tcp_rates[i as usize] as core::ffi::c_double,
            i.wrapping_sub(1i32 as core::ffi::c_uint),
            parameters.tcp_rates
              [i.wrapping_sub(1 as core::ffi::c_int as core::ffi::c_uint) as usize]
              as core::ffi::c_double,
            rate_i_m_1_corr as core::ffi::c_double
          );
                    } else {
                        event_msg!(
                            p_manager,
                            EVT_WARNING,
                            "tcp_rates[%d]=%f should be strictly lesser than tcp_rates[%d]=%f\n",
                            i,
                            parameters.tcp_rates[i as usize] as core::ffi::c_double,
                            i.wrapping_sub(1u32),
                            parameters.tcp_rates[i.wrapping_sub(1u32) as usize]
                                as core::ffi::c_double,
                        );
                    }
                }
                i += 1;
            }
        } else if parameters.cp_fixed_quality != 0 {
            /* Emit warnings if tcp_distoratio are not increasing */
            i = 1 as OPJ_UINT32;
            while i < parameters.tcp_numlayers as OPJ_UINT32 {
                if parameters.tcp_distoratio[i as usize]
                    < parameters.tcp_distoratio[i.wrapping_sub(1u32) as usize]
                    && !(i == (parameters.tcp_numlayers as OPJ_UINT32).wrapping_sub(1u32)
                        && parameters.tcp_distoratio[i as usize] == 0 as core::ffi::c_float)
                {
                    event_msg!(
            p_manager,
            EVT_WARNING,
            "tcp_distoratio[%d]=%f should be strictly greater than tcp_distoratio[%d]=%f\n",
            i,
            parameters.tcp_distoratio[i as usize] as core::ffi::c_double,
            i.wrapping_sub(1u32),
            parameters.tcp_distoratio[i.wrapping_sub(1u32) as usize] as core::ffi::c_double,
          );
                }
                i += 1;
            }
        }
        /* see if max_codestream_size does limit input rate */
        if parameters.max_cs_size <= 0i32 {
            if parameters.tcp_rates[(parameters.tcp_numlayers - 1i32) as usize]
                > 0 as core::ffi::c_float
            {
                let mut temp_size: OPJ_FLOAT32 = 0.;
                temp_size = (image.numcomps as core::ffi::c_double
                    * (*image.comps.offset(0)).w as core::ffi::c_double
                    * (*image.comps.offset(0)).h as core::ffi::c_double
                    * (*image.comps.offset(0)).prec as core::ffi::c_double
                    / (parameters.tcp_rates[(parameters.tcp_numlayers - 1i32) as usize]
                        as core::ffi::c_double
                        * 8 as core::ffi::c_double
                        * (*image.comps.offset(0)).dx as core::ffi::c_double
                        * (*image.comps.offset(0)).dy as core::ffi::c_double))
                    as OPJ_FLOAT32;
                if temp_size > 2147483647 as core::ffi::c_float {
                    parameters.max_cs_size = 2147483647i32
                } else {
                    parameters.max_cs_size = (temp_size as f64).floor() as core::ffi::c_int
                }
            } else {
                parameters.max_cs_size = 0i32
            }
        } else {
            let mut temp_rate: OPJ_FLOAT32 = 0.;
            let mut cap = 0i32;
            if parameters.rsiz as core::ffi::c_int >= 0x400i32
                && parameters.rsiz as core::ffi::c_int <= 0x900i32 | 0x9bi32
                && parameters.max_cs_size > 0i32
                && parameters.tcp_numlayers == 1i32
                && parameters.tcp_rates[0_usize] == 0 as core::ffi::c_float
            {
                parameters.tcp_rates[0_usize] = image
                    .numcomps
                    .wrapping_mul((*image.comps.offset(0)).w)
                    .wrapping_mul((*image.comps.offset(0)).h)
                    .wrapping_mul((*image.comps.offset(0)).prec)
                    as OPJ_FLOAT32
                    / (parameters.max_cs_size as OPJ_UINT32)
                        .wrapping_mul(8u32)
                        .wrapping_mul((*image.comps.offset(0)).dx)
                        .wrapping_mul((*image.comps.offset(0)).dy)
                        as OPJ_FLOAT32
            }
            temp_rate = (image.numcomps as core::ffi::c_double
                * (*image.comps.offset(0)).w as core::ffi::c_double
                * (*image.comps.offset(0)).h as core::ffi::c_double
                * (*image.comps.offset(0)).prec as core::ffi::c_double
                / (parameters.max_cs_size as core::ffi::c_double
                    * 8 as core::ffi::c_double
                    * (*image.comps.offset(0)).dx as core::ffi::c_double
                    * (*image.comps.offset(0)).dy as core::ffi::c_double))
                as OPJ_FLOAT32;
            i = 0 as OPJ_UINT32;
            while i < parameters.tcp_numlayers as OPJ_UINT32 {
                if parameters.tcp_rates[i as usize] < temp_rate {
                    parameters.tcp_rates[i as usize] = temp_rate;
                    cap = 1i32
                }
                i += 1;
            }
            if cap != 0 {
                event_msg!(p_manager, EVT_WARNING,
                          "The desired maximum codestream size has limited\nat least one of the desired quality layers\n");
            }
        }
        if parameters.rsiz as core::ffi::c_int >= 0x3i32
            && parameters.rsiz as core::ffi::c_int <= 0x6i32
            || parameters.rsiz as core::ffi::c_int >= 0x400i32
                && parameters.rsiz as core::ffi::c_int <= 0x900i32 | 0x9bi32
        {
            p_j2k.encoder().m_TLM = 1i32
        }
        /* Manage profiles and applications and set RSIZ */
        /* set cinema parameters if required */
        if parameters.rsiz as core::ffi::c_int >= 0x3i32
            && parameters.rsiz as core::ffi::c_int <= 0x6i32
        {
            if parameters.rsiz as core::ffi::c_int == 0x5i32
                || parameters.rsiz as core::ffi::c_int == 0x6i32
            {
                event_msg!(
                    p_manager,
                    EVT_WARNING,
                    "JPEG 2000 Scalable Digital Cinema profiles not yet supported\n",
                );
                parameters.rsiz = 0 as OPJ_UINT16
            } else {
                opj_j2k_set_cinema_parameters(parameters, image, p_manager);
                if opj_j2k_is_cinema_compliant(image, parameters.rsiz, p_manager) == 0 {
                    parameters.rsiz = 0 as OPJ_UINT16
                }
            }
        } else if parameters.rsiz as core::ffi::c_int == 0x7i32 {
            event_msg!(
                p_manager,
                EVT_WARNING,
                "JPEG 2000 Long Term Storage profile not yet supported\n",
            );
            parameters.rsiz = 0 as OPJ_UINT16
        } else if parameters.rsiz as core::ffi::c_int >= 0x100i32
            && parameters.rsiz as core::ffi::c_int <= 0x300i32 | 0xbi32
        {
            event_msg!(
                p_manager,
                EVT_WARNING,
                "JPEG 2000 Broadcast profiles not yet supported\n",
            );
            parameters.rsiz = 0 as OPJ_UINT16
        } else if parameters.rsiz as core::ffi::c_int >= 0x400i32
            && parameters.rsiz as core::ffi::c_int <= 0x900i32 | 0x9bi32
        {
            opj_j2k_set_imf_parameters(parameters, image, p_manager);
            if opj_j2k_is_imf_compliant(parameters, image, p_manager) == 0 {
                parameters.rsiz = 0 as OPJ_UINT16
            }
        } else if parameters.rsiz as core::ffi::c_int & 0x8000i32 != 0 {
            if parameters.rsiz as core::ffi::c_int == 0x8000i32 {
                event_msg!(p_manager, EVT_WARNING,
                          "JPEG 2000 Part-2 profile defined\nbut no Part-2 extension enabled.\nProfile set to NONE.\n");
                parameters.rsiz = 0 as OPJ_UINT16
            } else if parameters.rsiz as core::ffi::c_int != 0x8000i32 | 0x100i32 {
                event_msg!(
                    p_manager,
                    EVT_WARNING,
                    "Unsupported Part-2 extension enabled\nProfile set to NONE.\n",
                );
                parameters.rsiz = 0 as OPJ_UINT16
            }
        }
        /*
        copy user encoding parameters
        */
        (*cp).m_specific_param.enc_mut().m_max_comp_size = parameters.max_comp_size as OPJ_UINT32;
        (*cp).rsiz = parameters.rsiz;

        if parameters.cp_fixed_alloc != 0 {
            (*cp)
                .m_specific_param
                .enc_mut()
                .m_quality_layer_alloc_strategy =
                J2K_QUALITY_LAYER_ALLOCATION_STRATEGY::FIXED_LAYER;
        } else if parameters.cp_fixed_quality != 0 {
            (*cp)
                .m_specific_param
                .enc_mut()
                .m_quality_layer_alloc_strategy =
                J2K_QUALITY_LAYER_ALLOCATION_STRATEGY::FIXED_DISTORTION_RATIO;
        } else {
            (*cp)
                .m_specific_param
                .enc_mut()
                .m_quality_layer_alloc_strategy =
                J2K_QUALITY_LAYER_ALLOCATION_STRATEGY::RATE_DISTORTION_RATIO;
        }

        if parameters.cp_fixed_alloc != 0 {
            let n_elems = (parameters.tcp_numlayers as usize)
                .wrapping_mul(parameters.numresolution as usize)
                .wrapping_mul(3);
            if parameters.cp_matrice.len() != n_elems {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "cp_matrice length mismatch for fixed allocation\n",
                );
                return 0i32;
            }
            (*cp).m_specific_param.enc_mut().m_matrice = parameters.cp_matrice.clone();
        }
        /* tiles */
        (*cp).tdx = parameters.cp_tdx as OPJ_UINT32;
        (*cp).tdy = parameters.cp_tdy as OPJ_UINT32;
        /* tile offset */
        (*cp).tx0 = parameters.cp_tx0 as OPJ_UINT32;
        (*cp).ty0 = parameters.cp_ty0 as OPJ_UINT32;
        /* comment string (owned `CString` on `opj_cp`; COM marker uses bytes without trailing NUL) */
        if let Some(ref c) = parameters.cp_comment {
            (*cp).comment = Some(c.clone());
        } else {
            /* Create default comment for codestream */
            let comment = format!("Created by OpenJPEG version {}", OPJ_VERSION);
            (*cp).comment = Some(alloc::ffi::CString::new(comment).unwrap());
        }
        /*
        calculate other encoding parameters
        */
        if parameters.tile_size_on != 0 {
            if (*cp).tdx == 0u32 {
                event_msg!(p_manager, EVT_ERROR, "Invalid tile width\n",);
                return 0i32;
            }
            if (*cp).tdy == 0u32 {
                event_msg!(p_manager, EVT_ERROR, "Invalid tile height\n",);
                return 0i32;
            }
            (*cp).tw = opj_uint_ceildiv(image.x1 - ((*cp).tx0), (*cp).tdx);
            (*cp).th = opj_uint_ceildiv(image.y1 - ((*cp).ty0), (*cp).tdy);
            /* Check that the number of tiles is valid */
            if (*cp).tw > (65535u32).wrapping_div((*cp).th) {
                event_msg!(
          p_manager,
          EVT_ERROR,
          "Invalid number of tiles : %u x %u (maximum fixed by jpeg2000 norm is 65535 tiles)\n",
          (*cp).tw,
          (*cp).th,
        );
                return 0i32;
            }
        } else {
            (*cp).tdx = image.x1.wrapping_sub((*cp).tx0);
            (*cp).tdy = image.y1.wrapping_sub((*cp).ty0)
        }
        if parameters.tp_on != 0 {
            (*cp).m_specific_param.enc_mut().m_tp_flag = parameters.tp_flag as OPJ_BYTE;
            (*cp).m_specific_param.enc_mut().m_tp_on = true;
        }
        /* USE_JPWL */
        /* initialize the multiple tiles */
        /* ---------------------------- */
        {
            let n = (*cp).tw.wrapping_mul((*cp).th) as usize;
            (*cp).tcps = (0..n).map(|_| opj_tcp::default()).collect();
        }
        tileno = 0 as OPJ_UINT32;
        while tileno < (*cp).tw.wrapping_mul((*cp).th) {
            let mut tcp: *mut opj_tcp_t = &mut (&mut (*cp).tcps)[tileno as usize] as *mut opj_tcp_t;
            let fixed_distoratio = (*cp).m_specific_param.enc().m_quality_layer_alloc_strategy
                == J2K_QUALITY_LAYER_ALLOCATION_STRATEGY::FIXED_DISTORTION_RATIO;
            (*tcp).numlayers = parameters.tcp_numlayers as OPJ_UINT32;

            j = 0 as OPJ_UINT32;
            while j < (*tcp).numlayers {
                if (*cp).rsiz as core::ffi::c_int >= 0x3i32
                    && (*cp).rsiz as core::ffi::c_int <= 0x6i32
                    || (*cp).rsiz as core::ffi::c_int >= 0x400i32
                        && (*cp).rsiz as core::ffi::c_int <= 0x900i32 | 0x9bi32
                {
                    if fixed_distoratio {
                        (*tcp).distoratio[j as usize] = parameters.tcp_distoratio[j as usize]
                    }
                    (*tcp).rates[j as usize] = parameters.tcp_rates[j as usize]
                } else if fixed_distoratio {
                    /* add fixed_quality */
                    (*tcp).distoratio[j as usize] = parameters.tcp_distoratio[j as usize]
                } else {
                    (*tcp).rates[j as usize] = parameters.tcp_rates[j as usize]
                }
                if !fixed_distoratio && (*tcp).rates[j as usize] as core::ffi::c_double <= 1.0f64 {
                    (*tcp).rates[j as usize] = 0.0f64 as OPJ_FLOAT32
                    /* force lossless */
                }
                j += 1;
            }
            (*tcp).csty = parameters.csty as OPJ_UINT32;
            (*tcp).prg = parameters.prog_order;
            (*tcp).mct = parameters.tcp_mct as OPJ_UINT32;
            numpocs_tile = 0 as OPJ_UINT32;
            (*tcp).POC = false;
            if parameters.numpocs != 0 {
                /* initialisation of POC */
                i = 0 as OPJ_UINT32;
                while i < parameters.numpocs {
                    if tileno.wrapping_add(1u32) == parameters.POC[i as usize].tile {
                        let mut tcp_poc: *mut opj_poc_t =
                            &mut *(*tcp).pocs.as_mut_ptr().offset(numpocs_tile as isize)
                                as *mut opj_poc_t;
                        if parameters.POC[numpocs_tile as usize].compno0 >= image.numcomps {
                            event_msg!(p_manager, EVT_ERROR, "Invalid compno0 for POC %d\n", i,);
                            return 0i32;
                        }
                        (*tcp_poc).resno0 = parameters.POC[numpocs_tile as usize].resno0;
                        (*tcp_poc).compno0 = parameters.POC[numpocs_tile as usize].compno0;
                        (*tcp_poc).layno1 = parameters.POC[numpocs_tile as usize].layno1;
                        (*tcp_poc).resno1 = parameters.POC[numpocs_tile as usize].resno1;
                        (*tcp_poc).compno1 = opj_uint_min(
                            parameters.POC[numpocs_tile as usize].compno1,
                            image.numcomps,
                        );
                        (*tcp_poc).prg1 = parameters.POC[numpocs_tile as usize].prg1;
                        (*tcp_poc).tile = parameters.POC[numpocs_tile as usize].tile;
                        numpocs_tile += 1;
                    }
                    i += 1;
                }
                if numpocs_tile != 0 {
                    /* TODO MSD use the return value*/
                    opj_j2k_check_poc_val(
                        &parameters.POC[..],
                        tileno,
                        parameters.numpocs,
                        parameters.numresolution as OPJ_UINT32,
                        image.numcomps,
                        parameters.tcp_numlayers as OPJ_UINT32,
                        p_manager,
                    );
                    (*tcp).POC = true;
                    (*tcp).numpocs = numpocs_tile.wrapping_sub(1u32)
                }
            } else {
                (*tcp).numpocs = 0 as OPJ_UINT32
            }
            (*tcp).tccps = (0..image.numcomps as usize)
                .map(|_| opj_tccp::default())
                .collect();
            if let Some(ref mct) = parameters.mct_custom {
                let numcomps = image.numcomps;
                let lMctLen = numcomps * numcomps;
                if mct.matrix.len() != lMctLen as usize || mct.dc_shift.len() != numcomps as usize {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Invalid custom MCT matrix or DC shift size\n",
                    );
                    return 0i32;
                }
                let mut lTmpBufVec = mct.matrix.clone();
                let lTmpBuf = lTmpBufVec.as_mut_ptr();
                (*tcp).mct = 2 as OPJ_UINT32;
                (*tcp).m_mct_coding_matrix = mct.matrix.clone();
                if (*tcp).m_mct_coding_matrix.is_empty() {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Not enough memory to allocate encoder MCT coding matrix \n",
                    );
                    return 0i32;
                }
                (*tcp).m_mct_decoding_matrix = alloc::vec![0f32; lMctLen as usize];
                if (*tcp).m_mct_decoding_matrix.is_empty() {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Not enough memory to allocate encoder MCT decoding matrix \n",
                    );
                    return 0i32;
                }
                if !opj_matrix_inversion_f(
                    std::slice::from_raw_parts_mut(lTmpBuf as *mut f32, lMctLen as usize),
                    (*tcp).m_mct_decoding_matrix.as_mut_slice(),
                    numcomps as usize,
                ) {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Failed to inverse encoder MCT decoding matrix \n",
                    );
                    return 0i32;
                }
                (*tcp).mct_norms = alloc::vec![0f64; image.numcomps as usize];
                opj_calculate_norms(
                    (*tcp).mct_norms.as_mut_ptr(),
                    image.numcomps,
                    (*tcp).m_mct_decoding_matrix.as_mut_ptr(),
                );
                i = 0 as OPJ_UINT32;
                while i < image.numcomps {
                    let mut tccp: *mut opj_tccp_t =
                        &mut (&mut (*tcp).tccps)[i as usize] as *mut opj_tccp_t;
                    (*tccp).m_dc_level_shift = mct.dc_shift[i as usize];
                    i += 1;
                }
                if opj_j2k_setup_mct_encoding(tcp, image) == 0i32 {
                    /* free will be handled by opj_j2k_destroy */
                    event_msg!(p_manager, EVT_ERROR, "Failed to setup j2k mct encoding\n",);
                    return 0i32;
                }
            } else {
                if (*tcp).mct == 1u32 && image.numcomps >= 3u32 {
                    /* RGB->YCC MCT is enabled */
                    if (*image.comps.offset(0)).dx != (*image.comps.offset(1)).dx
                        || (*image.comps.offset(0)).dx != (*image.comps.offset(2)).dx
                        || (*image.comps.offset(0)).dy != (*image.comps.offset(1)).dy
                        || (*image.comps.offset(0)).dy != (*image.comps.offset(2)).dy
                    {
                        event_msg!(
              p_manager,
              EVT_WARNING,
              "Cannot perform MCT on components with different sizes. Disabling MCT.\n",
            ); /* 0 => one precinct || 1 => custom precinct  */
                        (*tcp).mct = 0 as OPJ_UINT32
                    }
                }
                i = 0 as OPJ_UINT32;
                while i < image.numcomps {
                    let mut tccp_0: *mut opj_tccp_t =
                        &mut (&mut (*tcp).tccps)[i as usize] as *mut opj_tccp_t;
                    let mut l_comp: *mut opj_image_comp_t =
                        &mut *image.comps.offset(i as isize) as *mut opj_image_comp_t;
                    if (*l_comp).sgnd == 0 {
                        (*tccp_0).m_dc_level_shift = (1i32) << (*l_comp).prec.wrapping_sub(1u32)
                    }
                    i += 1;
                }
            }
            i = 0 as OPJ_UINT32;
            while i < image.numcomps {
                let mut tccp_1: *mut opj_tccp_t =
                    &mut (&mut (*tcp).tccps)[i as usize] as *mut opj_tccp_t;
                (*tccp_1).csty = (parameters.csty & 0x1i32) as OPJ_UINT32;
                (*tccp_1).numresolutions = parameters.numresolution as OPJ_UINT32;
                (*tccp_1).cblkw = opj_int_floorlog2(parameters.cblockw_init) as OPJ_UINT32;
                (*tccp_1).cblkh = opj_int_floorlog2(parameters.cblockh_init) as OPJ_UINT32;
                (*tccp_1).cblksty = parameters.mode as OPJ_UINT32;
                (*tccp_1).qmfbid = if parameters.irreversible != 0 {
                    0i32
                } else {
                    1i32
                } as OPJ_UINT32;
                (*tccp_1).qntsty = if parameters.irreversible != 0 {
                    2i32
                } else {
                    0i32
                } as OPJ_UINT32;
                (*tccp_1).numgbits = 2 as OPJ_UINT32;
                if i as OPJ_INT32 == parameters.roi_compno {
                    (*tccp_1).roishift = parameters.roi_shift
                } else {
                    (*tccp_1).roishift = 0i32
                }
                if parameters.csty & 0x1i32 != 0 {
                    let mut p = 0i32;
                    let mut it_res: OPJ_INT32 = 0;
                    assert!((*tccp_1).numresolutions > 0u32);
                    it_res = (*tccp_1).numresolutions as OPJ_INT32 - 1i32;
                    while it_res >= 0i32 {
                        if p < parameters.res_spec {
                            if parameters.prcw_init[p as usize] < 1i32 {
                                (*tccp_1).prcw[it_res as usize] = 1 as OPJ_UINT32
                            } else {
                                (*tccp_1).prcw[it_res as usize] =
                                    opj_int_floorlog2(parameters.prcw_init[p as usize])
                                        as OPJ_UINT32
                            }
                            if parameters.prch_init[p as usize] < 1i32 {
                                (*tccp_1).prch[it_res as usize] = 1 as OPJ_UINT32
                            } else {
                                (*tccp_1).prch[it_res as usize] =
                                    opj_int_floorlog2(parameters.prch_init[p as usize])
                                        as OPJ_UINT32
                            }
                        } else {
                            let mut res_spec = parameters.res_spec;
                            let mut size_prcw = 0i32;
                            let mut size_prch = 0i32;
                            /*end for*/
                            assert!(res_spec > 0i32);
                            size_prcw = parameters.prcw_init[(res_spec - 1i32) as usize]
                                >> (p - (res_spec - 1i32));
                            size_prch = parameters.prch_init[(res_spec - 1i32) as usize]
                                >> (p - (res_spec - 1i32));
                            if size_prcw < 1i32 {
                                (*tccp_1).prcw[it_res as usize] = 1 as OPJ_UINT32
                            } else {
                                (*tccp_1).prcw[it_res as usize] =
                                    opj_int_floorlog2(size_prcw) as OPJ_UINT32
                            }
                            if size_prch < 1i32 {
                                (*tccp_1).prch[it_res as usize] = 1 as OPJ_UINT32
                            } else {
                                (*tccp_1).prch[it_res as usize] =
                                    opj_int_floorlog2(size_prch) as OPJ_UINT32
                            }
                        }
                        p += 1;
                        it_res -= 1
                        /*printf("\nsize precinct for level %d : %d,%d\n", it_res,tccp->prcw[it_res], tccp->prch[it_res]); */
                    }
                } else {
                    j = 0 as OPJ_UINT32;
                    while j < (*tccp_1).numresolutions {
                        (*tccp_1).prcw[j as usize] = 15 as OPJ_UINT32;
                        (*tccp_1).prch[j as usize] = 15 as OPJ_UINT32;
                        j += 1;
                    }
                }
                opj_dwt_calc_explicit_stepsizes(tccp_1, (*image.comps.offset(i as isize)).prec);
                i += 1;
            }
            tileno += 1;
        }
        parameters.mct_custom = None;
        1i32
    }
}
/* *
Add main header marker information
@param cstr_index    Codestream information structure
@param type         marker type
@param pos          byte offset of marker segment
@param len          length of marker segment
 */
pub(super) fn opj_j2k_add_mhmarker(
    p_j2k: &mut opj_j2k,
    mut marker: J2KMarker,
    mut pos: OPJ_OFF_T,
    mut len: OPJ_UINT32,
) -> OPJ_BOOL {
    let Some(owned) = p_j2k.cstr_index_owned_mut() else {
        return 0i32;
    };

    let need_len = owned.mh_markers.len().wrapping_add(1);
    if need_len > owned.mh_markers.capacity() {
        owned
            .mh_markers
            .reserve(100usize.max(need_len.saturating_sub(owned.mh_markers.capacity())));
    }
    // Keep the raw view in sync (for legacy pointer-based code that still reads it).
    owned.raw.maxmarknum = owned.mh_markers.capacity() as OPJ_UINT32;
    owned.raw.marker = owned.mh_markers.as_mut_ptr();

    owned.mh_markers.push(opj_marker_info_t {
        type_: marker.as_u32() as OPJ_UINT16,
        pos: pos as OPJ_OFF_T,
        len: len as OPJ_INT32,
    });
    owned.raw.marknum = owned.mh_markers.len() as OPJ_UINT32;
    1i32
}
/* *
Add tile header marker information
@param tileno       tile index number
@param cstr_index   Codestream information structure
@param type         marker type
@param pos          byte offset of marker segment
@param len          length of marker segment
 */
pub(super) fn opj_j2k_add_tlmarker(
    p_j2k: &mut opj_j2k,
    mut tileno: OPJ_UINT32,
    mut marker: J2KMarker,
    mut pos: OPJ_OFF_T,
    mut len: OPJ_UINT32,
) -> OPJ_BOOL {
    unsafe {
        let cstr_index = p_j2k.cstr_index_ptr();
        if cstr_index.is_null() || (*cstr_index).tile_index.is_null() {
            return 0i32;
        }
        let Some(owned) = p_j2k.cstr_index_owned_mut() else {
            return 0i32;
        };
        if (tileno as usize) >= owned.tile_markers.len() {
            return 0i32;
        }

        let tile_vec = &mut owned.tile_markers[tileno as usize];
        let need_len = tile_vec.len().wrapping_add(1);
        if need_len > tile_vec.capacity() {
            tile_vec.reserve(100usize.max(need_len.saturating_sub(tile_vec.capacity())));
        }
        // Keep raw view in sync.
        (*(*cstr_index).tile_index.offset(tileno as isize)).maxmarknum =
            tile_vec.capacity() as OPJ_UINT32;
        (*(*cstr_index).tile_index.offset(tileno as isize)).marker = tile_vec.as_mut_ptr();

        tile_vec.push(opj_marker_info_t {
            type_: marker.as_u32() as OPJ_UINT16,
            pos: pos as OPJ_OFF_T,
            len: len as OPJ_INT32,
        });
        (*(*cstr_index).tile_index.offset(tileno as isize)).marknum = tile_vec.len() as OPJ_UINT32;

        if marker == J2KMarker::SOT {
            let l_current_tile_part =
                (*(*cstr_index).tile_index.offset(tileno as isize)).current_tpsno;
            if !(*(*cstr_index).tile_index.offset(tileno as isize))
                .tp_index
                .is_null()
            {
                (*(*(*cstr_index).tile_index.offset(tileno as isize))
                    .tp_index
                    .offset(l_current_tile_part as isize))
                .start_pos = pos
            }
        }
        1i32
    }
}
/*
 * -----------------------------------------------------------------------
 * -----------------------------------------------------------------------
 * -----------------------------------------------------------------------
 */

pub(crate) fn opj_j2k_end_decompress(
    mut _p_j2k: &mut opj_j2k,
    mut _p_stream: &mut Stream,
    mut _p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    1i32
}

pub(crate) fn opj_j2k_read_header(
    mut p_stream: &mut Stream,
    mut p_j2k: &mut opj_j2k,
    mut p_image: *mut *mut opj_image_t,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut validation_list = opj_j2k_proc_list_t::new();
    let mut procedure_list = opj_j2k_proc_list_t::new();
    unsafe {
        /* preconditions */

        /* create an empty image header */
        p_j2k.m_private_image = Some(opj_image::new());
        if p_j2k.m_private_image.is_none() {
            return 0i32;
        }
        /* customization of the validation */
        if opj_j2k_setup_decoding_validation(p_j2k, &mut validation_list, p_manager) == 0 {
            p_j2k.m_private_image = None; // drop + release
            return 0i32;
        }
        /* validation of the parameters codec */
        if opj_j2k_exec(p_j2k, &mut validation_list, p_stream, p_manager) == 0 {
            p_j2k.m_private_image = None; // drop + release
            return 0i32;
        }
        /* customization of the encoding */
        if opj_j2k_setup_header_reading(p_j2k, &mut procedure_list, p_manager) == 0 {
            p_j2k.m_private_image = None; // drop + release
            return 0i32;
        }
        /* read header */
        if opj_j2k_exec(p_j2k, &mut procedure_list, p_stream, p_manager) == 0 {
            p_j2k.m_private_image = None; // drop + release
            return 0i32;
        }
        *p_image = opj_image_create0();
        if (*p_image).is_null() {
            return 0i32;
        }
        /* Copy codestream image information to the output image */
        opj_copy_image_header(p_j2k.private_image(), &mut **p_image);
        /*Allocate and initialize some elements of codestrem index*/
        if opj_j2k_allocate_tile_element_cstr_index(p_j2k) == 0 {
            opj_image_destroy(*p_image);
            *p_image = std::ptr::null_mut::<opj_image_t>();
            return 0i32;
        }
        1i32
    }
}
/*
 * The copyright in this software is being made available under the 2-clauses
 * BSD License, included below. This software may be subject to other third
 * party and contributor rights, including patent rights, and no such rights
 * are granted under this license.
 *
 * Copyright (c) 2002-2014, Universite catholique de Louvain (UCL), Belgium
 * Copyright (c) 2002-2014, Professor Benoit Macq
 * Copyright (c) 2001-2003, David Janssens
 * Copyright (c) 2002-2003, Yannick Verschueren
 * Copyright (c) 2003-2007, Francois-Olivier Devaux
 * Copyright (c) 2003-2014, Antonin Descampe
 * Copyright (c) 2005, Herve Drolon, FreeImage Team
 * Copyright (c) 2008, Jerome Fimes, Communications & Systemes <jerome.fimes@c-s.fr>
 * Copyright (c) 2006-2007, Parvatha Elangovan
 * Copyright (c) 2010-2011, Kaori Hagihara
 * Copyright (c) 2011-2012, Centre National d'Etudes Spatiales (CNES), France
 * Copyright (c) 2012, CS Systemes d'Information, France
 * Copyright (c) 2017, IntoPIX SA <support@intopix.com>
 * All rights reserved.
 *
 * Redistribution and use in source and binary forms, with or without
 * modification, are permitted provided that the following conditions
 * are met:
 * 1. Redistributions of source code must retain the above copyright
 *    notice, this list of conditions and the following disclaimer.
 * 2. Redistributions in binary form must reproduce the above copyright
 *    notice, this list of conditions and the following disclaimer in the
 *    documentation and/or other materials provided with the distribution.
 *
 * THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS `AS IS'
 * AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
 * IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
 * ARE DISCLAIMED.  IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE
 * LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR
 * CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF
 * SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS
 * INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN
 * CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE)
 * ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
 * POSSIBILITY OF SUCH DAMAGE.
 */
/* * @defgroup J2K J2K - JPEG-2000 codestream reader/writer */
/*@{*/
/* * @name Local static functions */
/*@{*/
/* *
 * Sets up the procedures to do on reading header. Developers wanting to extend the library can add their own reading procedures.
 */
/* *
 * Sets up the validation ,i.e. adds the procedures to launch to make sure the codec parameters
 * are valid. Developers wanting to extend the library can add their own validation procedures.
 */

/* *
 * The mct encoding validation procedure.
 *
 * @param       p_j2k                   the jpeg2000 codec to validate.
 * @param       p_stream                                the input stream to validate.
 * @param       p_manager               the user event manager.
 *
 * @return true if the parameters are correct.
 */

pub(crate) fn opj_j2k_setup_mct_encoding(
    mut p_tcp: *mut opj_tcp_t,
    mut p_image: &mut opj_image,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut l_indix = 1 as OPJ_UINT32;
        let mut l_mct_deco_data = std::ptr::null_mut::<opj_mct_data_t>();
        let mut l_mct_offset_data = std::ptr::null_mut::<opj_mct_data_t>();
        let mut l_mcc_data = std::ptr::null_mut::<opj_simple_mcc_decorrelation_data_t>();
        let mut l_mct_size: OPJ_UINT32 = 0;
        let mut l_nb_elem: OPJ_UINT32 = 0;
        let mut l_tccp = std::ptr::null_mut::<opj_tccp_t>();
        /* preconditions */
        assert!(!p_tcp.is_null());
        if (*p_tcp).mct != 2u32 {
            return 1i32;
        }
        if !(*p_tcp).m_mct_decoding_matrix.is_empty() {
            if (*p_tcp).m_nb_mct_records == (*p_tcp).m_nb_max_mct_records {
                let old_base = (*p_tcp).m_mct_records.as_mut_ptr();
                (*p_tcp).m_nb_max_mct_records = ((*p_tcp).m_nb_max_mct_records as core::ffi::c_uint)
                    .wrapping_add(10u32)
                    as OPJ_UINT32;
                (*p_tcp).m_mct_records.resize(
                    (*p_tcp).m_nb_max_mct_records as usize,
                    opj_mct_data_t::default(),
                );
                let new_base = (*p_tcp).m_mct_records.as_mut_ptr();
                if new_base != old_base {
                    for i_fix in 0..(*p_tcp).m_nb_mcc_records as usize {
                        let rec = &mut (&mut (*p_tcp).m_mcc_records)[i_fix];
                        if !rec.m_decorrelation_array.is_null() {
                            rec.m_decorrelation_array = new_base
                                .offset(rec.m_decorrelation_array.offset_from(old_base) as isize);
                        }
                        if !rec.m_offset_array.is_null() {
                            rec.m_offset_array =
                                new_base.offset(rec.m_offset_array.offset_from(old_base) as isize);
                        }
                    }
                }
            }
            l_mct_deco_data = (*p_tcp)
                .m_mct_records
                .as_mut_ptr()
                .offset((*p_tcp).m_nb_mct_records as isize);
            (*l_mct_deco_data).m_data.clear();
            let fresh26 = l_indix;
            l_indix = l_indix.wrapping_add(1);
            (*l_mct_deco_data).m_index = fresh26;
            (*l_mct_deco_data).m_array_type = MCT_TYPE_DECORRELATION;
            (*l_mct_deco_data).m_element_type = MCTElementType::FLOAT;
            l_nb_elem = p_image.numcomps.wrapping_mul(p_image.numcomps);
            l_mct_size = l_nb_elem.wrapping_mul((*l_mct_deco_data).m_element_type.size());
            (*l_mct_deco_data).m_data = alloc::vec![0u8; l_mct_size as usize];
            (*l_mct_deco_data).m_element_type.write_from_float(
                &(&(*p_tcp).m_mct_decoding_matrix)[..l_nb_elem as usize],
                &mut (&mut (*l_mct_deco_data).m_data)[..],
            );
            (*l_mct_deco_data).m_data_size = l_mct_size;
            (*p_tcp).m_nb_mct_records = (*p_tcp).m_nb_mct_records.wrapping_add(1)
        }
        if (*p_tcp).m_nb_mct_records == (*p_tcp).m_nb_max_mct_records {
            let old_base = (*p_tcp).m_mct_records.as_mut_ptr();
            (*p_tcp).m_nb_max_mct_records = ((*p_tcp).m_nb_max_mct_records as core::ffi::c_uint)
                .wrapping_add(10u32) as OPJ_UINT32;
            (*p_tcp).m_mct_records.resize(
                (*p_tcp).m_nb_max_mct_records as usize,
                opj_mct_data_t::default(),
            );
            let new_base = (*p_tcp).m_mct_records.as_mut_ptr();
            if new_base != old_base {
                for i_fix in 0..(*p_tcp).m_nb_mcc_records as usize {
                    let rec = &mut (&mut (*p_tcp).m_mcc_records)[i_fix];
                    if !rec.m_decorrelation_array.is_null() {
                        rec.m_decorrelation_array = new_base
                            .offset(rec.m_decorrelation_array.offset_from(old_base) as isize);
                    }
                    if !rec.m_offset_array.is_null() {
                        rec.m_offset_array =
                            new_base.offset(rec.m_offset_array.offset_from(old_base) as isize);
                    }
                }
            }
            l_mct_offset_data = (*p_tcp)
                .m_mct_records
                .as_mut_ptr()
                .offset((*p_tcp).m_nb_mct_records as isize);
            if !l_mct_deco_data.is_null() {
                l_mct_deco_data = l_mct_offset_data.offset(-1)
            }
        }
        l_mct_offset_data = (*p_tcp)
            .m_mct_records
            .as_mut_ptr()
            .offset((*p_tcp).m_nb_mct_records as isize);
        (*l_mct_offset_data).m_data.clear();
        let fresh27 = l_indix;
        l_indix = l_indix.wrapping_add(1);
        (*l_mct_offset_data).m_index = fresh27;
        (*l_mct_offset_data).m_array_type = MCT_TYPE_OFFSET;
        (*l_mct_offset_data).m_element_type = MCTElementType::FLOAT;
        l_nb_elem = p_image.numcomps;
        l_mct_size = l_nb_elem.wrapping_mul((*l_mct_offset_data).m_element_type.size());
        (*l_mct_offset_data).m_data = alloc::vec![0u8; l_mct_size as usize];
        let mut l_data_vec2: Vec<OPJ_FLOAT32> = vec![0.0; l_nb_elem as usize];
        l_tccp = (*p_tcp).tccps.as_mut_ptr();
        i = 0 as OPJ_UINT32;
        while i < l_nb_elem {
            l_data_vec2[i as usize] = (*l_tccp).m_dc_level_shift as OPJ_FLOAT32;
            l_tccp = l_tccp.offset(1);
            i += 1;
        }
        (*l_mct_offset_data).m_element_type.write_from_float(
            &l_data_vec2[..l_nb_elem as usize],
            &mut (&mut (*l_mct_offset_data).m_data)[..],
        );
        drop(l_data_vec2);
        (*l_mct_offset_data).m_data_size = l_mct_size;
        (*p_tcp).m_nb_mct_records = (*p_tcp).m_nb_mct_records.wrapping_add(1);
        if (*p_tcp).m_nb_mcc_records == (*p_tcp).m_nb_max_mcc_records {
            (*p_tcp).m_nb_max_mcc_records = ((*p_tcp).m_nb_max_mcc_records as core::ffi::c_uint)
                .wrapping_add(10u32) as OPJ_UINT32;
            (*p_tcp).m_mcc_records.resize(
                (*p_tcp).m_nb_max_mcc_records as usize,
                opj_simple_mcc_decorrelation_data_t::default(),
            );
        }
        l_mcc_data = (*p_tcp)
            .m_mcc_records
            .as_mut_ptr()
            .offset((*p_tcp).m_nb_mcc_records as isize);
        (*l_mcc_data).m_decorrelation_array = l_mct_deco_data;
        (*l_mcc_data).m_is_irreversible = true;
        (*l_mcc_data).m_nb_comps = p_image.numcomps;
        let fresh29 = l_indix;
        l_indix = l_indix.wrapping_add(1);
        (*l_mcc_data).m_index = fresh29;
        (*l_mcc_data).m_offset_array = l_mct_offset_data;
        (*p_tcp).m_nb_mcc_records = (*p_tcp).m_nb_mcc_records.wrapping_add(1);
        1i32
    }
}

/* *
 * The default encoding validation procedure without any extension.
 *
 * @param       p_j2k                   the jpeg2000 codec to validate.
 * @param       p_stream                the input stream to validate.
 * @param       p_manager               the user event manager.
 *
 * @return true if the parameters are correct.
 */
/* *
 * The default decoding validation procedure without any extension.
 *
 * @param       p_j2k                   the jpeg2000 codec to validate.
 * @param       p_stream                                the input stream to validate.
 * @param       p_manager               the user event manager.
 *
 * @return true if the parameters are correct.
 */
/* *
 * The read header procedure.
 */
/* *
 * Executes the given procedures on the given codec.
 *
 * @param       p_procedure_list        the list of procedures to execute
 * @param       p_j2k                           the jpeg2000 codec to execute the procedures on.
 * @param       p_stream                        the stream to execute the procedures on.
 * @param       p_manager                       the user manager.
 *
 * @return      true                            if all the procedures were successfully executed.
 */
fn opj_j2k_exec(
    p_j2k: &mut opj_j2k,
    list: &mut opj_j2k_proc_list_t,
    stream: &mut Stream,
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    list.execute(|p| (p)(p_j2k, stream, p_manager) != 0) as i32
}

impl Drop for opj_j2k {
    fn drop(&mut self) {
        let trace = std::env::var_os("OPENJP2_TRACE_DROP").is_some();
        if trace {
            let cstr_ptr = self
                .cstr_index
                .as_deref()
                .map(|b| (&b.raw) as *const opj_codestream_index_t)
                .unwrap_or(std::ptr::null());
            let priv_ptr: *const opj_image_t = self
                .m_private_image
                .as_deref()
                .map_or(std::ptr::null(), |img| img as *const _);
            let out_ptr: *const opj_image_t = self
                .m_output_image
                .as_deref()
                .map_or(std::ptr::null(), |img| img as *const _);
            eprintln!(
        "[openjp2] drop opj_j2k: self={:p} is_decoder={} private_image={:p} output_image={:p} cstr_index={:p}",
        self,
        self.m_is_decoder,
        priv_ptr,
        out_ptr,
        cstr_ptr
      );
        }
        // All owned Vec/Box/Option/CString/enum fields (m_specific_param, m_cp, m_tcd, etc.)
        // are dropped automatically by Rust after this fn returns. No manual .clear() needed.

        // cstr_index: OwnedCodestreamIndex owns all data via Vec fields.
        // Dropping the Box<OwnedCodestreamIndex> automatically frees markers, tiles, etc.
        if let Some(cstr) = self.cstr_index.take() {
            if trace {
                eprintln!(
                    "[openjp2] drop opj_j2k: destroy cstr_index={:p}",
                    (&cstr.raw) as *const opj_codestream_index_t
                );
            }
            drop(cstr);
        }
        // m_private_image and m_output_image are now Option<Box<opj_image_t>> —
        // dropping them automatically calls opj_image::drop() which cleans up comps + icc.
        if trace {
            eprintln!("[openjp2] drop opj_j2k: dropping private_image and output_image");
        }
        drop(self.m_private_image.take());
        drop(self.m_output_image.take());
        if trace {
            eprintln!("[openjp2] drop opj_j2k: done");
        }
    }
}

/* *
 * Destroys a tile coding parameter structure.
 *
 * @param       p_tcp           the tile coding parameter to destroy.
 */
fn opj_j2k_tcp_destroy(p_tcp: &mut opj_tcp_t) {
    // All fields of opj_tcp are owned types (Vecs, arrays, scalars).
    // Assigning default() drops the old value (including all Vec allocations)
    // and resets the struct to a clean state.
    *p_tcp = opj_tcp::default();
}

/* *
 * Checks for invalid number of tile-parts in SOT marker (TPsot==TNsot). See issue 254.
 *
 * @param       p_stream            the stream to read data from.
 * @param       tile_no             tile number we're looking for.
 * @param       p_correction_needed output value. if true, non conformant codestream needs TNsot correction.
 * @param       p_manager       the user event manager.
 *
 * @return true if the function was successful, false else.
 */

pub(crate) fn opj_j2k_read_tile_header(
    p_j2k: &mut opj_j2k,
    p_stream: &mut Stream,
    tile_info: &mut TileInfo,
    p_manager: &mut opj_event_mgr,
) -> bool {
    unsafe {
        let mut l_current_marker = J2KMarker::SOT;
        let mut l_marker_size: OPJ_UINT32 = 0;
        let mut l_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let l_nb_tiles = p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th);
        /* preconditions */

        /* Reach the End Of Codestream ?*/
        if p_j2k.decoder().m_state == J2KState::EOC {
            l_current_marker = J2KMarker::EOC;
        } else if p_j2k.decoder().m_state != J2KState::TPHSOT {
            return false;
        }
        /* We need to encounter a SOT marker (a new tile-part header) */
        /* Read into the codestream until reach the EOC or ! can_decode ??? FIXME */
        while !p_j2k.decoder().m_can_decode && l_current_marker != J2KMarker::EOC {
            /* Try to read until the Start Of Data is detected */
            while l_current_marker != J2KMarker::SOD {
                if opj_stream_get_number_byte_left(p_stream) == 0i64 {
                    p_j2k.decoder().m_state = J2KState::NEOC;
                    break;
                } else {
                    /* Try to read 2 bytes (the marker size) from stream and copy them into the buffer */
                    if opj_stream_read_data(
                        p_stream,
                        p_j2k.decoder().m_header_data.as_mut_ptr(),
                        2 as OPJ_SIZE_T,
                        p_manager,
                    ) != 2
                    {
                        event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                        return false;
                    }
                    /* Read 2 bytes from the buffer as the marker size */
                    opj_read_bytes(
                        p_j2k.decoder().m_header_data.as_ptr(),
                        &mut l_marker_size,
                        2 as OPJ_UINT32,
                    );
                    /* Check marker size (does not include marker ID but includes marker size) */
                    if l_marker_size < 2u32 {
                        event_msg!(p_manager, EVT_ERROR, "Inconsistent marker size\n",);
                        return false;
                    }
                    /* cf. https://code.google.com/p/openjpeg/issues/detail?id=226 */
                    if l_current_marker == J2KMarker::UNK(0x8080u32)
                        && opj_stream_get_number_byte_left(p_stream) == 0i64
                    {
                        p_j2k.decoder().m_state = J2KState::NEOC;
                        break;
                    } else {
                        /* Why this condition? FIXME */
                        if p_j2k.decoder().m_state & J2KState::TPH != J2KState::NONE {
                            p_j2k.decoder().m_sot_length = (p_j2k.decoder().m_sot_length
                                as core::ffi::c_uint)
                                .wrapping_sub(l_marker_size.wrapping_add(2u32))
                                as OPJ_UINT32
                        } /* Subtract the size of the marker ID already read */
                        l_marker_size = (l_marker_size as core::ffi::c_uint).wrapping_sub(2u32)
                            as OPJ_UINT32 as OPJ_UINT32;
                        /* Get the marker handler from the marker ID */
                        let l_marker_handler = l_current_marker;
                        /* Check if the marker is known and if it is the right place to find it */
                        if p_j2k.decoder().m_state & l_marker_handler.states() == J2KState::NONE {
                            event_msg!(
                                p_manager,
                                EVT_ERROR,
                                "Marker is not compliant with its position\n",
                            );
                            return false;
                        }
                        /* FIXME manage case of unknown marker as in the main header ? */
                        /* Check if the marker size is compatible with the header data size */
                        if l_marker_size > p_j2k.decoder().m_header_data_size {
                            /* If we are here, this means we consider this marker as known & we will read it */
                            /* Check enough bytes left in stream before allocation */
                            if l_marker_size as OPJ_OFF_T
                                > opj_stream_get_number_byte_left(p_stream)
                            {
                                event_msg!(
                                    p_manager,
                                    EVT_ERROR,
                                    "Marker size inconsistent with stream length\n",
                                );
                                return false;
                            }
                            let dec = p_j2k.decoder();
                            dec.m_header_data.resize(l_marker_size as usize, 0);
                            dec.m_header_data_size = l_marker_size;
                            if dec.m_header_data.is_empty() && l_marker_size != 0 {
                                event_msg!(
                                    p_manager,
                                    EVT_ERROR,
                                    "Not enough memory to read header\n",
                                );
                                return false;
                            }
                        }
                        /* Try to read the rest of the marker segment from stream and copy them into the buffer */
                        if opj_stream_read_data(
                            p_stream,
                            p_j2k.decoder().m_header_data.as_mut_ptr(),
                            l_marker_size as OPJ_SIZE_T,
                            p_manager,
                        ) != l_marker_size as usize
                        {
                            event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                            return false;
                        }
                        /* Read the marker segment with the correct marker handler */
                        let header_data_ptr = {
                            let d = p_j2k.decoder();
                            d.m_header_data.as_mut_ptr()
                        };
                        if l_marker_handler.handler(
                            p_j2k,
                            header_data_ptr,
                            l_marker_size,
                            p_manager,
                        ) == 0
                        {
                            event_msg!(
                                p_manager,
                                EVT_ERROR,
                                "Fail to read the current marker segment (%#x)\n",
                                l_current_marker.as_u32(),
                            );
                            return false;
                        }
                        /* Add the marker to the codestream index*/
                        if 0i32
                            == opj_j2k_add_tlmarker(
                                p_j2k,
                                p_j2k.m_current_tile_number,
                                l_marker_handler,
                                (opj_stream_tell(p_stream) as OPJ_UINT32)
                                    .wrapping_sub(l_marker_size)
                                    .wrapping_sub(4u32)
                                    as OPJ_OFF_T,
                                l_marker_size.wrapping_add(4u32),
                            )
                        {
                            event_msg!(
                                p_manager,
                                EVT_ERROR,
                                "Not enough memory to add tl marker\n",
                            );
                            return false;
                        }
                        /* Keep the position of the last SOT marker read */
                        if l_marker_handler == J2KMarker::SOT {
                            let mut sot_pos = (opj_stream_tell(p_stream) as OPJ_UINT32)
                                .wrapping_sub(l_marker_size)
                                .wrapping_sub(4u32);
                            if sot_pos as i64 > p_j2k.decoder().m_last_sot_read_pos {
                                p_j2k.decoder().m_last_sot_read_pos = sot_pos as OPJ_OFF_T
                            }
                        }
                        if p_j2k.decoder().m_skip_data {
                            /* Skip the rest of the tile part header*/
                            if opj_stream_skip(
                                p_stream,
                                p_j2k.decoder().m_sot_length as OPJ_OFF_T,
                                p_manager,
                            ) != p_j2k.decoder().m_sot_length as i64
                            {
                                event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                                return false;
                            }
                            l_current_marker = J2KMarker::SOD
                        /* Normally we reached a SOD */
                        } else {
                            /* Try to read 2 bytes (the next marker ID) from stream and copy them into the buffer*/
                            if opj_stream_read_data(
                                p_stream,
                                p_j2k.decoder().m_header_data.as_mut_ptr(),
                                2 as OPJ_SIZE_T,
                                p_manager,
                            ) != 2
                            {
                                event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                                return false;
                            }
                            /* Read 2 bytes from the buffer as the new marker ID */
                            l_current_marker =
                                J2KMarker::from_buffer(p_j2k.decoder().m_header_data.as_ptr());
                        }
                    }
                }
            }
            if opj_stream_get_number_byte_left(p_stream) == 0i64
                && p_j2k.decoder().m_state == J2KState::NEOC
            {
                break;
            }
            /* If we didn't skip data before, we need to read the SOD marker*/
            if !p_j2k.decoder().m_skip_data {
                /* Try to read the SOD marker and skip data ? FIXME */
                if opj_j2k_read_sod(p_j2k, p_stream, p_manager) == 0 {
                    return false;
                }
                if p_j2k.decoder().m_can_decode
                    && !p_j2k.decoder().m_nb_tile_parts_correction_checked
                {
                    /* Issue 254 */
                    let mut l_correction_needed: OPJ_BOOL = 0;
                    p_j2k.decoder().m_nb_tile_parts_correction_checked = true;
                    if opj_j2k_need_nb_tile_parts_correction(
                        p_stream,
                        p_j2k.m_current_tile_number,
                        &mut l_correction_needed,
                        p_manager,
                    ) == 0
                    {
                        event_msg!(
                            p_manager,
                            EVT_ERROR,
                            "opj_j2k_apply_nb_tile_parts_correction error\n",
                        );
                        return false;
                    }
                    if l_correction_needed != 0 {
                        let mut l_tile_no: OPJ_UINT32 = 0;
                        p_j2k.decoder().m_can_decode = false;
                        p_j2k.decoder().m_nb_tile_parts_correction = true;
                        /* correct tiles */
                        l_tile_no = 0u32;
                        while l_tile_no < l_nb_tiles {
                            if p_j2k.m_cp.tcps[l_tile_no as usize].m_nb_tile_parts != 0u32 {
                                let fresh33 =
                                    &mut p_j2k.m_cp.tcps[l_tile_no as usize].m_nb_tile_parts;
                                *fresh33 =
                                    (*fresh33 as core::ffi::c_uint).wrapping_add(1u32) as OPJ_UINT32
                            }
                            l_tile_no += 1;
                        }
                        event_msg!(
                            p_manager,
                            EVT_WARNING,
                            "Non conformant codestream TPsot==TNsot.\n",
                        );
                    }
                }
            } else {
                /* Indicate we will try to read a new tile-part header*/
                p_j2k.decoder().m_skip_data = false;
                p_j2k.decoder().m_can_decode = false;
                p_j2k.decoder().m_state = J2KState::TPHSOT
            }
            if p_j2k.decoder().m_can_decode {
                continue;
            }
            /* Try to read 2 bytes (the next marker ID) from stream and copy them into the buffer */
            if opj_stream_read_data(
                p_stream,
                p_j2k.decoder().m_header_data.as_mut_ptr(),
                2 as OPJ_SIZE_T,
                p_manager,
            ) != 2
            {
                /* Deal with likely non conformant SPOT6 files, where the last */
                /* row of tiles have TPsot == 0 and TNsot == 0, and missing EOC, */
                /* but no other tile-parts were found. */
                if p_j2k.m_current_tile_number.wrapping_add(1u32) == l_nb_tiles {
                    let mut l_tile_no_0: OPJ_UINT32 = 0;
                    l_tile_no_0 = 0u32;
                    while l_tile_no_0 < l_nb_tiles {
                        if p_j2k.m_cp.tcps[l_tile_no_0 as usize].m_current_tile_part_number == 0i32
                            && p_j2k.m_cp.tcps[l_tile_no_0 as usize].m_nb_tile_parts == 0u32
                        {
                            break;
                        }
                        l_tile_no_0 += 1;
                    }
                    if l_tile_no_0 < l_nb_tiles {
                        event_msg!(p_manager, EVT_INFO,
                                  "Tile %u has TPsot == 0 and TNsot == 0, but no other tile-parts were found. EOC is also missing.\n",
                                  l_tile_no_0);
                        p_j2k.m_current_tile_number = l_tile_no_0;
                        l_current_marker = J2KMarker::EOC;
                        p_j2k.decoder().m_state = J2KState::EOC;
                        break;
                    }
                }
                event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                return false;
            } else {
                /* Read 2 bytes from buffer as the new marker ID */
                l_current_marker = J2KMarker::from_buffer(p_j2k.decoder().m_header_data.as_ptr());
            }
        }
        /* Current marker is the EOC marker ?*/
        if l_current_marker == J2KMarker::EOC && p_j2k.decoder().m_state != J2KState::EOC {
            p_j2k.m_current_tile_number = 0 as OPJ_UINT32;
            p_j2k.decoder().m_state = J2KState::EOC
        }
        /* Deal with tiles that have a single tile-part with TPsot == 0 and TNsot == 0 */
        if !p_j2k.decoder().m_can_decode {
            l_tcp = &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize] as *mut opj_tcp_t;
            while p_j2k.m_current_tile_number < l_nb_tiles && (*l_tcp).m_data.is_empty() {
                p_j2k.m_current_tile_number = p_j2k.m_current_tile_number.wrapping_add(1);
                l_tcp =
                    &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize] as *mut opj_tcp_t;
            }
            if p_j2k.m_current_tile_number == l_nb_tiles {
                tile_info.go_on = false;
                return true;
            }
        }
        if opj_j2k_merge_ppt(
            &mut p_j2k.m_cp.tcps[p_j2k.m_current_tile_number as usize],
            p_manager,
        ) == 0
        {
            event_msg!(p_manager, EVT_ERROR, "Failed to merge PPT data\n",);
            return false;
        }
        /*FIXME ???*/
        if opj_tcd_init_decode_tile(&mut p_j2k.m_tcd, p_j2k.m_current_tile_number, p_manager) == 0 {
            event_msg!(p_manager, EVT_ERROR, "Cannot decode tile, memory error\n",);
            return false;
        }
        event_msg!(
            p_manager,
            EVT_INFO,
            "Header of tile %d / %d has been read.\n",
            p_j2k.m_current_tile_number.wrapping_add(1u32),
            p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw),
        );
        tile_info.index = p_j2k.m_current_tile_number;
        tile_info.go_on = true;
        /* For internal use in j2k.c, we don't need this */
        /* This is just needed for folks using the opj_read_tile_header() / opj_decode_tile_data() combo */
        if let Some(data_size) = &mut tile_info.data_size {
            *data_size = opj_tcd_get_decoded_tile_size(&mut p_j2k.m_tcd, 0i32);
            if *data_size == (2147483647u32).wrapping_mul(2u32).wrapping_add(1u32) {
                return false;
            }
        }
        tile_info.x0 = p_j2k.m_tcd.tcd_image.tiles.x0;
        tile_info.y0 = p_j2k.m_tcd.tcd_image.tiles.y0;
        tile_info.x1 = p_j2k.m_tcd.tcd_image.tiles.x1;
        tile_info.y1 = p_j2k.m_tcd.tcd_image.tiles.y1;
        tile_info.nb_comps = p_j2k.m_tcd.tcd_image.tiles.numcomps;
        p_j2k.decoder().m_state |= J2KState::DATA;
        true
    }
}

pub(crate) fn opj_j2k_decode_tile(
    mut p_j2k: &mut opj_j2k,
    mut p_tile_index: OPJ_UINT32,
    mut p_data: Option<&mut [u8]>,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_current_marker = J2KMarker::UNK(0);
        let mut l_data: [OPJ_BYTE; 2] = [0; 2];
        let mut l_tcp = std::ptr::null_mut::<opj_tcp_t>();
        let mut l_image_for_bounds = std::ptr::null_mut::<opj_image_t>();
        /* preconditions */

        if p_j2k.decoder().m_state & J2KState::DATA == J2KState::NONE
            || p_tile_index != p_j2k.m_current_tile_number
        {
            return 0i32;
        }
        l_tcp = &mut p_j2k.m_cp.tcps[p_tile_index as usize] as *mut opj_tcp_t;
        if (*l_tcp).m_data.is_empty() {
            opj_j2k_tcp_destroy(&mut *l_tcp);
            return 0i32;
        }
        /* When using the opj_read_tile_header / opj_decode_tile_data API */
        /* such as in test_tile_decoder, m_output_image is NULL, so fall back */
        /* to the full image dimension. This is a bit surprising that */
        /* opj_set_decode_area() is only used to determine intersecting tiles, */
        /* but full tile decoding is done */
        l_image_for_bounds = if p_j2k.m_output_image.is_some() {
            p_j2k.output_image_mut() as *mut opj_image_t
        } else {
            p_j2k.private_image_ptr()
        };
        let numcomps_to_decode = p_j2k.decoder().m_numcomps_to_decode;
        let comps_indices_ptr = p_j2k.decoder().m_comps_indices_to_decode.as_ptr();
        let cstr_index = p_j2k.cstr_index_ptr_ro();
        if opj_tcd_decode_tile(
            &mut p_j2k.m_tcd,
            (*l_image_for_bounds).x0,
            (*l_image_for_bounds).y0,
            (*l_image_for_bounds).x1,
            (*l_image_for_bounds).y1,
            numcomps_to_decode,
            comps_indices_ptr,
            (*l_tcp).m_data.as_mut_ptr(),
            (*l_tcp).m_data_size,
            p_tile_index,
            cstr_index,
            p_manager,
        ) == 0
        {
            opj_j2k_tcp_destroy(&mut *l_tcp);
            p_j2k.decoder().m_state |= J2KState::ERR;
            event_msg!(p_manager, EVT_ERROR, "Failed to decode.\n",);
            return 0i32;
        }
        /* p_data can be set to NULL when the call will take care of using */
        /* itself the TCD data. This is typically the case for whole single */
        /* tile decoding optimization. */
        if let Some(p_data) = p_data {
            if opj_tcd_update_tile_data(&mut p_j2k.m_tcd, p_data) == 0 {
                return 0i32;
            }
            /* To avoid to destroy the tcp which can be useful when we try to decode a tile decoded before (cf j2k_random_tile_access)
             * we destroy just the data which will be re-read in read_tile_header*/
            /*opj_j2k_tcp_destroy(l_tcp);
            p_j2k->m_tcd->tcp = 0;*/
            (*l_tcp).m_data.clear();
            (*l_tcp).m_data_size = 0 as OPJ_UINT32;
        }
        p_j2k.decoder().m_can_decode = false;
        p_j2k.decoder().m_state &= !(J2KState::DATA);
        if opj_stream_get_number_byte_left(p_stream) == 0i64
            && p_j2k.decoder().m_state == J2KState::NEOC
        {
            return 1i32;
        }
        if p_j2k.decoder().m_state != J2KState::EOC {
            if opj_stream_read_data(p_stream, l_data.as_mut_ptr(), 2 as OPJ_SIZE_T, p_manager) != 2
            {
                event_msg!(p_manager, EVT_ERROR, "Stream too short\n",);
                return 0i32;
            }
            l_current_marker = J2KMarker::from_buffer(l_data.as_mut_ptr());
            if l_current_marker == J2KMarker::EOC {
                p_j2k.m_current_tile_number = 0 as OPJ_UINT32;
                p_j2k.decoder().m_state = J2KState::EOC
            } else if l_current_marker == J2KMarker::UNK(0x8080u32) {
                /* cf. https://code.google.com/p/openjpeg/issues/detail?id=226 */
                if opj_stream_get_number_byte_left(p_stream) == 2i64 {
                    p_j2k.decoder().m_state = J2KState::NEOC;
                    event_msg!(p_manager, EVT_WARNING, "Expected EOC or SOT marker, got unknown marker 0x8080.  Stream does not end with EOC\n",);
                    return 1i32;
                }
            } else if l_current_marker != J2KMarker::SOT {
                if opj_stream_get_number_byte_left(p_stream) == 0i64 {
                    p_j2k.decoder().m_state = J2KState::NEOC;
                    event_msg!(p_manager, EVT_WARNING, "Stream does not end with EOC\n",);
                    return 1i32;
                }
                log::error!(
                    "Expected SOT marker: got {:?}, bytes left: {}",
                    l_current_marker,
                    opj_stream_get_number_byte_left(p_stream)
                );
                event_msg!(p_manager, EVT_ERROR, "Stream too short, expected SOT\n",);
                return 0i32;
            }
        }
        1i32
    }
}

pub(crate) fn opj_j2k_set_decoded_components(
    p_j2k: &mut opj_j2k,
    compenents: &[u32],
    p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let numcomps = compenents.len() as u32;
        let comps_indices = compenents.as_ptr();
        if p_j2k.m_private_image.is_none() {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "opj_read_header() should be called before opj_set_decoded_components().\n",
            );
            return 0i32;
        }
        let mut already_mapped = std::collections::BTreeSet::new();
        for comp in compenents {
            if *comp >= p_j2k.private_image().numcomps {
                event_msg!(p_manager, EVT_ERROR, "Invalid component index: %u\n", *comp,);
                return 0i32;
            }
            if !already_mapped.insert(*comp) {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Component index %u used several times\n",
                    *comp,
                );
                return 0i32;
            }
        }
        p_j2k.decoder().m_comps_indices_to_decode.clear();
        if numcomps != 0 {
            p_j2k
                .decoder()
                .m_comps_indices_to_decode
                .extend_from_slice(std::slice::from_raw_parts(comps_indices, numcomps as usize));
        }
        p_j2k.decoder().m_numcomps_to_decode = numcomps;
        1i32
    }
}

pub(crate) fn opj_j2k_set_decode_area(
    mut p_j2k: &mut opj_j2k,
    mut p_image: &mut opj_image,
    mut p_start_x: OPJ_INT32,
    mut p_start_y: OPJ_INT32,
    mut p_end_x: OPJ_INT32,
    mut p_end_y: OPJ_INT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut l_cp: *mut opj_cp_t = &mut p_j2k.m_cp;
        let mut l_image = p_j2k.private_image_ptr();
        let mut ret: OPJ_BOOL = 0;
        let mut it_comp: OPJ_UINT32 = 0;
        if !(p_j2k.m_cp.tw == 1u32
            && p_j2k.m_cp.th == 1u32
            && !p_j2k.m_cp.tcps[0].m_data.is_empty())
        {
            /* Check if we are read the main header */
            if p_j2k.decoder().m_state != J2KState::TPHSOT {
                event_msg!(
          p_manager,
          EVT_ERROR,
          "Need to decode the main header before begin to decode the remaining codestream.\n",
        );
                return 0i32;
            }
        }
        /* Update the comps[].factor member of the output image with the one */
        /* of m_reduce */
        it_comp = 0 as OPJ_UINT32;
        while it_comp < p_image.numcomps {
            (*p_image.comps.offset(it_comp as isize)).factor =
                p_j2k.m_cp.m_specific_param.dec().m_reduce;
            it_comp += 1;
        }
        if p_start_x == 0 && p_start_y == 0 && p_end_x == 0 && p_end_y == 0 {
            event_msg!(
                p_manager,
                EVT_INFO,
                "No decoded area parameters, set the decoded area to the whole image\n",
            );
            p_j2k.decoder().m_start_tile_x = 0 as OPJ_UINT32;
            p_j2k.decoder().m_start_tile_y = 0 as OPJ_UINT32;
            p_j2k.decoder().m_end_tile_x = (*l_cp).tw;
            p_j2k.decoder().m_end_tile_y = (*l_cp).th;
            p_image.x0 = (*l_image).x0;
            p_image.y0 = (*l_image).y0;
            p_image.x1 = (*l_image).x1;
            p_image.y1 = (*l_image).y1;
            return opj_j2k_update_image_dimensions(p_image, p_manager);
        }
        /* ----- */
        /* Check if the positions provided by the user are correct */
        /* Left */
        if p_start_x < 0i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Left position of the decoded area (region_x0=%d) should be >= 0.\n",
                p_start_x,
            );
            return 0i32;
        } else if p_start_x as OPJ_UINT32 > (*l_image).x1 {
            event_msg!(
        p_manager,
        EVT_ERROR,
        "Left position of the decoded area (region_x0=%d) is outside the image area (Xsiz=%d).\n",
        p_start_x,
        (*l_image).x1
      );
            return 0i32;
        } else if (p_start_x as OPJ_UINT32) < (*l_image).x0 {
            event_msg!(
        p_manager,
        EVT_WARNING,
        "Left position of the decoded area (region_x0=%d) is outside the image area (XOsiz=%d).\n",
        p_start_x,
        (*l_image).x0
      );
            p_j2k.decoder().m_start_tile_x = 0 as OPJ_UINT32;
            p_image.x0 = (*l_image).x0
        } else {
            p_j2k.decoder().m_start_tile_x = (p_start_x as OPJ_UINT32)
                .wrapping_sub((*l_cp).tx0)
                .wrapping_div((*l_cp).tdx);
            p_image.x0 = p_start_x as OPJ_UINT32
        }
        /* Up */
        if p_start_y < 0i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Up position of the decoded area (region_y0=%d) should be >= 0.\n",
                p_start_y,
            );
            return 0i32;
        } else if p_start_y as OPJ_UINT32 > (*l_image).y1 {
            event_msg!(
        p_manager,
        EVT_ERROR,
        "Up position of the decoded area (region_y0=%d) is outside the image area (Ysiz=%d).\n",
        p_start_y,
        (*l_image).y1,
      );
            return 0i32;
        } else if (p_start_y as OPJ_UINT32) < (*l_image).y0 {
            event_msg!(
        p_manager,
        EVT_WARNING,
        "Up position of the decoded area (region_y0=%d) is outside the image area (YOsiz=%d).\n",
        p_start_y,
        (*l_image).y0
      );
            p_j2k.decoder().m_start_tile_y = 0 as OPJ_UINT32;
            p_image.y0 = (*l_image).y0
        } else {
            p_j2k.decoder().m_start_tile_y = (p_start_y as OPJ_UINT32)
                .wrapping_sub((*l_cp).ty0)
                .wrapping_div((*l_cp).tdy);
            p_image.y0 = p_start_y as OPJ_UINT32
        }
        /* Right */
        if p_end_x <= 0i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Right position of the decoded area (region_x1=%d) should be > 0.\n",
                p_end_x,
            );
            return 0i32;
        } else if (p_end_x as OPJ_UINT32) < (*l_image).x0 {
            event_msg!(
        p_manager,
        EVT_ERROR,
        "Right position of the decoded area (region_x1=%d) is outside the image area (XOsiz=%d).\n",
        p_end_x,
        (*l_image).x0
      );
            return 0i32;
        } else if p_end_x as OPJ_UINT32 > (*l_image).x1 {
            event_msg!(
        p_manager,
        EVT_WARNING,
        "Right position of the decoded area (region_x1=%d) is outside the image area (Xsiz=%d).\n",
        p_end_x,
        (*l_image).x1
      );
            p_j2k.decoder().m_end_tile_x = (*l_cp).tw;
            p_image.x1 = (*l_image).x1
        } else {
            p_j2k.decoder().m_end_tile_x =
                opj_uint_ceildiv(p_end_x as OPJ_UINT32 - (*l_cp).tx0, (*l_cp).tdx);
            p_image.x1 = p_end_x as OPJ_UINT32
        }
        /* Bottom */
        if p_end_y <= 0i32 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Bottom position of the decoded area (region_y1=%d) should be > 0.\n",
                p_end_y,
            );
            return 0i32;
        } else if (p_end_y as OPJ_UINT32) < (*l_image).y0 {
            event_msg!(
      p_manager,
      EVT_ERROR,
      "Bottom position of the decoded area (region_y1=%d) is outside the image area (YOsiz=%d).\n",
      p_end_y,
      (*l_image).y0
    );
            return 0i32;
        }
        if p_end_y as OPJ_UINT32 > (*l_image).y1 {
            event_msg!(
        p_manager,
        EVT_WARNING,
        "Bottom position of the decoded area (region_y1=%d) is outside the image area (Ysiz=%d).\n",
        p_end_y,
        (*l_image).y1
      );
            p_j2k.decoder().m_end_tile_y = (*l_cp).th;
            p_image.y1 = (*l_image).y1
        } else {
            p_j2k.decoder().m_end_tile_y =
                opj_uint_ceildiv(p_end_y as OPJ_UINT32 - (*l_cp).ty0, (*l_cp).tdy);
            p_image.y1 = p_end_y as OPJ_UINT32
        }
        /* ----- */
        p_j2k.decoder().m_discard_tiles = true;
        ret = opj_j2k_update_image_dimensions(p_image, p_manager);
        if ret != 0 {
            event_msg!(
                p_manager,
                EVT_INFO,
                "Setting decoding area to %d,%d,%d,%d\n",
                p_image.x0,
                p_image.y0,
                p_image.x1,
                p_image.y1,
            );
        }
        ret
    }
}

impl opj_j2k {
    pub fn new(m_is_decoder: i32) -> Self {
        Self {
            m_is_decoder,
            // `J2kSpecificParam` holds `Vec` fields; `zeroed()` was invalid and broke encoder `Vec::clear`.
            m_specific_param: if m_is_decoder != 0 {
                J2kSpecificParam::Decoder(opj_j2k_dec_t::default())
            } else {
                J2kSpecificParam::Encoder(opj_j2k_enc_t::default())
            },
            m_private_image: None,
            m_output_image: None,
            m_cp: opj_cp::default(),
            cstr_index: None,
            m_current_tile_number: 0,
            m_tcd: opj_tcd::new(m_is_decoder != 0),
            ihdr_w: 0,
            ihdr_h: 0,
            dump_state: 0,
        }
    }
}

pub(crate) fn opj_j2k_create_decompress() -> Option<opj_j2k> {
    let mut l_j2k = opj_j2k::new(1);
    // m_cp already defaults to CpSpecificParam::Decoder
    /* in the absence of JP2 boxes, consider different bit depth / sign */
    /* per component is allowed */
    l_j2k.m_cp.allow_different_bit_depth_sign = true;
    /* Default to using strict mode. */
    l_j2k.m_cp.strict = 1i32;
    l_j2k.decoder().m_default_tcp = Some(Box::new(opj_tcp_t::default()));
    l_j2k.decoder().m_header_data.resize(1000usize, 0);
    if l_j2k.decoder().m_header_data.is_empty() {
        return None;
    }
    l_j2k.decoder().m_header_data_size = 1000 as OPJ_UINT32;
    l_j2k.decoder().m_tile_ind_to_dec = -(1i32);
    l_j2k.decoder().m_last_sot_read_pos = 0 as OPJ_OFF_T;
    /* codestream index creation */
    l_j2k.cstr_index = opj_j2k_create_cstr_index_owned();
    if l_j2k.cstr_index.is_none() {
        return None;
    }
    Some(l_j2k)
}
/* *
 * Reads the tiles.
 */

/* *
 * Sets up the procedures to do on decoding data. Developers wanting to extend the library can add their own reading procedures.
 */

/*
 * Read and decode one tile.
 */

/* *
 * Sets up the procedures to do on decoding one tile. Developers wanting to extend the library can add their own reading procedures.
 */

pub(crate) fn opj_j2k_decode(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_image: &mut opj_image,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        /* Heuristics to detect sequence opj_read_header(), opj_set_decoded_resolution_factor() */
        /* and finally opj_decode_image() without manual setting of comps[].factor */
        /* We could potentially always execute it, if we don't allow people to do */
        /* opj_read_header(), modify x0,y0,x1,y1 of returned image an call opj_decode_image() */
        if p_j2k.m_cp.m_specific_param.dec().m_reduce > 0u32
            && p_j2k.m_private_image.is_some()
            && p_j2k.private_image().numcomps > 0u32
            && (*p_j2k.private_image().comps.offset(0)).factor
                == p_j2k.m_cp.m_specific_param.dec().m_reduce
            && p_image.numcomps > 0u32
            && (*p_image.comps.offset(0)).factor == 0u32
            && !(*p_image.comps.offset(0)).has_data()
        {
            let mut it_comp: OPJ_UINT32 = 0;
            /* Update the comps[].factor member of the output image with the one */
            /* of m_reduce */
            it_comp = 0 as OPJ_UINT32;
            while it_comp < p_image.numcomps {
                (*p_image.comps.offset(it_comp as isize)).factor =
                    p_j2k.m_cp.m_specific_param.dec().m_reduce;
                it_comp += 1;
            }
            if opj_j2k_update_image_dimensions(p_image, p_manager) == 0 {
                return 0i32;
            }
        }
        if p_j2k.m_output_image.is_none() {
            p_j2k.m_output_image = Some(opj_image::new());
            if p_j2k.m_output_image.is_none() {
                return 0i32;
            }
        }
        opj_copy_image_header(p_image, p_j2k.output_image_mut());
        /* customization of the decoding */
        let mut procedure_list = opj_j2k_proc_list_t::new();
        if opj_j2k_setup_decoding(p_j2k, &mut procedure_list, p_manager) == 0 {
            return 0i32;
        }
        /* Decode the codestream */
        if opj_j2k_exec(p_j2k, &mut procedure_list, p_stream, p_manager) == 0 {
            p_j2k.m_private_image = None; // drop + release
            return 0i32;
        }
        /* Move data and copy one information from codec to output image*/
        opj_j2k_move_data_from_codec_to_output_image(p_j2k, p_image)
    }
}

pub(crate) fn opj_j2k_get_tile(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_image: &mut opj_image,
    mut p_manager: &mut opj_event_mgr,
    mut tile_index: OPJ_UINT32,
) -> OPJ_BOOL {
    unsafe {
        let mut compno: OPJ_UINT32 = 0;
        let mut l_tile_x: OPJ_UINT32 = 0;
        let mut l_tile_y: OPJ_UINT32 = 0;
        let mut l_img_comp = std::ptr::null_mut::<opj_image_comp_t>();
        if p_image.numcomps < p_j2k.private_image().numcomps {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Image has less components than codestream.\n",
            );
            return 0i32;
        }
        if tile_index >= p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th) {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Tile index provided by the user is incorrect %d (max = %d) \n",
                tile_index,
                p_j2k.m_cp.tw.wrapping_mul(p_j2k.m_cp.th).wrapping_sub(1u32),
            );
            return 0i32;
        }
        /* Compute the dimension of the desired tile*/
        l_tile_x = tile_index.wrapping_rem(p_j2k.m_cp.tw);
        l_tile_y = tile_index.wrapping_div(p_j2k.m_cp.tw);
        p_image.x0 = l_tile_x
            .wrapping_mul(p_j2k.m_cp.tdx)
            .wrapping_add(p_j2k.m_cp.tx0);
        if p_image.x0 < p_j2k.private_image().x0 {
            p_image.x0 = p_j2k.private_image().x0
        }
        p_image.x1 = l_tile_x
            .wrapping_add(1u32)
            .wrapping_mul(p_j2k.m_cp.tdx)
            .wrapping_add(p_j2k.m_cp.tx0);
        if p_image.x1 > p_j2k.private_image().x1 {
            p_image.x1 = p_j2k.private_image().x1
        }
        p_image.y0 = l_tile_y
            .wrapping_mul(p_j2k.m_cp.tdy)
            .wrapping_add(p_j2k.m_cp.ty0);
        if p_image.y0 < p_j2k.private_image().y0 {
            p_image.y0 = p_j2k.private_image().y0
        }
        p_image.y1 = l_tile_y
            .wrapping_add(1u32)
            .wrapping_mul(p_j2k.m_cp.tdy)
            .wrapping_add(p_j2k.m_cp.ty0);
        if p_image.y1 > p_j2k.private_image().y1 {
            p_image.y1 = p_j2k.private_image().y1
        }

        l_img_comp = p_image.comps;
        compno = 0 as OPJ_UINT32;
        while compno < p_j2k.private_image().numcomps {
            let mut l_comp_x1: OPJ_INT32 = 0;
            let mut l_comp_y1: OPJ_INT32 = 0;

            (*l_img_comp).factor = (*p_j2k.private_image().comps.offset(compno as isize)).factor;

            (*l_img_comp).x0 = opj_uint_ceildiv(p_image.x0, (*l_img_comp).dx);
            (*l_img_comp).y0 = opj_uint_ceildiv(p_image.y0, (*l_img_comp).dy);
            l_comp_x1 = opj_int_ceildiv(p_image.x1 as OPJ_INT32, (*l_img_comp).dx as OPJ_INT32);
            l_comp_y1 = opj_int_ceildiv(p_image.y1 as OPJ_INT32, (*l_img_comp).dy as OPJ_INT32);

            (*l_img_comp).w = (opj_int_ceildivpow2(l_comp_x1, (*l_img_comp).factor as OPJ_INT32)
                - opj_int_ceildivpow2(
                    (*l_img_comp).x0 as OPJ_INT32,
                    (*l_img_comp).factor as OPJ_INT32,
                )) as OPJ_UINT32;
            (*l_img_comp).h = (opj_int_ceildivpow2(l_comp_y1, (*l_img_comp).factor as OPJ_INT32)
                - opj_int_ceildivpow2(
                    (*l_img_comp).y0 as OPJ_INT32,
                    (*l_img_comp).factor as OPJ_INT32,
                )) as OPJ_UINT32;
            l_img_comp = l_img_comp.offset(1);
            compno += 1;
        }
        if p_image.numcomps > p_j2k.private_image().numcomps {
            /* Can happen when calling repeatdly opj_get_decoded_tile() on an
             * image with a color palette, where color palette expansion is done
             * later in jp2.c */
            compno = p_j2k.private_image().numcomps;
            while compno < p_image.numcomps {
                (*p_image.comps.offset(compno as isize)).clear_data();
                compno += 1;
            }
            p_image.numcomps = p_j2k.private_image().numcomps
        }
        /* Destroy the previous output image*/
        if p_j2k.m_output_image.is_some() {
            drop(p_j2k.m_output_image.take());
        }
        /* Create the output image from the information previously computed*/
        p_j2k.m_output_image = Some(opj_image::new());
        if p_j2k.m_output_image.is_none() {
            return 0i32;
        }
        opj_copy_image_header(p_image, p_j2k.output_image_mut());
        p_j2k.decoder().m_tile_ind_to_dec = tile_index as OPJ_INT32;
        let mut procedure_list = opj_j2k_proc_list_t::new();
        /* customization of the decoding */
        if opj_j2k_setup_decoding_tile(p_j2k, &mut procedure_list, p_manager) == 0 {
            return 0i32;
        }
        /* Decode the codestream */
        if opj_j2k_exec(p_j2k, &mut procedure_list, p_stream, p_manager) == 0 {
            p_j2k.m_private_image = None; // drop + release
            return 0i32;
        }
        /* Move data and copy one information from codec to output image*/
        opj_j2k_move_data_from_codec_to_output_image(p_j2k, p_image)
    }
}

pub(crate) fn opj_j2k_set_decoded_resolution_factor(
    mut p_j2k: &mut opj_j2k,
    mut res_factor: OPJ_UINT32,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut it_comp: OPJ_UINT32 = 0;
        p_j2k.m_cp.m_specific_param.dec_mut().m_reduce = res_factor;
        if p_j2k.m_private_image.is_some()
            && !p_j2k.private_image().comps.is_null()
            && p_j2k.decoder().m_default_tcp.is_some()
            && !p_j2k
                .decoder()
                .m_default_tcp
                .as_ref()
                .unwrap()
                .tccps
                .is_empty()
        {
            it_comp = 0 as OPJ_UINT32;
            while it_comp < p_j2k.private_image().numcomps {
                let mut max_res = p_j2k.decoder().m_default_tcp.as_ref().unwrap().tccps
                    [it_comp as usize]
                    .numresolutions;
                if res_factor >= max_res {
                    event_msg!(
            p_manager,
            EVT_ERROR,
            "Resolution factor is greater than the maximum resolution in the component.\n",
          );
                    return 0i32;
                }
                (*p_j2k.private_image().comps.offset(it_comp as isize)).factor = res_factor;
                it_comp += 1;
            }
            return 1i32;
        }
        0i32
    }
}

pub(crate) fn opj_j2k_encoder_set_extra_options(
    p_j2k: &mut opj_j2k,
    options: &[&str],
    p_manager: &mut opj_event_mgr,
) -> bool {
    for option in options {
        if option.starts_with("PLT=") {
            if *option == "PLT=YES" {
                p_j2k.encoder().m_PLT = 1i32
            } else if *option == "PLT=NO" {
                p_j2k.encoder().m_PLT = 0i32
            } else {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Invalid value for option: %s.\n",
                    *option,
                );
                return false;
            }
        } else if option.starts_with("TLM=") {
            if *option == "TLM=YES" {
                p_j2k.encoder().m_TLM = 1i32
            } else if *option == "TLM=NO" {
                p_j2k.encoder().m_TLM = 0i32
            } else {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Invalid value for option: %s.\n",
                    *option,
                );
                return false;
            }
        } else if option.starts_with("GUARD_BITS=") {
            let nb_comps = p_j2k.encoder().m_nb_comps;
            let mut cp = &mut p_j2k.m_cp;
            let mut numgbits = option[11..].parse::<i32>().unwrap_or_default();
            if !(0..=7).contains(&numgbits) {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Invalid value for option: %s. Should be in [0,7]\n",
                    *option,
                );
                return false;
            }
            let nb_total_tiles = cp.tw.wrapping_mul(cp.th) as usize;
            for tileno in 0..nb_total_tiles {
                for i in 0..nb_comps as usize {
                    cp.tcps[tileno].tccps[i].numgbits = numgbits as OPJ_UINT32;
                }
            }
        } else {
            event_msg!(p_manager, EVT_ERROR, "Invalid option: %s.\n", *option);
            return false;
        }
    }
    true
}

pub(crate) fn opj_j2k_encode(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        let mut i: OPJ_UINT32 = 0;
        let mut j: OPJ_UINT32 = 0;
        let mut l_nb_tiles: OPJ_UINT32 = 0;
        let mut l_current_tile_size: OPJ_SIZE_T = 0;
        let mut l_current_data: Vec<u8> = Vec::new();
        let mut l_reuse_data = 0i32;
        /* preconditions */

        l_nb_tiles = p_j2k.m_cp.th.wrapping_mul(p_j2k.m_cp.tw);
        if l_nb_tiles == 1u32 {
            l_reuse_data = 1i32
        }
        i = 0 as OPJ_UINT32;
        while i < l_nb_tiles {
            if opj_j2k_pre_write_tile(p_j2k, i, p_stream, p_manager) == 0 {
                return 0i32;
            }
            /* if we only have one tile, then simply set tile component data equal to image component data */
            /* otherwise, allocate the data */
            j = 0 as OPJ_UINT32;
            while j < (*p_j2k.m_tcd.image).numcomps {
                let mut l_tilec = p_j2k.m_tcd.tcd_image.tiles.comps.offset(j as isize);
                if l_reuse_data != 0 {
                    let mut l_img_comp = (*p_j2k.m_tcd.image).comps.offset(j as isize);
                    (*l_tilec).data = (*l_img_comp).data_mut_ptr();
                    (*l_tilec).ownsData = 0i32
                } else if opj_alloc_tile_component_data(l_tilec) == 0 {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Error allocating tile component data.",
                    );
                    return 0i32;
                }
                j += 1;
            }
            l_current_tile_size = opj_tcd_get_encoder_input_buffer_size(&mut p_j2k.m_tcd);
            if l_reuse_data == 0 {
                if l_current_tile_size > l_current_data.len() {
                    l_current_data.resize(l_current_tile_size, 0);
                }
                /* copy image data (32 bit) to l_current_data as contiguous, all-component, zero offset buffer */
                /* 32 bit components @ 8 bit precision get converted to 8 bit */
                /* 32 bit components @ 16 bit precision get converted to 16 bit */
                let p_data = &mut l_current_data[..l_current_tile_size];
                opj_j2k_get_tile_data(&mut p_j2k.m_tcd, p_data);
                /* now copy this data into the tile component */
                if opj_tcd_copy_tile_data(&mut p_j2k.m_tcd, p_data) == 0 {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Size mismatch between tile data and sent data.",
                    );
                    return 0i32;
                }
            }
            if opj_j2k_post_write_tile(p_j2k, p_stream, p_manager) == 0 {
                return 0i32;
            }
            i += 1;
        }
        1i32
    }
}

pub(crate) fn opj_j2k_end_compress(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut procedure_list = opj_j2k_proc_list_t::new();
    /* customization of the encoding */
    if opj_j2k_setup_end_compress(p_j2k, &mut procedure_list, p_manager) == 0 {
        return 0i32;
    }
    if opj_j2k_exec(p_j2k, &mut procedure_list, p_stream, p_manager) == 0 {
        return 0i32;
    }
    1i32
}

pub(crate) fn opj_j2k_start_compress(
    mut p_j2k: &mut opj_j2k,
    mut p_stream: &mut Stream,
    mut p_image: &mut opj_image,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    let mut validation_list = opj_j2k_proc_list_t::new();
    let mut procedure_list = opj_j2k_proc_list_t::new();
    /* preconditions */

    unsafe {
        p_j2k.m_private_image = Some(opj_image::new());
        if p_j2k.m_private_image.is_none() {
            event_msg!(p_manager, EVT_ERROR, "Failed to allocate image header.",);
            return 0i32;
        }
        opj_copy_image_header(p_image, p_j2k.private_image_mut());
        /* TODO_MSD: Find a better way */
        if !p_image.comps.is_null() {
            let mut it_comp: OPJ_UINT32 = 0;
            it_comp = 0 as OPJ_UINT32;
            while it_comp < p_image.numcomps {
                if (*p_image.comps.offset(it_comp as isize)).has_data() {
                    let data = (*p_image.comps.offset(it_comp as isize)).take_data();
                    (*p_j2k.private_image().comps.offset(it_comp as isize)).set_data_vec(data);
                }
                it_comp += 1;
            }
        }
        /* customization of the validation */
        if opj_j2k_setup_encoding_validation(p_j2k, &mut validation_list, p_manager) == 0 {
            return 0i32;
        }
        /* validation of the parameters codec */
        if opj_j2k_exec(p_j2k, &mut validation_list, p_stream, p_manager) == 0 {
            return 0i32;
        }
        /* customization of the encoding */
        if opj_j2k_setup_header_writing(p_j2k, &mut procedure_list, p_manager) == 0 {
            return 0i32;
        }
        /* write header */
        if opj_j2k_exec(p_j2k, &mut procedure_list, p_stream, p_manager) == 0 {
            return 0i32;
        }
        1i32
    }
}

pub(super) fn opj_get_tile_dimensions(
    mut l_image: &mut opj_image,
    mut l_tilec: &opj_tcd_tilecomp_t,
    mut l_img_comp: &opj_image_comp_t,
    mut l_size_comp: *mut OPJ_UINT32,
    mut l_width: *mut OPJ_UINT32,
    mut l_height: *mut OPJ_UINT32,
    mut l_offset_x: *mut OPJ_UINT32,
    mut l_offset_y: *mut OPJ_UINT32,
    mut l_image_width: *mut OPJ_UINT32,
    mut l_stride: *mut OPJ_UINT32,
    mut l_tile_offset: *mut OPJ_UINT32,
) {
    unsafe {
        let mut l_remaining: OPJ_UINT32 = 0;
        *l_size_comp = (*l_img_comp).prec >> 3i32;
        l_remaining = (*l_img_comp).prec & 7u32;
        if l_remaining != 0 {
            *l_size_comp = (*l_size_comp as core::ffi::c_uint).wrapping_add(1u32) as OPJ_UINT32
        }
        if *l_size_comp == 3u32 {
            *l_size_comp = 4 as OPJ_UINT32
        }

        *l_width = ((*l_tilec).x1 - (*l_tilec).x0) as OPJ_UINT32;
        *l_height = ((*l_tilec).y1 - (*l_tilec).y0) as OPJ_UINT32;
        *l_offset_x = opj_uint_ceildiv((*l_image).x0, (*l_img_comp).dx);
        *l_offset_y = opj_uint_ceildiv((*l_image).y0, (*l_img_comp).dy);
        *l_image_width = opj_uint_ceildiv((*l_image).x1 - (*l_image).x0, (*l_img_comp).dx);
        *l_stride = (*l_image_width).wrapping_sub(*l_width);
        *l_tile_offset = ((*l_tilec).x0 as OPJ_UINT32)
            .wrapping_sub(*l_offset_x)
            .wrapping_add(
                ((*l_tilec).y0 as OPJ_UINT32)
                    .wrapping_sub(*l_offset_y)
                    .wrapping_mul(*l_image_width),
            );
    }
}

/* *
 * Sets up the validation ,i.e. adds the procedures to launch to make sure the codec parameters
 * are valid. Developers wanting to extend the library can add their own validation procedures.
 */

/* *
 * Sets up the validation ,i.e. adds the procedures to launch to make sure the codec parameters
 * are valid. Developers wanting to extend the library can add their own validation procedures.
 */

/* *
 * Sets up the procedures to do on writing header.
 * Developers wanting to extend the library can add their own writing procedures.
 */

/* *
 * Writes the updated tlm.
 *
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/

/* *
 * Ends the encoding, i.e. frees memory.
 *
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/

/* *
 * Destroys the memory associated with the decoding of headers.
 */
/* *
 * Destroys the memory associated with the decoding of headers.
 */

/* *
 * Inits the Info
 *
 * @param       p_stream                the stream to write data to.
 * @param       p_j2k                   J2K codec.
 * @param       p_manager               the user event manager.
*/

/* *
 * Creates a tile-coder encoder.
 *
 * @param       p_stream                        the stream to write data to.
 * @param       p_j2k                           J2K codec.
 * @param       p_manager                   the user event manager.
*/

pub(crate) fn opj_j2k_write_tile(
    mut p_j2k: &mut opj_j2k,
    mut p_tile_index: OPJ_UINT32,
    mut p_data: &[u8],
    mut p_stream: &mut Stream,
    mut p_manager: &mut opj_event_mgr,
) -> OPJ_BOOL {
    unsafe {
        if opj_j2k_pre_write_tile(p_j2k, p_tile_index, p_stream, p_manager) == 0 {
            event_msg!(
                p_manager,
                EVT_ERROR,
                "Error while opj_j2k_pre_write_tile with tile index = %d\n",
                p_tile_index,
            );
            return 0i32;
        } else {
            let mut j: OPJ_UINT32 = 0;
            /* Allocate data */
            j = 0 as OPJ_UINT32;
            while j < (*p_j2k.m_tcd.image).numcomps {
                let mut l_tilec = p_j2k.m_tcd.tcd_image.tiles.comps.offset(j as isize);
                if opj_alloc_tile_component_data(l_tilec) == 0 {
                    event_msg!(
                        p_manager,
                        EVT_ERROR,
                        "Error allocating tile component data.",
                    );
                    return 0i32;
                }
                j += 1;
            }
            /* now copy data into the tile component */
            if opj_tcd_copy_tile_data(&mut p_j2k.m_tcd, p_data) == 0 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Size mismatch between tile data and sent data.",
                );
                return 0i32;
            }
            if opj_j2k_post_write_tile(p_j2k, p_stream, p_manager) == 0 {
                event_msg!(
                    p_manager,
                    EVT_ERROR,
                    "Error while opj_j2k_post_write_tile with tile index = %d\n",
                    p_tile_index,
                );
                return 0i32;
            }
        }
        1i32
    }
}
