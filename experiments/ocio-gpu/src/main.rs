//! M0-EXP-001 (throwaway): do OpenColorIO's GPU transforms run accurately in wgpu?
//!
//! For each case JSON written by `ref/ocio_ref`:
//!   1. wrap OCIO's GLSL in a compute shader, rewriting combined samplers into
//!      separate texture + sampler bindings (WGSL has no combined samplers),
//!   2. translate GLSL -> naga IR -> WGSL (written to `out/<case>.wgsl`),
//!   3. run the WGSL through wgpu on the test patches,
//!   4. compare with OCIO's CPU output: max abs code-value error and ΔE2000.
//!
//! Pass criterion (docs/requirements/m0.md): max ΔE2000 <= 0.5 for every case.

mod delta_e;

use std::{fs, path::Path, time::Instant};

use serde::Deserialize;
use wgpu::util::DeviceExt;

#[derive(Deserialize)]
struct Tex2d {
    name: String,
    sampler: String,
    width: u32,
    height: u32,
    channels: u32,
    linear: bool,
    values: Vec<f32>,
}

#[derive(Deserialize)]
struct Tex3d {
    name: String,
    sampler: String,
    edge: u32,
    linear: bool,
    values: Vec<f32>,
}

#[derive(Deserialize)]
struct Case {
    label: String,
    ocio_version: String,
    inputs: Vec<f32>,
    cpu: Vec<Option<f32>>,
    glsl: String,
    num_uniforms: u32,
    textures: Vec<Tex2d>,
    textures3d: Vec<Tex3d>,
}

/// How to interpret a case's output values as colors for ΔE2000.
#[derive(Clone, Copy, Debug)]
enum Encoding {
    /// Linear AP1 (ACEScg).
    LinearAp1,
    /// ACEScct-encoded AP1.
    AcesCct,
    /// BT.1886 (pure 2.4 gamma, black 0) with Rec.709 primaries.
    Bt1886Rec709,
    /// SMPTE ST 2084 (PQ) with Rec.2020 primaries; 100 nits maps to Y = 1.
    PqRec2020,
}

const CASES: &[(&str, Encoding)] = &[
    ("slog3_to_acescg", Encoding::LinearAp1),
    ("applelog_to_acescg", Encoding::LinearAp1),
    ("logc4_to_acescct", Encoding::AcesCct),
    ("acescg_sdr709", Encoding::Bt1886Rec709),
    ("slog3_sdr709", Encoding::Bt1886Rec709),
    ("acescg_hdr1000pq", Encoding::PqRec2020),
];

const PASS_MAX_DE: f64 = 0.5;

