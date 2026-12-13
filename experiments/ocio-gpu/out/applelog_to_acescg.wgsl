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
@group(0) @binding(2)
var ocio_lut1d_0_t: texture_2d<f32>;
@group(0) @binding(3)
var ocio_lut1d_0_s: sampler;
var<private> gl_GlobalInvocationID_1: vec3<u32>;

fn ocio_lut1d_0_computePos(f: f32) -> vec2<f32> {
    var f_1: f32;
    var dep: f32;
    var abs_f: f32;
    var fComp: vec3<f32> = vec3<f32>(15f, 15f, 15f);
    var absarr: f32;
    var lower: f32;
    var scale: vec3<f32> = vec3<f32>(1024f, 1024f, 1024f);
    var local: f32;
    var retVal: vec2<f32>;

    f_1 = f;
    let _e9 = f_1;
    abs_f = abs(_e9);
    let _e12 = abs_f;
    if (_e12 > 0.000061035156f) {
        {
            let _e20 = abs_f;
            absarr = min(_e20, 65504f);
            let _e25 = absarr;
            fComp.x = floor(log2(_e25));
            let _e29 = fComp;
            lower = pow(2f, _e29.x);
            let _e34 = absarr;
            let _e35 = lower;
            let _e37 = lower;
            fComp.y = ((_e34 - _e35) / _e37);
            let _e44 = fComp;
            let _e45 = scale;
            dep = dot(_e44, _e45);
        }
    } else {
        {
            let _e47 = abs_f;
            dep = (_e47 * 16777216f);
        }
    }
    let _e50 = dep;
    let _e51 = f_1;
    if (_e51 < 0f) {
        local = 32768f;
    } else {
        local = 0f;
    }
    let _e57 = local;
    dep = (_e50 + _e57);
    let _e61 = dep;
    retVal.y = floor((_e61 / 4095f));
    let _e66 = dep;
    let _e67 = retVal;
    retVal.x = (_e66 - (_e67.y * 4095f));
    let _e73 = retVal;
    retVal.x = ((_e73.x + 0.5f) / 4096f);
    let _e80 = retVal;
    retVal.y = ((_e80.y + 0.5f) / 17f);
    let _e86 = retVal;
    return _e86;
}

fn OCIOMain(inPixel: vec4<f32>) -> vec4<f32> {
    var inPixel_1: vec4<f32>;
    var outColor: vec4<f32>;
    var res: vec4<f32>;
    var tmp: vec4<f32>;

    inPixel_1 = inPixel;
    let _e8 = inPixel_1;
    outColor = _e8;
    {
        let _e11 = outColor;
        let _e13 = ocio_lut1d_0_computePos(_e11.x);
        let _e15 = textureSampleLevel(ocio_lut1d_0_t, ocio_lut1d_0_s, _e13, 0f);
        outColor.x = _e15.x;
        let _e18 = outColor;
        let _e20 = ocio_lut1d_0_computePos(_e18.y);
        let _e22 = textureSampleLevel(ocio_lut1d_0_t, ocio_lut1d_0_s, _e20, 0f);
        outColor.y = _e22.x;
        let _e25 = outColor;
        let _e27 = ocio_lut1d_0_computePos(_e25.z);
        let _e29 = textureSampleLevel(ocio_lut1d_0_t, ocio_lut1d_0_s, _e27, 0f);
        outColor.z = _e29.x;
    }
    {
        let _e31 = outColor;
        let _e34 = outColor;
        let _e37 = outColor;
        let _e40 = outColor;
        res = vec4<f32>(_e31.x, _e34.y, _e37.z, _e40.w);
        let _e44 = res;
        tmp = _e44;
        let _e67 = tmp;
        res = (mat4x4<f32>(vec4<f32>(0.974895f, 0.0021795628f, 0.00479724f, 0f), vec4<f32>(0.019599108f, 0.9955355f, 0.024532016f, 0f), vec4<f32>(0.0055059134f, 0.0022849683f, 0.97067076f, 0f), vec4<f32>(0f, 0f, 0f, 1f)) * _e67);
        let _e69 = outColor;
        let _e71 = res;
        let _e73 = res;
        let _e75 = res;
        let _e77 = vec3<f32>(_e71.x, _e73.y, _e75.z);
        outColor.x = _e77.x;
        outColor.y = _e77.y;
        outColor.z = _e77.z;
        let _e85 = res;
        outColor.w = _e85.w;
    }
    let _e87 = outColor;
    return _e87;
}

fn main_1() {
    var i: u32;

    let _e7 = gl_GlobalInvocationID_1;
    i = _e7.x;
    let _e10 = i;
    if (_e10 >= u32(i32(arrayLength((&global.inp))))) {
        {
            return;
        }
    }
    let _e15 = i;
    let _e17 = i;
    let _e19 = global.inp[_e17];
    let _e20 = OCIOMain(_e19);
    global_1.outp[_e15] = _e20;
    return;
}

@compute @workgroup_size(64, 1, 1)
fn main(@builtin(global_invocation_id) gl_GlobalInvocationID: vec3<u32>) {
    gl_GlobalInvocationID_1 = gl_GlobalInvocationID;
    main_1();
    return;
}
