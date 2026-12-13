struct In {
    inp: array<vec4<f32>>,
}

struct Out {
    outp: array<vec4<f32>>,
}

struct ocio_gamut_cusp_table_0_hues_array_buf {
    ocio_gamut_cusp_table_0_hues_array: array<f32>,
}

@group(0) @binding(0)
var<storage> global: In;
@group(0) @binding(1)
var<storage, read_write> global_1: Out;
@group(0) @binding(2)
var ocio_reach_m_table_0_t: texture_2d<f32>;
@group(0) @binding(3)
var ocio_reach_m_table_0_s: sampler;
@group(0) @binding(4)
var ocio_gamut_cusp_table_0_t: texture_2d<f32>;
@group(0) @binding(5)
var ocio_gamut_cusp_table_0_s: sampler;
@group(0) @binding(6)
var<storage> global_2: ocio_gamut_cusp_table_0_hues_array_buf;
var<private> gl_GlobalInvocationID_1: vec3<u32>;

fn ocio_reach_m_table_0_sample(h: f32) -> f32 {
    var h_1: f32;
    var i_base: f32;
    var i_lo: f32;
    var i_hi: f32;
    var lo: f32;
    var hi: f32;
    var t: f32;

    h_1 = h;
    let _e12 = h_1;
    i_base = floor(_e12);
    let _e15 = i_base;
    i_lo = (_e15 + 1f);
    let _e20 = i_lo;
    i_hi = (_e20 + 1f);
    let _e24 = i_lo;
    let _e33 = textureSampleLevel(ocio_reach_m_table_0_t, ocio_reach_m_table_0_s, vec2<f32>(((_e24 + 0.5f) / 363f), 0f), 0f);
    lo = _e33.x;
    let _e36 = i_hi;
    let _e45 = textureSampleLevel(ocio_reach_m_table_0_t, ocio_reach_m_table_0_s, vec2<f32>(((_e36 + 0.5f) / 363f), 0.5f), 0f);
    hi = _e45.x;
    let _e48 = h_1;
    let _e49 = i_base;
    t = (_e48 - _e49);
    let _e52 = lo;
    let _e53 = hi;
    let _e54 = t;
    return mix(_e52, _e53, _e54);
}

fn ocio_tonescale_fwd0_(J: f32) -> f32 {
    var J_1: f32;
    var A: f32;
    var Y: f32;
    var f: f32;
    var Y_ts: f32;
    var F_L_Y: f32;
    var J_ts: f32;

    J_1 = J;
    let _e13 = J_1;
    A = (0.032368027f * pow((abs(_e13) * 0.01f), 0.87946415f));
    let _e22 = A;
    let _e25 = A;
    Y = pow(((27.13f * _e22) / (1f - _e25)), 2.3809524f);
    let _e32 = Y;
    let _e33 = Y;
    f = (1.0471038f * pow((_e32 / (_e33 + 0.7300921f)), 1.15f));
    let _e42 = f;
    let _e43 = f;
    let _e45 = f;
    Y_ts = max(0f, ((_e42 * _e43) / (_e45 + 0.04f)));
    let _e52 = Y_ts;
    F_L_Y = pow((0.7937006f * _e52), 0.42f);
    let _e58 = F_L_Y;
    let _e60 = F_L_Y;
    J_ts = (100f * pow(((_e58 / (27.13f + _e60)) * 30.894686f), 1.137056f));
    let _e69 = J_1;
    let _e71 = J_ts;
    return (sign(_e69) * _e71);
}

fn ocio_toe_fwd0_(x: f32, limit: f32, k1_in: f32, k2_in: f32) -> f32 {
    var x_1: f32;
    var limit_1: f32;
    var k1_in_1: f32;
    var k2_in_1: f32;
    var k2_: f32;
    var k1_: f32;
    var k3_: f32;
    var local: f32;

    x_1 = x;
    limit_1 = limit;
    k1_in_1 = k1_in;
    k2_in_1 = k2_in;
    let _e18 = k2_in_1;
    k2_ = max(_e18, 0.001f);
    let _e22 = k1_in_1;
    let _e23 = k1_in_1;
    let _e25 = k2_;
    let _e26 = k2_;
    k1_ = sqrt(((_e22 * _e23) + (_e25 * _e26)));
    let _e31 = limit_1;
    let _e32 = k1_;
    let _e34 = limit_1;
    let _e35 = k2_;
    k3_ = ((_e31 + _e32) / (_e34 + _e35));
    let _e39 = x_1;
    let _e40 = limit_1;
    if (_e39 > _e40) {
        let _e42 = x_1;
        local = _e42;
    } else {
        let _e44 = k3_;
        let _e45 = x_1;
        let _e47 = k1_;
        let _e49 = k3_;
        let _e50 = x_1;
        let _e52 = k1_;
        let _e54 = k3_;
        let _e55 = x_1;
        let _e57 = k1_;
        let _e61 = k2_;
        let _e63 = k3_;
        let _e65 = x_1;
        local = (0.5f * (((_e44 * _e45) - _e47) + sqrt(((((_e49 * _e50) - _e52) * ((_e54 * _e55) - _e57)) + (((4f * _e61) * _e63) * _e65)))));
    }
    let _e72 = local;
    return _e72;
}