fn main() {
    delta_e::self_check();

    let gpu = Gpu::new();
    println!("GPU: {} ({:?})", gpu.adapter_name, gpu.backend);

    let out_dir = Path::new("out");
    let mut all_pass = true;
    let mut rows = Vec::new();
    for &(name, enc) in CASES {
        let path = out_dir.join(format!("{name}.json"));
        let case: Case = serde_json::from_str(&fs::read_to_string(&path).expect("read case"))
            .expect("parse case");
        assert_eq!(case.num_uniforms, 0, "{name}: dynamic uniforms not handled");

        let (glsl, bindings) = wrap_glsl(&case);
        let wgsl = glsl_to_wgsl(&glsl).unwrap_or_else(|e| {
            fs::write(out_dir.join(format!("{name}.wrapped.glsl")), &glsl).ok();
            panic!("{name}: GLSL -> WGSL failed:\n{e}")
        });
        fs::write(out_dir.join(format!("{name}.wgsl")), &wgsl).expect("write wgsl");

        let gpu_out = gpu.run(&wgsl, &bindings, &case);
        let r = compare(&case, &gpu_out, enc);
        let pass = r.max_de <= PASS_MAX_DE;
        all_pass &= pass;
        println!(
            "{name:20} {:48} patches={:4} max|Δ|={:.2e} meanΔE={:.5} maxΔE={:.5} (patch {}) {}",
            case.label,
            r.n,
            r.max_abs,
            r.mean_de,
            r.max_de,
            r.worst,
            if pass { "PASS" } else { "FAIL" }
        );
        rows.push((name, case.label.clone(), case.ocio_version.clone(), r, pass));
    }

    // Throughput: one UHD frame through the heaviest shader (ACES 2.0 SDR).
    let perf = {
        let case: Case =
            serde_json::from_str(&fs::read_to_string(out_dir.join("acescg_sdr709.json")).unwrap())
                .unwrap();
        let (glsl, bindings) = wrap_glsl(&case);
        let wgsl = glsl_to_wgsl(&glsl).unwrap();
        gpu.time_uhd(&wgsl, &bindings, &case)
    };
    println!(
        "UHD 3840x2160 ACES 2.0 SDR: median {:.3} ms per frame over {} runs (GPU dispatch + wait, no transfer)",
        perf.0, perf.1
    );

    let mut md = String::from(
        "| Case | Transform | Patches | Max abs error | Mean ΔE2000 | Max ΔE2000 | Result |\n| --- | --- | --- | --- | --- | --- | --- |\n",
    );
    for (name, label, _, r, pass) in &rows {
        md += &format!(
            "| `{name}` | {label} | {} | {:.2e} | {:.5} | {:.5} | {} |\n",
            r.n,
            r.max_abs,
            r.mean_de,
            r.max_de,
            if *pass { "pass" } else { "FAIL" }
        );
    }
    fs::write(out_dir.join("results.md"), md).unwrap();
    println!("overall: {}", if all_pass { "PASS" } else { "FAIL" });
    std::process::exit(if all_pass { 0 } else { 1 });
}

// ---------------------------------------------------------------- GLSL wrap

/// A resource the wrapped shader binds; the `u32` is the first binding slot.
#[derive(Clone)]
enum Binding {
    /// Texture + sampler at slots n, n+1.
    Tex2d(usize, u32),
    Tex3d(usize, u32),
    /// A constant array moved into a read-only storage buffer at slot n.
    Array(Vec<f32>, u32),
}

/// Rewrites OCIO's GLSL into a GLSL 450 compute shader that naga accepts.
fn wrap_glsl(case: &Case) -> (String, Vec<Binding>) {
    let mut body = case.glsl.clone();
    let mut decls = String::new();
    let mut bindings = Vec::new();
    // Bindings 0 and 1 are the input and output storage buffers.
    let mut next = 2;
    let mut add = |sampler: &str,
                   name: &str,
                   kind: &str,
                   b: &dyn Fn(u32) -> Binding,
                   body: &mut String| {
        let decl = format!("uniform sampler{kind} {sampler};");
        assert!(body.contains(&decl), "missing declaration {decl}");
        *body = body.replace(&decl, "");
        decls += &format!(
            "layout(set = 0, binding = {}) uniform texture{kind} {name}_t;\nlayout(set = 0, binding = {}) uniform sampler {name}_s;\n",
            next,
            next + 1
        );
        *body = rewrite_texture_calls(body, sampler, &format!("sampler{kind}({name}_t, {name}_s)"));
        bindings.push(b(next));
        next += 2;
    };
    for (i, t) in case.textures.iter().enumerate() {
        add(
            &t.sampler,
            &t.name,
            "2D",
            &|n| Binding::Tex2d(i, n),
            &mut body,
        );
    }
    for (i, t) in case.textures3d.iter().enumerate() {
        add(
            &t.sampler,
            &t.name,
            "3D",
            &|n| Binding::Tex3d(i, n),
            &mut body,
        );
    }
    // naga lowers a dynamically indexed `const` array to a function-local copy
    // at every use; for OCIO's 363-entry hue table that costs ~1.4 KB of
    // private memory per lookup. Move each table into a storage buffer.
    if std::env::var_os("KEEP_CONST_ARRAYS").is_none() {
        while let Some((name, values, start, end)) = find_const_array(&body) {
            body.replace_range(start..end, "");
            decls += &format!(
                "layout(set = 0, binding = {next}) readonly buffer {name}_buf {{ float {name}[]; }};\n"
            );
            bindings.push(Binding::Array(values, next));
            next += 1;
        }
    }
    let src = format!(
        "#version 450\n\
         layout(local_size_x = 64) in;\n\
         layout(set = 0, binding = 0) readonly buffer In {{ vec4 inp[]; }};\n\
         layout(set = 0, binding = 1) buffer Out {{ vec4 outp[]; }};\n\
         {decls}\n{body}\n\
         void main() {{\n\
           uint i = gl_GlobalInvocationID.x;\n\
           if (i >= uint(inp.length())) {{ return; }}\n\
           outp[i] = OCIOMain(inp[i]);\n\
         }}\n"
    );
    (src, bindings)
}

