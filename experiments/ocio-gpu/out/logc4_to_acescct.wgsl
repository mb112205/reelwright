struct In {
    inp: array<vec4<f32>>,
}

struct Out {
    outp: array<vec4<f32>>,
}

@group(0) @binding(0)
var<storage> global: In;
@group(0) @binding(1)
var<storage, read_write> global_1: Out;
var<private> gl_GlobalInvocationID_1: vec3<u32>;

fn OCIOMain(inPixel: vec4<f32>) -> vec4<f32> {
    var inPixel_1: vec4<f32>;
    var outColor: vec4<f32>;
    var log_break: vec3<f32> = vec3<f32>(0f, 0f, 0f);
    var linear_segment_offset: vec3<f32> = vec3<f32>(0.15895633f, 0.15895633f, 0.15895633f);
    var linear_segment_slopeinv: vec3<f32> = vec3<f32>(0.113597214f, 0.113597214f, 0.113597214f);
    var lin_slopeinv: vec3<f32> = vec3<f32>(0.0004480635f, 0.0004480635f, 0.0004480635f);
    var lin_offset: vec3<f32> = vec3<f32>(64f, 64f, 64f);
    var log_slopeinv: vec3<f32> = vec3<f32>(15.433189f, 15.433189f, 15.433189f);
    var log_base: vec3<f32> = vec3<f32>(2f, 2f, 2f);
    var log_offset: vec3<f32> = vec3<f32>(-0.2959084f, -0.2959084f, -0.2959084f);
    var isAboveBreak: vec3<f32>;
    var linSeg: vec3<f32>;
    var logSeg: vec3<f32>;
    var res: vec4<f32>;
    var tmp: vec4<f32>;
    var minValue: vec3<f32> = vec3<f32>(0.000000000000000000000000000000000000011754944f, 0.000000000000000000000000000000000000011754944f, 0.000000000000000000000000000000000000011754944f);
    var linear_break: vec3<f32> = vec3<f32>(0.0078125f, 0.0078125f, 0.0078125f);
    var linear_segment_slope: vec3<f32> = vec3<f32>(10.540237f, 10.540237f, 10.540237f);
    var linear_segment_offset_1: vec3<f32> = vec3<f32>(0.07290557f, 0.07290557f, 0.07290557f);
    var lin_slope: vec3<f32> = vec3<f32>(1f, 1f, 1f);
    var lin_offset_1: vec3<f32> = vec3<f32>(0f, 0f, 0f);
    var log_slope: vec3<f32> = vec3<f32>(0.082345605f, 0.082345605f, 0.082345605f);
    var log_offset_1: vec3<f32> = vec3<f32>(0.55479455f, 0.55479455f, 0.55479455f);
    var isAboveBreak_1: vec3<f32>;
    var linSeg_1: vec3<f32>;
    var logSeg_1: vec3<f32>;

    inPixel_1 = inPixel;
    let _e6 = inPixel_1;
    outColor = _e6;
    {
        let _e51 = outColor;
        let _e53 = log_break;
        isAboveBreak = select(vec3(0f), vec3(1f), (_e51.xyz > _e53));
        let _e61 = outColor;
        let _e63 = linear_segment_offset;
        let _e65 = linear_segment_slopeinv;
        linSeg = ((_e61.xyz - _e63) * _e65);
        let _e68 = outColor;
        let _e70 = log_offset;
        let _e72 = log_slopeinv;
        logSeg = ((_e68.xyz - _e70) * _e72);
        let _e75 = log_base;
        let _e76 = logSeg;
        logSeg = pow(_e75, _e76);
        let _e78 = lin_slopeinv;
        let _e79 = logSeg;
        let _e80 = lin_offset;
        logSeg = (_e78 * (_e79 - _e80));
        let _e83 = outColor;
        let _e85 = isAboveBreak;
        let _e86 = logSeg;
        let _e92 = isAboveBreak;
        let _e94 = linSeg;
        let _e96 = ((_e85 * _e86) + ((vec3<f32>(1f, 1f, 1f) - _e92) * _e94));
        outColor.x = _e96.x;
        outColor.y = _e96.y;
        outColor.z = _e96.z;
    }
    {
        let _e103 = outColor;
        let _e106 = outColor;
        let _e109 = outColor;
        let _e112 = outColor;
        res = vec4<f32>(_e103.x, _e106.y, _e109.z, _e112.w);
        let _e116 = res;
        tmp = _e116;
        let _e144 = tmp;
        res = (mat4x4<f32>(vec4<f32>(1.0898821f, -0.05647212f, 0.0057413047f, 0f), vec4<f32>(-0.028455857f, 1.17396f, -0.0057282606f, 0f), vec4<f32>(-0.061426263f, -0.11748787f, 0.99998695f, 0f), vec4<f32>(0f, 0f, 0f, 1f)) * _e144);
        let _e146 = outColor;
        let _e148 = res;
        let _e150 = res;
        let _e152 = res;
        let _e154 = vec3<f32>(_e148.x, _e150.y, _e152.z);
        outColor.x = _e154.x;
        outColor.y = _e154.y;
        outColor.z = _e154.z;
        let _e162 = res;
        outColor.w = _e162.w;
    }
    {
        let _e204 = outColor;
        let _e206 = linear_break;
        isAboveBreak_1 = select(vec3(0f), vec3(1f), (_e204.xyz > _e206));
        let _e214 = outColor;
        let _e216 = linear_segment_slope;
        let _e218 = linear_segment_offset_1;
        linSeg_1 = ((_e214.xyz * _e216) + _e218);
        let _e221 = minValue;
        let _e222 = outColor;
        let _e224 = lin_slope;
        let _e226 = lin_offset_1;
        logSeg_1 = max(_e221, ((_e222.xyz * _e224) + _e226));
        let _e230 = log_slope;
        let _e231 = logSeg_1;
        let _e234 = log_offset_1;
        logSeg_1 = ((_e230 * log(_e231)) + _e234);
        let _e236 = outColor;
        let _e238 = isAboveBreak_1;
        let _e239 = logSeg_1;
        let _e245 = isAboveBreak_1;
        let _e247 = linSeg_1;
        let _e249 = ((_e238 * _e239) + ((vec3<f32>(1f, 1f, 1f) - _e245) * _e247));
        outColor.x = _e249.x;
        outColor.y = _e249.y;
        outColor.z = _e249.z;
    }
    let _e256 = outColor;
    return _e256;
}

fn main_1() {
    var i: u32;

    let _e5 = gl_GlobalInvocationID_1;
    i = _e5.x;
    let _e8 = i;
    if (_e8 >= u32(i32(arrayLength((&global.inp))))) {
        {
            return;
        }
    }
    let _e13 = i;
    let _e15 = i;
    let _e17 = global.inp[_e15];
    let _e18 = OCIOMain(_e17);
    global_1.outp[_e13] = _e18;
    return;
}

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) gl_GlobalInvocationID: vec3<u32>) {
    gl_GlobalInvocationID_1 = gl_GlobalInvocationID;
    main_1();
    return;
}