fn ocio_gamut_cusp_table_0_sample(h_2: f32) -> vec3<f32> {
    var h_3: f32;
    var i: i32;
    var i_lo_1: i32;
    var i_hi_1: i32;
    var hcur: f32;
    var lo_1: vec3<f32>;
    var hi_1: vec3<f32>;
    var t_1: f32;

    h_3 = h_2;
    let _e12 = h_3;
    i = (i32(_e12) + 1i);
    let _e19 = i;
    i_lo_1 = i32(max(0f, f32((_e19 + 0i))));
    let _e28 = i;
    i_hi_1 = i32(min(361f, f32((_e28 + 2i))));
    loop {
        let _e35 = i_lo_1;
        let _e38 = i_hi_1;
        if !(((_e35 + 1i) < _e38)) {
            break;
        }
        {
            let _e41 = i;
            let _e43 = global_2.ocio_gamut_cusp_table_0_hues_array[_e41];
            hcur = _e43;
            let _e45 = h_3;
            let _e46 = hcur;
            if (_e45 > _e46) {
                {
                    let _e48 = i;
                    i_lo_1 = _e48;
                }
            } else {
                {
                    let _e49 = i;
                    i_hi_1 = _e49;
                }
            }
            let _e50 = i_lo_1;
            let _e51 = i_hi_1;
            i = ((_e50 + _e51) / 2i);
        }
    }
    let _e55 = i_hi_1;
    let _e67 = textureSampleLevel(ocio_gamut_cusp_table_0_t, ocio_gamut_cusp_table_0_s, vec2<f32>((((f32(_e55) - 1f) + 0.5f) / 363f), 0.5f), 0f);
    lo_1 = _e67.xyz;
    let _e70 = i_hi_1;
    let _e80 = textureSampleLevel(ocio_gamut_cusp_table_0_t, ocio_gamut_cusp_table_0_s, vec2<f32>(((f32(_e70) + 0.5f) / 363f), 0.5f), 0f);
    hi_1 = _e80.xyz;
    let _e83 = h_3;
    let _e84 = i_hi_1;
    let _e88 = global_2.ocio_gamut_cusp_table_0_hues_array[(_e84 - 1i)];
    let _e90 = i_hi_1;
    let _e92 = global_2.ocio_gamut_cusp_table_0_hues_array[_e90];
    let _e93 = i_hi_1;
    let _e97 = global_2.ocio_gamut_cusp_table_0_hues_array[(_e93 - 1i)];
    t_1 = ((_e83 - _e88) / (_e92 - _e97));
    let _e101 = lo_1;
    let _e102 = hi_1;
    let _e103 = t_1;
    return mix(_e101, _e102, vec3(_e103));
}

fn ocio_get_focus_gain0_(J_2: f32, cuspJ: f32) -> f32 {
    var J_3: f32;
    var cuspJ_1: f32;
    var thr: f32;
    var gain: f32;

    J_3 = J_2;
    cuspJ_1 = cuspJ;
    let _e14 = cuspJ_1;
    thr = mix(_e14, 100f, 0.3f);
    let _e19 = J_3;
    let _e20 = thr;
    if (_e19 > _e20) {
        {
            let _e23 = thr;
            let _e27 = J_3;
            gain = ((100f - _e23) / max(0.0001f, (100f - _e27)));
            let _e32 = gain;
            gain = (log(_e32) / 2.3025851f);
            let _e37 = gain;
            let _e38 = gain;
            return ((_e37 * _e38) + 1f);
        }
    } else {
        {
            return 1f;
        }
    }
}