/// Finds `const float NAME[N] = float[N](v, ...);`, returning name, values and byte range.
fn find_const_array(src: &str) -> Option<(String, Vec<f32>, usize, usize)> {
    let start = src.find("const float ")?;
    let decl_end = start + src[start..].find(';')? + 1;
    let decl = &src[start..decl_end];
    let name_end = decl.find('[')?;
    let name = decl["const float ".len()..name_end].trim().to_string();
    let open = decl.find("](")? + 2;
    let close = decl.rfind(')')?;
    let values = decl[open..close]
        .split(',')
        .map(|v| {
            v.trim()
                .trim_end_matches('f')
                .parse::<f32>()
                .expect("array value")
        })
        .collect::<Vec<_>>();
    let declared: usize = decl[name_end + 1..decl.find(']')?].parse().ok()?;
    assert_eq!(values.len(), declared, "{name}: value count");
    Some((name, values, start, decl_end))
}

/// `texture(SAMPLER, args)` -> `textureLod(NEW, args, 0.0)`.
/// Compute shaders have no implicit derivatives, so the LOD must be explicit.
fn rewrite_texture_calls(src: &str, sampler: &str, replacement: &str) -> String {
    let needle = format!("texture({sampler},");
    let mut out = String::with_capacity(src.len());
    let mut rest = src;
    while let Some(pos) = rest.find(&needle) {
        out += &rest[..pos];
        let args_start = pos + needle.len();
        let bytes = rest.as_bytes();
        let mut depth = 1;
        let mut j = args_start;
        while depth > 0 {
            match bytes[j] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            j += 1;
        }
        // j is one past the matching ')'.
        out += &format!(
            "textureLod({replacement},{}, 0.0)",
            &rest[args_start..j - 1]
        );
        rest = &rest[j..];
    }
    out += rest;
    out
}

fn glsl_to_wgsl(glsl: &str) -> Result<String, String> {
    let mut frontend = naga::front::glsl::Frontend::default();
    let module = frontend
        .parse(
            &naga::front::glsl::Options::from(naga::ShaderStage::Compute),
            glsl,
        )
        .map_err(|e| e.emit_to_string(glsl))?;
    let info = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    )
    .validate(&module)
    .map_err(|e| e.emit_to_string(glsl))?;
    naga::back::wgsl::write_string(&module, &info, naga::back::wgsl::WriterFlags::empty())
        .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- GPU

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter_name: String,
    backend: wgpu::Backend,
}

