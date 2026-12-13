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
var ocio_lut1d_1_t: texture_2d<f32>;
@group(0) @binding(7)
var ocio_lut1d_1_s: sampler;
@group(0) @binding(8)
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
    let _e14 = h_1;
    i_base = floor(_e14);
    let _e17 = i_base;
    i_lo = (_e17 + 1f);
    let _e22 = i_lo;
    i_hi = (_e22 + 1f);
    let _e26 = i_lo;
    let _e35 = textureSampleLevel(ocio_reach_m_table_0_t, ocio_reach_m_table_0_s, vec2<f32>(((_e26 + 0.5f) / 363f), 0f), 0f);
    lo = _e35.x;
    let _e38 = i_hi;
    let _e47 = textureSampleLevel(ocio_reach_m_table_0_t, ocio_reach_m_table_0_s, vec2<f32>(((_e38 + 0.5f) / 363f), 0.5f), 0f);
    hi = _e47.x;
    let _e50 = h_1;
    let _e51 = i_base;
    t = (_e50 - _e51);
    let _e54 = lo;
    let _e55 = hi;
    let _e56 = t;
    return mix(_e54, _e55, _e56);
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
    let _e15 = J_1;
    A = (0.032368027f * pow((abs(_e15) * 0.01f), 0.87946415f));
    let _e24 = A;
    let _e27 = A;
    Y = pow(((27.13f * _e24) / (1f - _e27)), 2.3809524f);
    let _e34 = Y;
    let _e35 = Y;
    f = (10.172911f * pow((_e34 / (_e35 + 4.679602f)), 1.15f));
    let _e44 = f;
    let _e45 = f;
    let _e47 = f;
    Y_ts = max(0f, ((_e44 * _e45) / (_e47 + 0.04f)));
    let _e54 = Y_ts;
    F_L_Y = pow((0.7937006f * _e54), 0.42f);
    let _e60 = F_L_Y;
    let _e62 = F_L_Y;
    J_ts = (100f * pow(((_e60 / (27.13f + _e62)) * 30.894686f), 1.137056f));
    let _e71 = J_1;
    let _e73 = J_ts;
    return (sign(_e71) * _e73);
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
    let _e20 = k2_in_1;
    k2_ = max(_e20, 0.001f);
    let _e24 = k1_in_1;
    let _e25 = k1_in_1;
    let _e27 = k2_;
    let _e28 = k2_;
    k1_ = sqrt(((_e24 * _e25) + (_e27 * _e28)));
    let _e33 = limit_1;
    let _e34 = k1_;
    let _e36 = limit_1;
    let _e37 = k2_;
    k3_ = ((_e33 + _e34) / (_e36 + _e37));
    let _e41 = x_1;
    let _e42 = limit_1;
    if (_e41 > _e42) {
        let _e44 = x_1;
        local = _e44;
    } else {
        let _e46 = k3_;
        let _e47 = x_1;
        let _e49 = k1_;
        let _e51 = k3_;
        let _e52 = x_1;
        let _e54 = k1_;
        let _e56 = k3_;
        let _e57 = x_1;
        let _e59 = k1_;
        let _e63 = k2_;
        let _e65 = k3_;
        let _e67 = x_1;
        local = (0.5f * (((_e46 * _e47) - _e49) + sqrt(((((_e51 * _e52) - _e54) * ((_e56 * _e57) - _e59)) + (((4f * _e63) * _e65) * _e67)))));
    }
    let _e74 = local;
    return _e74;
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
    let _e14 = h_3;
    i = (i32(_e14) + 1i);
    let _e21 = i;
    i_lo_1 = i32(max(0f, f32((_e21 + 0i))));
    let _e30 = i;
    i_hi_1 = i32(min(361f, f32((_e30 + 2i))));
    loop {
        let _e37 = i_lo_1;
        let _e40 = i_hi_1;
        if !(((_e37 + 1i) < _e40)) {
            break;
        }
        {
            let _e43 = i;
            let _e45 = global_2.ocio_gamut_cusp_table_0_hues_array[_e43];
            hcur = _e45;
            let _e47 = h_3;
            let _e48 = hcur;
            if (_e47 > _e48) {
                {
                    let _e50 = i;
                    i_lo_1 = _e50;
                }
            } else {
                {
                    let _e51 = i;
                    i_hi_1 = _e51;
                }
            }
            let _e52 = i_lo_1;
            let _e53 = i_hi_1;
            i = ((_e52 + _e53) / 2i);
        }
    }
    let _e57 = i_hi_1;
    let _e69 = textureSampleLevel(ocio_gamut_cusp_table_0_t, ocio_gamut_cusp_table_0_s, vec2<f32>((((f32(_e57) - 1f) + 0.5f) / 363f), 0.5f), 0f);
    lo_1 = _e69.xyz;
    let _e72 = i_hi_1;
    let _e82 = textureSampleLevel(ocio_gamut_cusp_table_0_t, ocio_gamut_cusp_table_0_s, vec2<f32>(((f32(_e72) + 0.5f) / 363f), 0.5f), 0f);
    hi_1 = _e82.xyz;
    let _e85 = h_3;
    let _e86 = i_hi_1;
    let _e90 = global_2.ocio_gamut_cusp_table_0_hues_array[(_e86 - 1i)];
    let _e92 = i_hi_1;
    let _e94 = global_2.ocio_gamut_cusp_table_0_hues_array[_e92];
    let _e95 = i_hi_1;
    let _e99 = global_2.ocio_gamut_cusp_table_0_hues_array[(_e95 - 1i)];
    t_1 = ((_e85 - _e90) / (_e94 - _e99));
    let _e103 = lo_1;
    let _e104 = hi_1;
    let _e105 = t_1;
    return mix(_e103, _e104, vec3(_e105));
}