fn ocio_solve_J_intersect0_(J_4: f32, M: f32, focusJ: f32, slope_gain: f32) -> f32 {
    var J_5: f32;
    var M_1: f32;
    var focusJ_1: f32;
    var slope_gain_1: f32;
    var M_scaled: f32;
    var a: f32;
    var b: f32;
    var c: f32;
    var det: f32;
    var root: f32;
    var b_1: f32;
    var c_1: f32;
    var det_1: f32;
    var root_1: f32;

    J_5 = J_4;
    M_1 = M;
    focusJ_1 = focusJ;
    slope_gain_1 = slope_gain;
    let _e18 = M_1;
    let _e19 = slope_gain_1;
    M_scaled = (_e18 / _e19);
    let _e22 = M_scaled;
    let _e23 = focusJ_1;
    a = (_e22 / _e23);
    let _e26 = J_5;
    let _e27 = focusJ_1;
    if (_e26 < _e27) {
        {
            let _e30 = M_scaled;
            b = (1f - _e30);
            let _e33 = J_5;
            c = -(_e33);
            let _e36 = b;
            let _e37 = b;
            let _e40 = a;
            let _e42 = c;
            det = ((_e36 * _e37) - ((4f * _e40) * _e42));
            let _e46 = det;
            root = sqrt(_e46);
            let _e51 = c;
            let _e53 = b;
            let _e54 = root;
            return ((-2f * _e51) / (_e53 + _e54));
        }
    } else {
        {
            let _e58 = M_scaled;
            let _e61 = a;
            b_1 = -(((1f + _e58) + (100f * _e61)));
            let _e67 = M_scaled;
            let _e69 = J_5;
            c_1 = ((100f * _e67) + _e69);
            let _e72 = b_1;
            let _e73 = b_1;
            let _e76 = a;
            let _e78 = c_1;
            det_1 = ((_e72 * _e73) - ((4f * _e76) * _e78));
            let _e82 = det_1;
            root_1 = sqrt(_e82);
            let _e87 = c_1;
            let _e89 = b_1;
            let _e90 = root_1;
            return ((-2f * _e87) / (_e89 - _e90));
        }
    }
}

fn ocio_find_gamut_boundary_intersection0_(JM_cusp: vec2<f32>, gamma_top_inv: f32, gamma_bottom_inv: f32, J_intersect_source: f32, J_intersect_cusp: f32, slope: f32) -> f32 {
    var JM_cusp_1: vec2<f32>;
    var gamma_top_inv_1: f32;
    var gamma_bottom_inv_1: f32;
    var J_intersect_source_1: f32;
    var J_intersect_cusp_1: f32;
    var slope_1: f32;
    var M_boundary_lower: f32;
    var M_boundary_upper: f32;
    var smin: f32 = 0f;
    var a_1: f32;
    var b_2: f32;
    var s: f32;
    var h_4: f32;

    JM_cusp_1 = JM_cusp;
    gamma_top_inv_1 = gamma_top_inv;
    gamma_bottom_inv_1 = gamma_bottom_inv;
    J_intersect_source_1 = J_intersect_source;
    J_intersect_cusp_1 = J_intersect_cusp;
    slope_1 = slope;
    let _e22 = J_intersect_cusp_1;
    let _e23 = J_intersect_source_1;
    let _e24 = J_intersect_cusp_1;
    let _e26 = gamma_bottom_inv_1;
    let _e29 = JM_cusp_1;
    let _e31 = JM_cusp_1;
    let _e34 = slope_1;
    M_boundary_lower = ((_e22 * pow((_e23 / _e24), _e26)) / ((_e29.x / _e31.y) - _e34));
    let _e38 = JM_cusp_1;
    let _e41 = J_intersect_cusp_1;
    let _e45 = J_intersect_source_1;
    let _e48 = J_intersect_cusp_1;
    let _e51 = gamma_top_inv_1;
    let _e54 = slope_1;
    let _e55 = JM_cusp_1;
    let _e60 = JM_cusp_1;
    M_boundary_upper = (((_e38.y * (100f - _e41)) * pow(((100f - _e45) / (100f - _e48)), _e51)) / (((_e54 * _e55.y) + 100f) - _e60.x));
    {
        let _e67 = M_boundary_lower;
        a_1 = _e67;
        let _e69 = M_boundary_upper;
        b_2 = _e69;
        let _e72 = JM_cusp_1;
        s = (0.12f * _e72.y);
        let _e76 = s;
        let _e77 = a_1;
        let _e78 = b_2;
        let _e84 = s;
        h_4 = (max((_e76 - abs((_e77 - _e78))), 0f) / _e84);
        let _e87 = a_1;
        let _e88 = b_2;
        let _e90 = h_4;
        let _e91 = h_4;
        let _e93 = h_4;
        let _e95 = s;
        smin = (min(_e87, _e88) - ((((_e90 * _e91) * _e93) * _e95) * 0.16666667f));
    }
    let _e100 = smin;
    return _e100;
}