impl Gpu {
    fn new() -> Self {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .expect("no GPU adapter");
        let features = wgpu::Features::FLOAT32_FILTERABLE;
        assert!(
            adapter.features().contains(features),
            "adapter lacks FLOAT32_FILTERABLE"
        );
        let mut limits = wgpu::Limits::default();
        limits.max_storage_buffer_binding_size = adapter.limits().max_storage_buffer_binding_size;
        limits.max_buffer_size = adapter.limits().max_buffer_size;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("ocio-gpu"),
            required_features: features,
            required_limits: limits,
            ..Default::default()
        }))
        .expect("request device");
        let info = adapter.get_info();
        Gpu {
            device,
            queue,
            adapter_name: info.name,
            backend: info.backend,
        }
    }

    fn pipeline(
        &self,
        wgsl: &str,
        bindings: &[Binding],
        case: &Case,
        input: &[f32],
    ) -> (wgpu::ComputePipeline, wgpu::BindGroup, wgpu::Buffer, u64) {
        let d = &self.device;
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(wgsl.into()),
        });
        let pipeline = d.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let in_buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("in"),
            contents: bytemuck::cast_slice(input),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let size = (input.len() * 4) as u64;
        let out_buf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("out"),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });

        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: in_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: out_buf.as_entire_binding(),
            },
        ];
        // Resources must outlive `entries`; collect them first.
        enum Res {
            Tex(wgpu::TextureView, wgpu::Sampler, u32),
            Buf(wgpu::Buffer, u32),
        }
        let res: Vec<Res> = bindings
            .iter()
            .map(|b| {
                let (tex, linear, slot) = match b {
                    Binding::Tex2d(i, n) => {
                        let t = &case.textures[*i];
                        (self.texture_2d(t), t.linear, *n)
                    }
                    Binding::Tex3d(i, n) => {
                        let t = &case.textures3d[*i];
                        (self.texture_3d(t), t.linear, *n)
                    }
                    Binding::Array(values, n) => {
                        let buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("const array"),
                            contents: bytemuck::cast_slice(values),
                            usage: wgpu::BufferUsages::STORAGE,
                        });
                        return Res::Buf(buf, *n);
                    }
                };
                let filter = if linear {
                    wgpu::FilterMode::Linear
                } else {
                    wgpu::FilterMode::Nearest
                };
                let sampler = d.create_sampler(&wgpu::SamplerDescriptor {
                    mag_filter: filter,
                    min_filter: filter,
                    ..Default::default()
                });
                Res::Tex(tex.create_view(&Default::default()), sampler, slot)
            })
            .collect();
        for r in &res {
            match r {
                Res::Tex(v, s, n) => {
                    entries.push(wgpu::BindGroupEntry {
                        binding: *n,
                        resource: wgpu::BindingResource::TextureView(v),
                    });
                    entries.push(wgpu::BindGroupEntry {
                        binding: n + 1,
                        resource: wgpu::BindingResource::Sampler(s),
                    });
                }
                Res::Buf(b, n) => entries.push(wgpu::BindGroupEntry {
                    binding: *n,
                    resource: b.as_entire_binding(),
                }),
            }
        }
        let bind_group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        (pipeline, bind_group, out_buf, size)
    }

    fn dispatch(
        &self,
        pipeline: &wgpu::ComputePipeline,
        bg: &wgpu::BindGroup,
        n: u32,
    ) -> wgpu::CommandEncoder {
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bg, &[]);
            let groups = n.div_ceil(64);
            // Split into 2D dispatch if needed is unnecessary for <= 65535*64 work items per dim.
            pass.dispatch_workgroups(groups.min(65535), groups.div_ceil(65535), 1);
        }
        enc
    }

    fn run(&self, wgsl: &str, bindings: &[Binding], case: &Case) -> Vec<f32> {
        let (pipeline, bg, out_buf, size) = self.pipeline(wgsl, bindings, case, &case.inputs);
        let n = (case.inputs.len() / 4) as u32;
        let mut enc = self.dispatch(&pipeline, &bg, n);
        let read = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read"),
            size,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        enc.copy_buffer_to_buffer(&out_buf, 0, &read, 0, size);
        self.queue.submit([enc.finish()]);
        let slice = read.slice(..);
        slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let data = slice.get_mapped_range().expect("mapped range");
        bytemuck::cast_slice::<u8, f32>(&data[..]).to_vec()
    }

    /// Median time to transform one UHD frame, in ms.
    fn time_uhd(&self, wgsl: &str, bindings: &[Binding], case: &Case) -> (f64, usize) {
        let pixels = 3840 * 2160;
        let mut input = Vec::with_capacity(pixels * 4);
        for i in 0..pixels {
            // Deterministic spread of values; content does not matter for timing.
            let p = &case.inputs[(i % (case.inputs.len() / 4)) * 4..][..4];
            input.extend_from_slice(p);
        }
        let (pipeline, bg, _out, _) = self.pipeline(wgsl, bindings, case, &input);
        let mut times = Vec::new();
        for _ in 0..25 {
            let enc = self.dispatch(&pipeline, &bg, pixels as u32);
            let t = Instant::now();
            self.queue.submit([enc.finish()]);
            self.device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll");
            times.push(t.elapsed().as_secs_f64() * 1e3);
        }
        times.drain(..5); // warm-up
        times.sort_by(|a, b| a.partial_cmp(b).unwrap());
        (times[times.len() / 2], times.len())
    }

    fn texture_2d(&self, t: &Tex2d) -> wgpu::Texture {
        let (format, data) = pack(&t.values, t.channels);
        self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some(&t.name),
                size: wgpu::Extent3d {
                    width: t.width,
                    height: t.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&data),
        )
    }

    fn texture_3d(&self, t: &Tex3d) -> wgpu::Texture {
        let (format, data) = pack(&t.values, 3);
        self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some(&t.name),
                size: wgpu::Extent3d {
                    width: t.edge,
                    height: t.edge,
                    depth_or_array_layers: t.edge,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&data),
        )
    }
}