fn ocio_get_focus_gain0_(J_2: f32, cuspJ: f32) -> f32 {
    var J_3: f32;
    var cuspJ_1: f32;
    var thr: f32;
    var gain: f32;

    J_3 = J_2;
    cuspJ_1 = cuspJ;
    let _e16 = cuspJ_1;
    thr = mix(_e16, 283.24988f, 0.3f);
    let _e21 = J_3;
    let _e22 = thr;
    if (_e21 > _e22) {
        {
            let _e25 = thr;
            let _e29 = J_3;
            gain = ((283.24988f - _e25) / max(0.0001f, (283.24988f - _e29)));
            let _e34 = gain;
            gain = (log(_e34) / 2.3025851f);
            let _e39 = gain;
            let _e40 = gain;
            return ((_e39 * _e40) + 1f);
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
    let _e20 = M_1;
    let _e21 = slope_gain_1;
    M_scaled = (_e20 / _e21);
    let _e24 = M_scaled;
    let _e25 = focusJ_1;
    a = (_e24 / _e25);
    let _e28 = J_5;
    let _e29 = focusJ_1;
    if (_e28 < _e29) {
        {
            let _e32 = M_scaled;
            b = (1f - _e32);
            let _e35 = J_5;
            c = -(_e35);
            let _e38 = b;
            let _e39 = b;
            let _e42 = a;
            let _e44 = c;
            det = ((_e38 * _e39) - ((4f * _e42) * _e44));
            let _e48 = det;
            root = sqrt(_e48);
            let _e53 = c;
            let _e55 = b;
            let _e56 = root;
            return ((-2f * _e53) / (_e55 + _e56));
        }
    } else {
        {
            let _e60 = M_scaled;
            let _e63 = a;
            b_1 = -(((1f + _e60) + (283.24988f * _e63)));
            let _e69 = M_scaled;
            let _e71 = J_5;
            c_1 = ((283.24988f * _e69) + _e71);
            let _e74 = b_1;
            let _e75 = b_1;
            let _e78 = a;
            let _e80 = c_1;
            det_1 = ((_e74 * _e75) - ((4f * _e78) * _e80));
            let _e84 = det_1;
            root_1 = sqrt(_e84);
            let _e89 = c_1;
            let _e91 = b_1;
            let _e92 = root_1;
            return ((-2f * _e89) / (_e91 - _e92));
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
    let _e24 = J_intersect_cusp_1;
    let _e25 = J_intersect_source_1;
    let _e26 = J_intersect_cusp_1;
    let _e28 = gamma_bottom_inv_1;
    let _e31 = JM_cusp_1;
    let _e33 = JM_cusp_1;
    let _e36 = slope_1;
    M_boundary_lower = ((_e24 * pow((_e25 / _e26), _e28)) / ((_e31.x / _e33.y) - _e36));
    let _e40 = JM_cusp_1;
    let _e43 = J_intersect_cusp_1;
    let _e47 = J_intersect_source_1;
    let _e50 = J_intersect_cusp_1;
    let _e53 = gamma_top_inv_1;
    let _e56 = slope_1;
    let _e57 = JM_cusp_1;
    let _e62 = JM_cusp_1;
    M_boundary_upper = (((_e40.y * (283.24988f - _e43)) * pow(((283.24988f - _e47) / (283.24988f - _e50)), _e53)) / (((_e56 * _e57.y) + 283.24988f) - _e62.x));
    {
        let _e69 = M_boundary_lower;
        a_1 = _e69;
        let _e71 = M_boundary_upper;
        b_2 = _e71;
        let _e74 = JM_cusp_1;
        s = (0.12f * _e74.y);
        let _e78 = s;
        let _e79 = a_1;
        let _e80 = b_2;
        let _e86 = s;
        h_4 = (max((_e78 - abs((_e79 - _e80))), 0f) / _e86);
        let _e89 = a_1;
        let _e90 = b_2;
        let _e92 = h_4;
        let _e93 = h_4;
        let _e95 = h_4;
        let _e97 = s;
        smin = (min(_e89, _e90) - ((((_e92 * _e93) * _e95) * _e97) * 0.16666667f));
    }
    let _e102 = smin;
    return _e102;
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
    let _e18 = gamut_boundary_M_1;
    let _e19 = reach_boundary_M_1;
    boundary_ratio = (_e18 / _e19);
    let _e22 = boundary_ratio;
    proportion = max(_e22, 0.75f);
    let _e26 = proportion;
    let _e27 = gamut_boundary_M_1;
    threshold = (_e26 * _e27);
    let _e30 = proportion;
    let _e33 = M_3;
    let _e34 = threshold;
    if ((_e30 >= 1f) || (_e33 <= _e34)) {
        {
            let _e37 = M_3;
            return _e37;
        }
    }
    let _e38 = M_3;
    let _e39 = threshold;
    m_offset = (_e38 - _e39);
    let _e42 = gamut_boundary_M_1;
    let _e43 = threshold;
    gamut_offset = (_e42 - _e43);
    let _e46 = reach_boundary_M_1;
    let _e47 = threshold;
    reach_offset = (_e46 - _e47);
    let _e50 = reach_offset;
    let _e51 = reach_offset;
    let _e52 = gamut_offset;
    scale = (_e50 / ((_e51 / _e52) - 1f));
    let _e58 = m_offset;
    let _e59 = scale;
    nd = (_e58 / _e59);
    let _e62 = threshold;
    let _e63 = scale;
    let _e64 = nd;
    let _e67 = nd;
    return (_e62 + ((_e63 * _e64) / (1f + _e67)));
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
    var gamma_bottom_inv_2: f32 = 0.82644624f;
    var J_intersect_cusp_2: f32;
    var gamutBoundaryM: f32;
    var reachBoundaryM: f32;
    var remapped_M: f32;
    var remapped_J: f32;

    JMh_1 = JMh;
    Jx_1 = Jx;
    JMGcusp_1 = JMGcusp;
    reachMaxM_1 = reachMaxM;
    let _e20 = JMh_1;
    J_6 = _e20.x;
    let _e23 = JMh_1;
    M_4 = _e23.y;
    let _e26 = JMh_1;
    h_5 = _e26.z;
    let _e29 = M_4;
    let _e32 = J_6;
    if ((_e29 <= 0f) || (_e32 > 283.24988f)) {
        {
            let _e36 = J_6;
            let _e38 = h_5;
            return vec3<f32>(_e36, 0f, _e38);
        }
    } else {
        {
            let _e40 = JMGcusp_1;
            JMcusp = _e40.xy;
            let _e43 = JMcusp;
            let _e48 = JMcusp;
            focusJ_2 = mix(_e43.x, 40.816883f, min(1f, (1.3f - (_e48.x / 283.24988f))));
            let _e57 = Jx_1;
            let _e58 = JMcusp;
            let _e60 = ocio_get_focus_gain0_(_e57, _e58.x);
            slope_gain_2 = (1051.5652f * _e60);
            let _e63 = JMh_1;
            let _e65 = JMh_1;
            let _e67 = focusJ_2;
            let _e68 = slope_gain_2;
            let _e69 = ocio_solve_J_intersect0_(_e63.x, _e65.y, _e67, _e68);
            J_intersect_source_2 = _e69;
            let _e71 = J_intersect_source_2;
            let _e72 = focusJ_2;
            if (_e71 < _e72) {
                let _e74 = J_intersect_source_2;
                local_1 = _e74;
            } else {
                let _e76 = J_intersect_source_2;
                local_1 = (283.24988f - _e76);
            }
            let _e79 = local_1;
            gamut_slope = _e79;
            let _e81 = gamut_slope;
            let _e82 = J_intersect_source_2;
            let _e83 = focusJ_2;
            let _e86 = focusJ_2;
            let _e87 = slope_gain_2;
            gamut_slope = ((_e81 * (_e82 - _e83)) / (_e86 * _e87));
            let _e90 = JMGcusp_1;
            gamma_top_inv_2 = _e90.z;
            let _e95 = JMcusp;
            let _e97 = JMcusp;
            let _e99 = focusJ_2;
            let _e100 = slope_gain_2;
            let _e101 = ocio_solve_J_intersect0_(_e95.x, _e97.y, _e99, _e100);
            J_intersect_cusp_2 = _e101;
            let _e103 = JMcusp;
            let _e104 = gamma_top_inv_2;
            let _e105 = gamma_bottom_inv_2;
            let _e106 = J_intersect_source_2;
            let _e107 = J_intersect_cusp_2;
            let _e108 = gamut_slope;
            let _e109 = ocio_find_gamut_boundary_intersection0_(_e103, _e104, _e105, _e106, _e107, _e108);
            gamutBoundaryM = _e109;
            let _e111 = gamutBoundaryM;
            if (_e111 <= 0f) {
                {
                    let _e114 = J_6;
                    let _e116 = h_5;
                    return vec3<f32>(_e114, 0f, _e116);
                }
            }
            let _e119 = J_intersect_source_2;
            reachBoundaryM = (283.24988f * pow((_e119 / 283.24988f), 0.87946415f));
            let _e126 = reachBoundaryM;
            let _e128 = reachMaxM_1;
            let _e130 = gamut_slope;
            reachBoundaryM = (_e126 / ((283.24988f / _e128) - _e130));
            let _e133 = M_4;
            let _e134 = gamutBoundaryM;
            let _e135 = reachBoundaryM;
            let _e136 = ocio_remap_M_fwd0_(_e133, _e134, _e135);
            remapped_M = _e136;
            let _e138 = J_intersect_source_2;
            let _e139 = remapped_M;
            let _e140 = gamut_slope;
            remapped_J = (_e138 + (_e139 * _e140));
            let _e144 = remapped_J;
            let _e145 = remapped_M;
            let _e146 = h_5;
            return vec3<f32>(_e144, _e145, _e146);
        }
    }
}

fn ocio_lut1d_1_computePos(f_1: f32) -> vec2<f32> {
    var f_2: f32;
    var dep: f32;
    var abs_f: f32;
    var fComp: vec3<f32> = vec3<f32>(15f, 15f, 15f);
    var absarr: f32;
    var lower: f32;
    var scale_1: vec3<f32> = vec3<f32>(1024f, 1024f, 1024f);
    var local_2: f32;
    var retVal: vec2<f32>;

    f_2 = f_1;
    let _e15 = f_2;
    abs_f = abs(_e15);
    let _e18 = abs_f;
    if (_e18 > 0.000061035156f) {
        {
            let _e26 = abs_f;
            absarr = min(_e26, 65504f);
            let _e31 = absarr;
            fComp.x = floor(log2(_e31));
            let _e35 = fComp;
            lower = pow(2f, _e35.x);
            let _e40 = absarr;
            let _e41 = lower;
            let _e43 = lower;
            fComp.y = ((_e40 - _e41) / _e43);
            let _e50 = fComp;
            let _e51 = scale_1;
            dep = dot(_e50, _e51);
        }
    } else {
        {
            let _e53 = abs_f;
            dep = (_e53 * 16777216f);
        }
    }
    let _e56 = dep;
    let _e57 = f_2;
    if (_e57 < 0f) {
        local_2 = 32768f;
    } else {
        local_2 = 0f;
    }
    let _e63 = local_2;
    dep = (_e56 + _e63);
    let _e67 = dep;
    retVal.y = floor((_e67 / 4095f));
    let _e72 = dep;
    let _e73 = retVal;
    retVal.x = (_e72 - (_e73.y * 4095f));
    let _e79 = retVal;
    retVal.x = ((_e79.x + 0.5f) / 4096f);
    let _e86 = retVal;
    retVal.y = ((_e86.y + 0.5f) / 17f);
    let _e92 = retVal;
    return _e92;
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
    var local_3: f32;
    var M_5: f32;
    var local_4: f32;
    var h_6: f32;
    var local_5: f32;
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
    var cosine_weights: vec3<f32> = vec3<f32>(28.177105f, 40.91878f, 19.588057f);
    var sines: vec3<f32>;
    var sine_weights: vec3<f32> = vec3<f32>(36.43513f, -15.83244f, 22.84248f);
    var limit_2: f32;
    var JMGcusp_2: vec3<f32>;
    var JMh_3: vec3<f32>;
    var Aab_1: vec3<f32>;
    var rgb_a_1: vec3<f32>;
    var rgb_a_lim: vec3<f32>;
    var lms_1: vec3<f32>;
    var res_1: vec4<f32>;
    var tmp_1: vec4<f32>;

    inPixel_1 = inPixel;
    let _e14 = inPixel_1;
    outColor = _e14;
    {
        let _e16 = outColor;
        let _e22 = outColor;
        let _e24 = max(vec3<f32>(0f, 0f, 0f), _e22.xyz);
        outColor.x = _e24.x;
        outColor.y = _e24.y;
        outColor.z = _e24.z;
        let _e31 = outColor;
        let _e37 = outColor;
        let _e39 = min(vec3<f32>(4096f, 4096f, 4096f), _e37.xyz);
        outColor.x = _e39.x;
        outColor.y = _e39.y;
        outColor.z = _e39.z;
    }
    {
        let _e46 = outColor;
        let _e49 = outColor;
        let _e52 = outColor;
        let _e55 = outColor;
        res = vec4<f32>(_e46.x, _e49.y, _e52.z, _e55.w);
        let _e59 = res;
        tmp = _e59;
        let _e83 = tmp;
        res = (mat4x4<f32>(vec4<f32>(0.6954522f, 0.044794563f, -0.0055258824f, 0f), vec4<f32>(0.1406787f, 0.8596711f, 0.00402521f, 0f), vec4<f32>(0.16386907f, 0.09553432f, 1.0015007f, 0f), vec4<f32>(0f, 0f, 0f, 1f)) * _e83);
        let _e85 = outColor;
        let _e87 = res;
        let _e89 = res;
        let _e91 = res;
        let _e93 = vec3<f32>(_e87.x, _e89.y, _e91.z);
        outColor.x = _e93.x;
        outColor.y = _e93.y;
        outColor.z = _e93.z;
        let _e101 = res;
        outColor.w = _e101.w;
    }
    {
        {
            {
                let _e119 = outColor;
                lms = (mat3x3<f32>(vec3<f32>(0.44518104f, 0.12373415f, 0.011700726f), vec3<f32>(0.34964928f, 0.6136437f, 0.028060794f), vec3<f32>(-0.0011297333f, 0.05632281f, 0.7539391f)) * _e119.xyz);
                let _e123 = lms;
                F_L_v = pow(abs(_e123), vec3<f32>(0.42f, 0.42f, 0.42f));
                let _e131 = lms;
                let _e133 = F_L_v;
                let _e136 = F_L_v;
                rgb_a = ((sign(_e131) * _e133) / (vec3(27.13f) + _e136));
                let _e156 = rgb_a;
                Aab = (mat3x3<f32>(vec3<f32>(20.258808f, 15480f, 1720f), vec3<f32>(10.129404f, -16887.273f, 1720f), vec3<f32>(0.5064702f, 1407.2727f, -3440f)) * _e156.xyz);
            }
            {
                let _e159 = Aab;
                if (_e159.x <= 0f) {
                    {
                        let _e163 = JMh_2;
                        JMh_2.x = 0f;
                        JMh_2.y = 0f;
                        JMh_2.z = 0f;
                    }
                } else {
                    {
                        let _e173 = Aab;
                        J_7 = (100f * pow(_e173.x, 1.137056f));
                        let _e179 = J_7;
                        if (_e179 == 0f) {
                            local_3 = 0f;
                        } else {
                            let _e183 = Aab;
                            let _e185 = Aab;
                            let _e188 = Aab;
                            let _e190 = Aab;
                            local_3 = sqrt(((_e183.y * _e185.y) + (_e188.z * _e190.z)));
                        }
                        let _e196 = local_3;
                        M_5 = _e196;
                        let _e198 = Aab;
                        if (_e198.y == 0f) {
                            local_4 = 0f;
                        } else {
                            let _e203 = Aab;
                            let _e205 = Aab;
                            local_4 = (atan2(_e203.z, _e205.y) * 57.29578f);
                        }
                        let _e211 = local_4;
                        h_6 = _e211;
                        let _e213 = h_6;
                        let _e214 = h_6;
                        h_6 = (_e213 - (floor((_e214 / 360f)) * 360f));
                        let _e221 = h_6;
                        if (_e221 < 0f) {
                            let _e224 = h_6;
                            local_5 = (_e224 + 360f);
                        } else {
                            let _e227 = h_6;
                            local_5 = _e227;
                        }
                        let _e229 = local_5;
                        h_6 = _e229;
                        let _e230 = JMh_2;
                        let _e232 = J_7;
                        let _e233 = M_5;
                        let _e234 = h_6;
                        let _e235 = vec3<f32>(_e232, _e233, _e234);
                        JMh_2.x = _e235.x;
                        JMh_2.y = _e235.y;
                        JMh_2.z = _e235.z;
                    }
                }
            }
            let _e242 = outColor;
            let _e244 = JMh_2;
            outColor.x = _e244.x;
            outColor.y = _e244.y;
            outColor.z = _e244.z;
        }
        let _e251 = outColor;
        h_rad = (_e251.z * 0.017453292f);
        let _e256 = h_rad;
        cos_hr = cos(_e256);
        let _e259 = h_rad;
        sin_hr = sin(_e259);
        let _e262 = outColor;
        let _e264 = ocio_tonescale_fwd0_(_e262.x);
        J_ts_1 = _e264;
        let _e266 = outColor;
        let _e268 = ocio_reach_m_table_0_sample(_e266.z);
        reachMaxM_2 = _e268;
        {
            let _e270 = outColor;
            J_8 = _e270.x;
            let _e273 = outColor;
            M_6 = _e273.y;
            let _e276 = outColor;
            h_7 = _e276.z;
            let _e279 = M_6;
            M_cp = _e279;
            let _e281 = M_6;
            if (_e281 != 0f) {
                {
                    let _e284 = J_ts_1;
                    nJ = (_e284 / 283.24988f);
                    let _e290 = nJ;
                    snJ = max(0f, (1f - _e290));
                    {
                        let _e296 = cos_hr;
                        let _e298 = cos_hr;
                        cos_hr2_ = (((2f * _e296) * _e298) - 1f);
                        let _e304 = cos_hr;
                        let _e306 = sin_hr;
                        sin_hr2_ = ((2f * _e304) * _e306);
                        let _e310 = cos_hr;
                        let _e312 = cos_hr;
                        let _e314 = cos_hr;
                        let _e317 = cos_hr;
                        cos_hr3_ = ((((4f * _e310) * _e312) * _e314) - (3f * _e317));
                        let _e322 = sin_hr;
                        let _e325 = sin_hr;
                        let _e327 = sin_hr;
                        let _e329 = sin_hr;
                        sin_hr3_ = ((3f * _e322) - (((4f * _e325) * _e327) * _e329));
                        let _e333 = cos_hr;
                        let _e334 = cos_hr2_;
                        let _e335 = cos_hr3_;
                        cosines = vec3<f32>(_e333, _e334, _e335);
                        let _e343 = sin_hr;
                        let _e344 = sin_hr2_;
                        let _e345 = sin_hr3_;
                        sines = vec3<f32>(_e343, _e344, _e345);
                        let _e354 = cosines;
                        let _e355 = cosine_weights;
                        let _e357 = sines;
                        let _e358 = sine_weights;
                        Mnorm = ((dot(_e354, _e355) + dot(_e357, _e358)) + 191.6343f);
                    }
                    let _e363 = nJ;
                    let _e366 = reachMaxM_2;
                    let _e368 = Mnorm;
                    limit_2 = ((pow(_e363, 0.87946415f) * _e366) / _e368);
                    let _e371 = M_6;
                    let _e372 = J_ts_1;
                    let _e373 = J_8;
                    M_cp = (_e371 * pow((_e372 / _e373), 0.87946415f));
                    let _e378 = M_cp;
                    let _e379 = Mnorm;
                    M_cp = (_e378 / _e379);
                    let _e381 = limit_2;
                    let _e382 = limit_2;
                    let _e383 = M_cp;
                    let _e385 = limit_2;
                    let _e388 = snJ;
                    let _e391 = nJ;
                    let _e392 = nJ;
                    let _e397 = ocio_toe_fwd0_((_e382 - _e383), (_e385 - 0.001f), (_e388 * 0.403f), sqrt(((_e391 * _e392) + 0.0005f)));
                    M_cp = (_e381 - _e397);
                    let _e399 = M_cp;
                    let _e400 = limit_2;
                    let _e401 = nJ;
                    let _e404 = snJ;
                    let _e405 = ocio_toe_fwd0_(_e399, _e400, (_e401 * 10.32f), _e404);
                    M_cp = _e405;
                    let _e406 = M_cp;
                    let _e407 = Mnorm;
                    M_cp = (_e406 * _e407);
                }
            }
            let _e409 = outColor;
            let _e411 = J_ts_1;
            let _e412 = M_cp;
            let _e413 = h_7;
            let _e414 = vec3<f32>(_e411, _e412, _e413);
            outColor.x = _e414.x;
            outColor.y = _e414.y;
            outColor.z = _e414.z;
        }
        {
            let _e421 = outColor;
            let _e423 = ocio_gamut_cusp_table_0_sample(_e421.z);
            JMGcusp_2 = _e423;
            let _e425 = outColor;
            let _e427 = outColor;
            let _e429 = outColor;
            let _e431 = JMGcusp_2;
            let _e432 = reachMaxM_2;
            let _e433 = ocio_gamut_compress0_(_e427.xyz, _e429.x, _e431, _e432);
            outColor.x = _e433.x;
            outColor.y = _e433.y;
            outColor.z = _e433.z;
        }
        {
            let _e440 = outColor;
            JMh_3 = _e440.xyz;
            {
                let _e445 = JMh_3;
                Aab_1.x = pow((_e445.x * 0.01f), 0.87946415f);
                let _e452 = JMh_3;
                let _e454 = cos_hr;
                Aab_1.y = (_e452.y * _e454);
                let _e457 = JMh_3;
                let _e459 = sin_hr;
                Aab_1.z = (_e457.y * _e459);
            }
            {
                let _e478 = Aab_1;
                rgb_a_1 = (mat3x3<f32>(vec3<f32>(0.03236803f, 0.03236803f, 0.03236803f), vec3<f32>(0.000020765763f, -0.000041025043f, -0.000010129641f), vec3<f32>(0.000013260621f, -0.000012017437f, -0.00029007607f)) * _e478.xyz);
                let _e482 = rgb_a_1;
                rgb_a_lim = min(abs(_e482), vec3<f32>(0.99f, 0.99f, 0.99f));
                let _e490 = rgb_a_1;
                let _e493 = rgb_a_lim;
                let _e496 = rgb_a_lim;
                lms_1 = (sign(_e490) * pow(((27.13f * _e493) / (vec3(1f) - _e496)), vec3<f32>(2.3809524f, 2.3809524f, 2.3809524f)));
                let _e507 = JMh_3;
                let _e527 = lms_1;
                let _e528 = (mat3x3<f32>(vec3<f32>(5.8658605f, -1.1787908f, 0.030160638f), vec3<f32>(-4.4882164f, 2.8113596f, -0.16902554f), vec3<f32>(-0.11772335f, -0.37264776f, 1.398786f)) * _e527);
                JMh_3.x = _e528.x;
                JMh_3.y = _e528.y;
                JMh_3.z = _e528.z;
            }
            let _e535 = outColor;
            let _e537 = JMh_3;
            outColor.x = _e537.x;
            outColor.y = _e537.y;
            outColor.z = _e537.z;
        }
    }
    {
        let _e544 = outColor;
        let _e550 = outColor;
        let _e552 = max(vec3<f32>(0f, 0f, 0f), _e550.xyz);
        outColor.x = _e552.x;
        outColor.y = _e552.y;
        outColor.z = _e552.z;
        let _e559 = outColor;
        let _e565 = outColor;
        let _e567 = min(vec3<f32>(10f, 10f, 10f), _e565.xyz);
        outColor.x = _e567.x;
        outColor.y = _e567.y;
        outColor.z = _e567.z;
    }
    {
        let _e574 = outColor;
        let _e577 = outColor;
        let _e580 = outColor;
        let _e583 = outColor;
        res_1 = vec4<f32>(_e574.x, _e577.y, _e580.z, _e583.w);
        let _e587 = res_1;
        tmp_1 = _e587;
        let _e611 = tmp_1;
        res_1 = (mat4x4<f32>(vec4<f32>(0.75383306f, 0.04574385f, -0.0012103403f, 0f), vec4<f32>(0.19859737f, 0.9417772f, 0.017601717f, 0f), vec4<f32>(0.047569595f, 0.012478931f, 0.9836086f, 0f), vec4<f32>(0f, 0f, 0f, 1f)) * _e611);
        let _e613 = outColor;
        let _e615 = res_1;
        let _e617 = res_1;
        let _e619 = res_1;
        let _e621 = vec3<f32>(_e615.x, _e617.y, _e619.z);
        outColor.x = _e621.x;
        outColor.y = _e621.y;
        outColor.z = _e621.z;
        let _e629 = res_1;
        outColor.w = _e629.w;
    }
    {
        let _e632 = outColor;
        let _e634 = ocio_lut1d_1_computePos(_e632.x);
        let _e636 = textureSampleLevel(ocio_lut1d_1_t, ocio_lut1d_1_s, _e634, 0f);
        outColor.x = _e636.x;
        let _e639 = outColor;
        let _e641 = ocio_lut1d_1_computePos(_e639.y);
        let _e643 = textureSampleLevel(ocio_lut1d_1_t, ocio_lut1d_1_s, _e641, 0f);
        outColor.y = _e643.x;
        let _e646 = outColor;
        let _e648 = ocio_lut1d_1_computePos(_e646.z);
        let _e650 = textureSampleLevel(ocio_lut1d_1_t, ocio_lut1d_1_s, _e648, 0f);
        outColor.z = _e650.x;
    }
    let _e652 = outColor;
    return _e652;
}

fn main_1() {
    var i_1: u32;

    let _e13 = gl_GlobalInvocationID_1;
    i_1 = _e13.x;
    let _e16 = i_1;
    if (_e16 >= u32(i32(arrayLength((&global.inp))))) {
        {
            return;
        }
    }
    let _e21 = i_1;
    let _e23 = i_1;
    let _e25 = global.inp[_e23];
    let _e26 = OCIOMain(_e25);
    global_1.outp[_e21] = _e26;
    return;
}

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) gl_GlobalInvocationID: vec3<u32>) {
    gl_GlobalInvocationID_1 = gl_GlobalInvocationID;
    main_1();
    return;
}