fn ocio_remap_M_fwd0_(M_2: f32, gamut_boundary_M: f32, reach_boundary_M: f32) -> f32 {
    var M_3: f32;
    var gamut_boundary_M_1: f32;
    var reach_boundary_M_1: f32;
    var boundary_ratio: f32;
    var proportion: f32;
    var threshold: f32;
    var m_offset: f32;
    var gamut_offset: f32;
    var reach_offset: f32;
    var scale: f32;
    var nd: f32;

    M_3 = M_2;
    gamut_boundary_M_1 = gamut_boundary_M;
    reach_boundary_M_1 = reach_boundary_M;
    let _e16 = gamut_boundary_M_1;
    let _e17 = reach_boundary_M_1;
    boundary_ratio = (_e16 / _e17);
    let _e20 = boundary_ratio;
    proportion = max(_e20, 0.75f);
    let _e24 = proportion;
    let _e25 = gamut_boundary_M_1;
    threshold = (_e24 * _e25);
    let _e28 = proportion;
    let _e31 = M_3;
    let _e32 = threshold;
    if ((_e28 >= 1f) || (_e31 <= _e32)) {
        {
            let _e35 = M_3;
            return _e35;
        }
    }
    let _e36 = M_3;
    let _e37 = threshold;
    m_offset = (_e36 - _e37);
    let _e40 = gamut_boundary_M_1;
    let _e41 = threshold;
    gamut_offset = (_e40 - _e41);
    let _e44 = reach_boundary_M_1;
    let _e45 = threshold;
    reach_offset = (_e44 - _e45);
    let _e48 = reach_offset;
    let _e49 = reach_offset;
    let _e50 = gamut_offset;
    scale = (_e48 / ((_e49 / _e50) - 1f));
    let _e56 = m_offset;
    let _e57 = scale;
    nd = (_e56 / _e57);
    let _e60 = threshold;
    let _e61 = scale;
    let _e62 = nd;
    let _e65 = nd;
    return (_e60 + ((_e61 * _e62) / (1f + _e65)));
}

