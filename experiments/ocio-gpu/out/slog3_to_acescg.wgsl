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
    var log_break: vec3<f32> = vec3<f32>(0.16736098f, 0.16736098f, 0.16736098f);
    var linear_segment_offset: vec3<f32> = vec3<f32>(0.09286411f, 0.09286411f, 0.09286411f);
    var linear_segment_slopeinv: vec3<f32> = vec3<f32>(0.15101306f, 0.15101306f, 0.15101306f);
    var lin_slopeinv: vec3<f32> = vec3<f32>(0.19f, 0.19f, 0.19f);
    var lin_offset: vec3<f32> = vec3<f32>(0.05263158f, 0.05263158f, 0.05263158f);
    var log_slopeinv: vec3<f32> = vec3<f32>(3.912046f, 3.912046f, 3.912046f);
    var log_base: vec3<f32> = vec3<f32>(10f, 10f, 10f);
    var log_offset: vec3<f32> = vec3<f32>(0.41055718f, 0.41055718f, 0.41055718f);
    var isAboveBreak: vec3<f32>;
    var linSeg: vec3<f32>;
    var logSeg: vec3<f32>;
    var res: vec4<f32>;
    var tmp: vec4<f32>;

    inPixel_1 = inPixel;
    let _e6 = inPixel_1;
    outColor = _e6;
    {
        let _e48 = outColor;
        let _e50 = log_break;
        isAboveBreak = select(vec3(0f), vec3(1f), (_e48.xyz > _e50));
        let _e58 = outColor;
        let _e60 = linear_segment_offset;
        let _e62 = linear_segment_slopeinv;
        linSeg = ((_e58.xyz - _e60) * _e62);
        let _e65 = outColor;
        let _e67 = log_offset;
        let _e69 = log_slopeinv;
        logSeg = ((_e65.xyz - _e67) * _e69);
        let _e72 = log_base;
        let _e73 = logSeg;
        logSeg = pow(_e72, _e73);
        let _e75 = lin_slopeinv;
        let _e76 = logSeg;
        let _e77 = lin_offset;
        logSeg = (_e75 * (_e76 - _e77));
        let _e80 = outColor;
        let _e82 = isAboveBreak;
        let _e83 = logSeg;
        let _e89 = isAboveBreak;
        let _e91 = linSeg;
        let _e93 = ((_e82 * _e83) + ((vec3<f32>(1f, 1f, 1f) - _e89) * _e91));
        outColor.x = _e93.x;
        outColor.y = _e93.y;
        outColor.z = _e93.z;
    }
    {
        let _e100 = outColor;
        let _e103 = outColor;
        let _e106 = outColor;
        let _e109 = outColor;
        res = vec4<f32>(_e100.x, _e103.y, _e106.z, _e109.w);
        let _e113 = res;
        tmp = _e113;
        let _e142 = tmp;
        res = (mat4x4<f32>(vec4<f32>(1.0897982f, -0.031171868f, -0.0032635848f, 0f), vec4<f32>(-0.032765046f, 1.1829367f, -0.0015698511f, 0f), vec4<f32>(-0.05703317f, -0.15176482f, 1.0048335f, 0f), vec4<f32>(0f, 0f, 0f, 1f)) * _e142);
        let _e144 = outColor;
        let _e146 = res;
        let _e148 = res;
        let _e150 = res;
        let _e152 = vec3<f32>(_e146.x, _e148.y, _e150.z);
        outColor.x = _e152.x;
        outColor.y = _e152.y;
        outColor.z = _e152.z;
        let _e160 = res;
        outColor.w = _e160.w;
    }
    let _e162 = outColor;
    return _e162;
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