/// wgpu has no RGB32F format: pad 3-channel data to RGBA.
fn pack(values: &[f32], channels: u32) -> (wgpu::TextureFormat, Vec<f32>) {
    match channels {
        1 => (wgpu::TextureFormat::R32Float, values.to_vec()),
        3 => (
            wgpu::TextureFormat::Rgba32Float,
            values
                .chunks_exact(3)
                .flat_map(|c| [c[0], c[1], c[2], 1.0])
                .collect(),
        ),
        n => panic!("unsupported channel count {n}"),
    }
}

// ---------------------------------------------------------------- compare

struct Report {
    n: usize,
    max_abs: f64,
    mean_de: f64,
    max_de: f64,
    worst: usize,
}

fn compare(case: &Case, gpu: &[f32], enc: Encoding) -> Report {
    let n = case.inputs.len() / 4;
    let mut r = Report {
        n,
        max_abs: 0.0,
        mean_de: 0.0,
        max_de: 0.0,
        worst: 0,
    };
    for i in 0..n {
        let cpu: [f64; 3] =
            std::array::from_fn(|c| case.cpu[i * 4 + c].expect("non-finite CPU value") as f64);
        // Negative control: CONTROL_OFFSET adds a known error to the GPU output,
        // to show the comparison detects it.
        let off: f64 = std::env::var("CONTROL_OFFSET")
            .ok()
            .map_or(0.0, |v| v.parse().unwrap());
        let g: [f64; 3] = std::array::from_fn(|c| gpu[i * 4 + c] as f64 + off);
        for c in 0..3 {
            r.max_abs = r.max_abs.max((cpu[c] - g[c]).abs());
        }
        let de = delta_e::de2000(delta_e::to_lab(cpu, enc), delta_e::to_lab(g, enc));
        assert!(
            de.is_finite(),
            "patch {i}: non-finite ΔE (gpu {g:?}, cpu {cpu:?})"
        );
        r.mean_de += de;
        if de > r.max_de {
            r.max_de = de;
            r.worst = i;
        }
    }
    r.mean_de /= n as f64;
    r
}