fn ocio_gamut_compress0_(JMh: vec3<f32>, Jx: f32, JMGcusp: vec3<f32>, reachMaxM: f32) -> vec3<f32> {
    var JMh_1: vec3<f32>;
    var Jx_1: f32;
    var JMGcusp_1: vec3<f32>;
    var reachMaxM_1: f32;
    var J_6: f32;
    var M_4: f32;
    var h_5: f32;
    var JMcusp: vec2<f32>;
    var focusJ_2: f32;
    var slope_gain_2: f32;
    var J_intersect_source_2: f32;
    var local_1: f32;
    var gamut_slope: f32;
    var gamma_top_inv_2: f32;
    var gamma_bottom_inv_2: f32 = 0.877193f;
    var J_intersect_cusp_2: f32;
    var gamutBoundaryM: f32;
    var reachBoundaryM: f32;
    var remapped_M: f32;
    var remapped_J: f32;

    JMh_1 = JMh;
    Jx_1 = Jx;
    JMGcusp_1 = JMGcusp;
    reachMaxM_1 = reachMaxM;
    let _e18 = JMh_1;
    J_6 = _e18.x;
    let _e21 = JMh_1;
    M_4 = _e21.y;
    let _e24 = JMh_1;
    h_5 = _e24.z;
    let _e27 = M_4;
    let _e30 = J_6;
    if ((_e27 <= 0f) || (_e30 > 100f)) {
        {
            let _e34 = J_6;
            let _e36 = h_5;
            return vec3<f32>(_e34, 0f, _e36);
        }
    } else {
        {
            let _e38 = JMGcusp_1;
            JMcusp = _e38.xy;
            let _e41 = JMcusp;
            let _e46 = JMcusp;
            focusJ_2 = mix(_e41.x, 34.09654f, min(1f, (1.3f - (_e46.x / 100f))));
            let _e55 = Jx_1;
            let _e56 = JMcusp;
            let _e58 = ocio_get_focus_gain0_(_e55, _e56.x);
            slope_gain_2 = (135f * _e58);
            let _e61 = JMh_1;
            let _e63 = JMh_1;
            let _e65 = focusJ_2;
            let _e66 = slope_gain_2;
            let _e67 = ocio_solve_J_intersect0_(_e61.x, _e63.y, _e65, _e66);
            J_intersect_source_2 = _e67;
            let _e69 = J_intersect_source_2;
            let _e70 = focusJ_2;
            if (_e69 < _e70) {
                let _e72 = J_intersect_source_2;
                local_1 = _e72;
            } else {
                let _e74 = J_intersect_source_2;
                local_1 = (100f - _e74);
            }
            let _e77 = local_1;
            gamut_slope = _e77;
            let _e79 = gamut_slope;
            let _e80 = J_intersect_source_2;
            let _e81 = focusJ_2;
            let _e84 = focusJ_2;
            let _e85 = slope_gain_2;
            gamut_slope = ((_e79 * (_e80 - _e81)) / (_e84 * _e85));
            let _e88 = JMGcusp_1;
            gamma_top_inv_2 = _e88.z;
            let _e93 = JMcusp;
            let _e95 = JMcusp;
            let _e97 = focusJ_2;
            let _e98 = slope_gain_2;
            let _e99 = ocio_solve_J_intersect0_(_e93.x, _e95.y, _e97, _e98);
            J_intersect_cusp_2 = _e99;
            let _e101 = JMcusp;
            let _e102 = gamma_top_inv_2;
            let _e103 = gamma_bottom_inv_2;
            let _e104 = J_intersect_source_2;
            let _e105 = J_intersect_cusp_2;
            let _e106 = gamut_slope;
            let _e107 = ocio_find_gamut_boundary_intersection0_(_e101, _e102, _e103, _e104, _e105, _e106);
            gamutBoundaryM = _e107;
            let _e109 = gamutBoundaryM;
            if (_e109 <= 0f) {
                {
                    let _e112 = J_6;
                    let _e114 = h_5;
                    return vec3<f32>(_e112, 0f, _e114);
                }
            }
            let _e117 = J_intersect_source_2;
            reachBoundaryM = (100f * pow((_e117 / 100f), 0.87946415f));
            let _e124 = reachBoundaryM;
            let _e126 = reachMaxM_1;
            let _e128 = gamut_slope;
            reachBoundaryM = (_e124 / ((100f / _e126) - _e128));
            let _e131 = M_4;
            let _e132 = gamutBoundaryM;
            let _e133 = reachBoundaryM;
            let _e134 = ocio_remap_M_fwd0_(_e131, _e132, _e133);
            remapped_M = _e134;
            let _e136 = J_intersect_source_2;
            let _e137 = remapped_M;
            let _e138 = gamut_slope;
            remapped_J = (_e136 + (_e137 * _e138));
            let _e142 = remapped_J;
            let _e143 = remapped_M;
            let _e144 = h_5;
            return vec3<f32>(_e142, _e143, _e144);
        }
    }
}

fn OCIOMain(inPixel: vec4<f32>) -> vec4<f32> {
    var inPixel_1: vec4<f32>;
    var outColor: vec4<f32>;
    var res: vec4<f32>;
    var tmp: vec4<f32>;
    var JMh_2: vec3<f32>;
    var Aab: vec3<f32>;
    var lms: vec3<f32>;
    var F_L_v: vec3<f32>;
    var rgb_a: vec3<f32>;
    var J_7: f32;
    var local_2: f32;
    var M_5: f32;
    var local_3: f32;
    var h_6: f32;
    var local_4: f32;
    var h_rad: f32;
    var cos_hr: f32;
    var sin_hr: f32;
    var J_ts_1: f32;
    var reachMaxM_2: f32;
    var J_8: f32;
    var M_6: f32;
    var h_7: f32;
    var M_cp: f32;
    var nJ: f32;
    var snJ: f32;
    var Mnorm: f32;
    var cos_hr2_: f32;
    var sin_hr2_: f32;
    var cos_hr3_: f32;
    var sin_hr3_: f32;
    var cosines: vec3<f32>;
    var cosine_weights: vec3<f32> = vec3<f32>(11.341322f, 16.469864f, 7.884218f);
    var sines: vec3<f32>;
    var sine_weights: vec3<f32> = vec3<f32>(14.665188f, -6.372578f, 9.194128f);
    var limit_2: f32;
    var JMGcusp_2: vec3<f32>;
    var JMh_3: vec3<f32>;
    var Aab_1: vec3<f32>;
    var rgb_a_1: vec3<f32>;
    var rgb_a_lim: vec3<f32>;
    var lms_1: vec3<f32>;
    var gamma: vec4<f32> = vec4<f32>(0.41666666f, 0.41666666f, 0.41666666f, 1f);
    var signcol: vec4<f32>;
    var res_1: vec4<f32>;

    inPixel_1 = inPixel;
    let _e12 = inPixel_1;
    outColor = _e12;
    {
        let _e14 = outColor;
        let _e20 = outColor;
        let _e22 = max(vec3<f32>(0f, 0f, 0f), _e20.xyz);
        outColor.x = _e22.x;
        outColor.y = _e22.y;
        outColor.z = _e22.z;
        let _e29 = outColor;
        let _e35 = outColor;
        let _e37 = min(vec3<f32>(1024f, 1024f, 1024f), _e35.xyz);
        outColor.x = _e37.x;
        outColor.y = _e37.y;
        outColor.z = _e37.z;
    }
    {
        let _e44 = outColor;
        let _e47 = outColor;
        let _e50 = outColor;
        let _e53 = outColor;
        res = vec4<f32>(_e44.x, _e47.y, _e50.z, _e53.w);
        let _e57 = res;
        tmp = _e57;
        let _e81 = tmp;
        res = (mat4x4<f32>(vec4<f32>(0.6954522f, 0.044794563f, -0.0055258824f, 0f), vec4<f32>(0.1406787f, 0.8596711f, 0.00402521f, 0f), vec4<f32>(0.16386907f, 0.09553432f, 1.0015007f, 0f), vec4<f32>(0f, 0f, 0f, 1f)) * _e81);
        let _e83 = outColor;
        let _e85 = res;
        let _e87 = res;
        let _e89 = res;
        let _e91 = vec3<f32>(_e85.x, _e87.y, _e89.z);
        outColor.x = _e91.x;
        outColor.y = _e91.y;
        outColor.z = _e91.z;
        let _e99 = res;
        outColor.w = _e99.w;
    }
    {
        {
            {
                let _e117 = outColor;
                lms = (mat3x3<f32>(vec3<f32>(0.44518104f, 0.12373415f, 0.011700726f), vec3<f32>(0.34964928f, 0.6136437f, 0.028060794f), vec3<f32>(-0.0011297333f, 0.05632281f, 0.7539391f)) * _e117.xyz);
                let _e121 = lms;
                F_L_v = pow(abs(_e121), vec3<f32>(0.42f, 0.42f, 0.42f));
                let _e129 = lms;
                let _e131 = F_L_v;
                let _e134 = F_L_v;
                rgb_a = ((sign(_e129) * _e131) / (vec3(27.13f) + _e134));
                let _e154 = rgb_a;
                Aab = (mat3x3<f32>(vec3<f32>(20.258808f, 15480f, 1720f), vec3<f32>(10.129404f, -16887.273f, 1720f), vec3<f32>(0.5064702f, 1407.2727f, -3440f)) * _e154.xyz);
            }
            {
                let _e157 = Aab;
                if (_e157.x <= 0f) {
                    {
                        let _e161 = JMh_2;
                        JMh_2.x = 0f;
                        JMh_2.y = 0f;
                        JMh_2.z = 0f;
                    }
                } else {
                    {
                        let _e171 = Aab;
                        J_7 = (100f * pow(_e171.x, 1.137056f));
                        let _e177 = J_7;
                        if (_e177 == 0f) {
                            local_2 = 0f;
                        } else {
                            let _e181 = Aab;
                            let _e183 = Aab;
                            let _e186 = Aab;
                            let _e188 = Aab;
                            local_2 = sqrt(((_e181.y * _e183.y) + (_e186.z * _e188.z)));
                        }
                        let _e194 = local_2;
                        M_5 = _e194;
                        let _e196 = Aab;
                        if (_e196.y == 0f) {
                            local_3 = 0f;
                        } else {
                            let _e201 = Aab;
                            let _e203 = Aab;
                            local_3 = (atan2(_e201.z, _e203.y) * 57.29578f);
                        }
                        let _e209 = local_3;
                        h_6 = _e209;
                        let _e211 = h_6;
                        let _e212 = h_6;
                        h_6 = (_e211 - (floor((_e212 / 360f)) * 360f));
                        let _e219 = h_6;
                        if (_e219 < 0f) {
                            let _e222 = h_6;
                            local_4 = (_e222 + 360f);
                        } else {
                            let _e225 = h_6;
                            local_4 = _e225;
                        }
                        let _e227 = local_4;
                        h_6 = _e227;
                        let _e228 = JMh_2;
                        let _e230 = J_7;
                        let _e231 = M_5;
                        let _e232 = h_6;
                        let _e233 = vec3<f32>(_e230, _e231, _e232);
                        JMh_2.x = _e233.x;
                        JMh_2.y = _e233.y;
                        JMh_2.z = _e233.z;
                    }
                }
            }
            let _e240 = outColor;
            let _e242 = JMh_2;
            outColor.x = _e242.x;
            outColor.y = _e242.y;
            outColor.z = _e242.z;
        }
        let _e249 = outColor;
        h_rad = (_e249.z * 0.017453292f);
        let _e254 = h_rad;
        cos_hr = cos(_e254);
        let _e257 = h_rad;
        sin_hr = sin(_e257);
        let _e260 = outColor;
        let _e262 = ocio_tonescale_fwd0_(_e260.x);
        J_ts_1 = _e262;
        let _e264 = outColor;
        let _e266 = ocio_reach_m_table_0_sample(_e264.z);
        reachMaxM_2 = _e266;
        {
            let _e268 = outColor;
            J_8 = _e268.x;
            let _e271 = outColor;
            M_6 = _e271.y;
            let _e274 = outColor;
            h_7 = _e274.z;
            let _e277 = M_6;
            M_cp = _e277;
            let _e279 = M_6;
            if (_e279 != 0f) {
                {
                    let _e282 = J_ts_1;
                    nJ = (_e282 / 100f);
                    let _e288 = nJ;
                    snJ = max(0f, (1f - _e288));
                    {
                        let _e294 = cos_hr;
                        let _e296 = cos_hr;
                        cos_hr2_ = (((2f * _e294) * _e296) - 1f);
                        let _e302 = cos_hr;
                        let _e304 = sin_hr;
                        sin_hr2_ = ((2f * _e302) * _e304);
                        let _e308 = cos_hr;
                        let _e310 = cos_hr;
                        let _e312 = cos_hr;
                        let _e315 = cos_hr;
                        cos_hr3_ = ((((4f * _e308) * _e310) * _e312) - (3f * _e315));
                        let _e320 = sin_hr;
                        let _e323 = sin_hr;
                        let _e325 = sin_hr;
                        let _e327 = sin_hr;
                        sin_hr3_ = ((3f * _e320) - (((4f * _e323) * _e325) * _e327));
                        let _e331 = cos_hr;
                        let _e332 = cos_hr2_;
                        let _e333 = cos_hr3_;
                        cosines = vec3<f32>(_e331, _e332, _e333);
                        let _e341 = sin_hr;
                        let _e342 = sin_hr2_;
                        let _e343 = sin_hr3_;
                        sines = vec3<f32>(_e341, _e342, _e343);
                        let _e352 = cosines;
                        let _e353 = cosine_weights;
                        let _e355 = sines;
                        let _e356 = sine_weights;
                        Mnorm = ((dot(_e352, _e353) + dot(_e355, _e356)) + 77.13305f);
                    }
                    let _e361 = nJ;
                    let _e364 = reachMaxM_2;
                    let _e366 = Mnorm;
                    limit_2 = ((pow(_e361, 0.87946415f) * _e364) / _e366);
                    let _e369 = M_6;
                    let _e370 = J_ts_1;
                    let _e371 = J_8;
                    M_cp = (_e369 * pow((_e370 / _e371), 0.87946415f));
                    let _e376 = M_cp;
                    let _e377 = Mnorm;
                    M_cp = (_e376 / _e377);
                    let _e379 = limit_2;
                    let _e380 = limit_2;
                    let _e381 = M_cp;
                    let _e383 = limit_2;
                    let _e386 = snJ;
                    let _e389 = nJ;
                    let _e390 = nJ;
                    let _e395 = ocio_toe_fwd0_((_e380 - _e381), (_e383 - 0.001f), (_e386 * 1.3f), sqrt(((_e389 * _e390) + 0.005f)));
                    M_cp = (_e379 - _e395);
                    let _e397 = M_cp;
                    let _e398 = limit_2;
                    let _e399 = nJ;
                    let _e402 = snJ;
                    let _e403 = ocio_toe_fwd0_(_e397, _e398, (_e399 * 2.4f), _e402);
                    M_cp = _e403;
                    let _e404 = M_cp;
                    let _e405 = Mnorm;
                    M_cp = (_e404 * _e405);
                }
            }
            let _e407 = outColor;
            let _e409 = J_ts_1;
            let _e410 = M_cp;
            let _e411 = h_7;
            let _e412 = vec3<f32>(_e409, _e410, _e411);
            outColor.x = _e412.x;
            outColor.y = _e412.y;
            outColor.z = _e412.z;
        }
        {
            let _e419 = outColor;
            let _e421 = ocio_gamut_cusp_table_0_sample(_e419.z);
            JMGcusp_2 = _e421;
            let _e423 = outColor;
            let _e425 = outColor;
            let _e427 = outColor;
            let _e429 = JMGcusp_2;
            let _e430 = reachMaxM_2;
            let _e431 = ocio_gamut_compress0_(_e425.xyz, _e427.x, _e429, _e430);
            outColor.x = _e431.x;
            outColor.y = _e431.y;
            outColor.z = _e431.z;
        }
        {
            let _e438 = outColor;
            JMh_3 = _e438.xyz;
            {
                let _e443 = JMh_3;
                Aab_1.x = pow((_e443.x * 0.01f), 0.87946415f);
                let _e450 = JMh_3;
                let _e452 = cos_hr;
                Aab_1.y = (_e450.y * _e452);
                let _e455 = JMh_3;
                let _e457 = sin_hr;
                Aab_1.z = (_e455.y * _e457);
            }
            {
                let _e476 = Aab_1;
                rgb_a_1 = (mat3x3<f32>(vec3<f32>(0.03236803f, 0.03236803f, 0.03236803f), vec3<f32>(0.000020765763f, -0.000041025043f, -0.000010129641f), vec3<f32>(0.000013260621f, -0.000012017437f, -0.00029007607f)) * _e476.xyz);
                let _e480 = rgb_a_1;
                rgb_a_lim = min(abs(_e480), vec3<f32>(0.99f, 0.99f, 0.99f));
                let _e488 = rgb_a_1;
                let _e491 = rgb_a_lim;
                let _e494 = rgb_a_lim;
                lms_1 = (sign(_e488) * pow(((27.13f * _e491) / (vec3(1f) - _e494)), vec3<f32>(2.3809524f, 2.3809524f, 2.3809524f)));
                let _e505 = JMh_3;
                let _e525 = lms_1;
                let _e526 = (mat3x3<f32>(vec3<f32>(7.4504843f, -1.4750674f, 0.010628865f), vec3<f32>(-6.1301827f, 3.1183572f, -0.3185727f), vec3<f32>(-0.060380846f, -0.38336903f, 1.5678649f)) * _e525);
                JMh_3.x = _e526.x;
                JMh_3.y = _e526.y;
                JMh_3.z = _e526.z;
            }
            let _e533 = outColor;
            let _e535 = JMh_3;
            outColor.x = _e535.x;
            outColor.y = _e535.y;
            outColor.z = _e535.z;
        }
    }
    {
        let _e542 = outColor;
        let _e548 = outColor;
        let _e550 = max(vec3<f32>(0f, 0f, 0f), _e548.xyz);
        outColor.x = _e550.x;
        outColor.y = _e550.y;
        outColor.z = _e550.z;
        let _e557 = outColor;
        let _e563 = outColor;
        let _e565 = min(vec3<f32>(1f, 1f, 1f), _e563.xyz);
        outColor.x = _e565.x;
        outColor.y = _e565.y;
        outColor.z = _e565.z;
    }
    {
        let _e578 = outColor;
        signcol = sign(_e578);
        let _e581 = signcol;
        let _e582 = outColor;
        let _e584 = gamma;
        res_1 = (_e581 * pow(abs(_e582), _e584));
        let _e588 = outColor;
        let _e590 = res_1;
        let _e592 = res_1;
        let _e594 = res_1;
        let _e596 = vec3<f32>(_e590.x, _e592.y, _e594.z);
        outColor.x = _e596.x;
        outColor.y = _e596.y;
        outColor.z = _e596.z;
        let _e604 = res_1;
        outColor.w = _e604.w;
    }
    let _e606 = outColor;
    return _e606;
}

fn main_1() {
    var i_1: u32;

    let _e11 = gl_GlobalInvocationID_1;
    i_1 = _e11.x;
    let _e14 = i_1;
    if (_e14 >= u32(i32(arrayLength((&global.inp))))) {
        {
            return;
        }
    }
    let _e19 = i_1;
    let _e21 = i_1;
    let _e23 = global.inp[_e21];
    let _e24 = OCIOMain(_e23);
    global_1.outp[_e19] = _e24;
    return;
}

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) gl_GlobalInvocationID: vec3<u32>) {
    gl_GlobalInvocationID_1 = gl_GlobalInvocationID;
    main_1();
    return;
}
