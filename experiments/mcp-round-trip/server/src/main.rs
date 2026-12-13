//! M0-EXP-004 (throwaway): MCP server for the round-trip test.
//!
//! A tiny in-memory project (background + one box + an animated disc) is changed
//! only through `call_command`, and `render_frame` renders it with wgpu and
//! returns the image as MCP image content. Mirrors the planned tools of
//! Reelwright's MCP server in miniature.

use std::{
    sync::{Arc, Mutex},
    time::Instant,
};

use base64::Engine as _;
use rmcp::{
    ErrorData as McpError, ServerHandler, ServiceExt, handler::server::wrapper::Parameters,
    model::*, schemars, tool, tool_handler, tool_router,
};
use serde::{Deserialize, Serialize};

const W: u32 = 1920;
const H: u32 = 1080;

/// The project document: plain data, changed only by commands.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Project {
    revision: u64,
    background: [u8; 3],
    box_rect: [u32; 4], // x, y, w, h in 1920x1080 pixels
    box_color: [u8; 3],
    /// Amplitude (0-255) of fixed per-pixel noise outside the box: stands in for
    /// the detail of real footage, which makes images much larger to encode.
    noise: u8,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct CommandArgs {
    /// Command id: "box.set" or "background.set".
    command: String,
    /// box.set: {x, y, w, h, color: [r, g, b]}; background.set: {color: [r, g, b], noise?: 0-255}.
    params: serde_json::Value,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct RenderArgs {
    /// Time in seconds (moves the animated disc).
    time: Option<f64>,
    /// Output width in pixels (height follows 16:9). Default 1920.
    width: Option<u32>,
    /// "png" or "jpeg". Default "jpeg".
    format: Option<String>,
    /// JPEG quality 1-100. Default 85.
    quality: Option<u8>,
}

#[derive(Clone)]
struct Server {
    project: Arc<Mutex<Project>>,
    gpu: Arc<Gpu>,
}

#[tool_router]
impl Server {
    #[tool(
        description = "Apply a project command (box.set, background.set). Returns the new revision."
    )]
    fn call_command(
        &self,
        Parameters(a): Parameters<CommandArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut p = self.project.lock().unwrap();
        let color = |v: &serde_json::Value| -> Result<[u8; 3], McpError> {
            serde_json::from_value(v["color"].clone())
                .map_err(|e| McpError::invalid_params(format!("color: {e}"), None))
        };
        match a.command.as_str() {
            "box.set" => {
                let g = |k: &str| -> Result<u32, McpError> {
                    a.params[k]
                        .as_u64()
                        .map(|v| v as u32)
                        .ok_or_else(|| McpError::invalid_params(format!("missing {k}"), None))
                };
                let r = [g("x")?, g("y")?, g("w")?, g("h")?];
                if r[0] + r[2] > W || r[1] + r[3] > H {
                    return Err(McpError::invalid_params("box outside the frame", None));
                }
                p.box_rect = r;
                p.box_color = color(&a.params)?;
            }
            "background.set" => {
                p.background = color(&a.params)?;
                p.noise = a.params["noise"].as_u64().unwrap_or(0).min(255) as u8;
            }
            c => {
                return Err(McpError::invalid_params(
                    format!("unknown command {c}"),
                    None,
                ));
            }
        }
        p.revision += 1;
        Ok(CallToolResult::success(vec![ContentBlock::text(
            serde_json::json!({ "revision": p.revision }).to_string(),
        )]))
    }

    #[tool(description = "Render the project at a time and return the frame as an image.")]
    fn render_frame(
        &self,
        Parameters(a): Parameters<RenderArgs>,
    ) -> Result<CallToolResult, McpError> {
        let project = self.project.lock().unwrap().clone();
        let width = a.width.unwrap_or(W).clamp(16, W);
        let height = (width as u64 * H as u64 / W as u64) as u32;
        let t0 = Instant::now();
        let rgba = self
            .gpu
            .render(&project, a.time.unwrap_or(0.0) as f32, width, height);
        let t_render = t0.elapsed();
        let t1 = Instant::now();
        let format = a.format.as_deref().unwrap_or("jpeg");
        let mut bytes = Vec::new();
        let mime = match format {
            "png" => {
                image::codecs::png::PngEncoder::new_with_quality(
                    &mut bytes,
                    image::codecs::png::CompressionType::Fast,
                    image::codecs::png::FilterType::Adaptive,
                )
                .write_image(&rgba, width, height, image::ExtendedColorType::Rgba8)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
                "image/png"
            }
            "jpeg" => {
                let rgb: Vec<u8> = rgba
                    .chunks_exact(4)
                    .flat_map(|p| [p[0], p[1], p[2]])
                    .collect();
                image::codecs::jpeg::JpegEncoder::new_with_quality(
                    &mut bytes,
                    a.quality.unwrap_or(85),
                )
                .write_image(&rgb, width, height, image::ExtendedColorType::Rgb8)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
                "image/jpeg"
            }
            f => {
                return Err(McpError::invalid_params(
                    format!("unknown format {f}"),
                    None,
                ));
            }
        };
        let t_encode = t1.elapsed();
        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let meta = serde_json::json!({
            "revision": project.revision,
            "width": width, "height": height, "bytes": bytes.len(),
            "server_render_ms": t_render.as_secs_f64() * 1e3,
            "server_encode_ms": t_encode.as_secs_f64() * 1e3,
        });
        Ok(CallToolResult::success(vec![
            ContentBlock::image(b64, mime),
            ContentBlock::text(meta.to_string()),
        ]))
    }
}

use image::ImageEncoder as _;

#[tool_handler(name = "reelwright-m0-exp-004", version = "0.0.0")]
impl ServerHandler for Server {}

// ------------------------------------------------------------------ GPU

const SHADER: &str = r#"
struct P {
    bg: vec4<f32>,
    box_color: vec4<f32>,
    box_rect: vec4<f32>,   // x, y, w, h in 1920x1080 space
    time: f32, out_w: f32, out_h: f32, noise: f32,
};
@group(0) @binding(0) var<uniform> p: P;
@group(0) @binding(1) var full: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var full_r: texture_2d<f32>;
@group(0) @binding(3) var out_tex: texture_storage_2d<rgba8unorm, write>;

// Pass 1: render the scene at full 1920x1080 in float.
@compute @workgroup_size(16, 16)
fn render(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= 1920u || id.y >= 1080u) { return; }
    let xy = vec2<f32>(id.xy) + 0.5;
    // Deterministic per-pixel noise (integer hash), no randomness.
    var h = id.x * 374761393u + id.y * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    let n = vec3<f32>(f32(h & 255u), f32((h >> 8u) & 255u), f32((h >> 16u) & 255u)) / 255.0 - 0.5;
    var c = p.bg.rgb + n * (2.0 * p.noise);
    let r = p.box_rect;
    if (xy.x >= r.x && xy.x < r.x + r.z && xy.y >= r.y && xy.y < r.y + r.w) { c = p.box_color.rgb; }
    // Animated disc in the bottom strip, kept clear of the box test area.
    let centre = vec2<f32>(160.0 + 1600.0 * fract(p.time * 0.2), 1020.0);
    if (distance(xy, centre) < 40.0) { c = vec3<f32>(1.0, 1.0, 1.0); }
    textureStore(full, id.xy, vec4<f32>(c, 1.0));
}

// Pass 2: box-filter down to the output size, 8-bit for encoding.
@compute @workgroup_size(16, 16)
fn downscale(@builtin(global_invocation_id) id: vec3<u32>) {
    let ow = u32(p.out_w); let oh = u32(p.out_h);
    if (id.x >= ow || id.y >= oh) { return; }
    let sx = 1920.0 / p.out_w; let sy = 1080.0 / p.out_h;
    let x0 = u32(floor(f32(id.x) * sx)); let x1 = max(x0 + 1u, u32(floor(f32(id.x + 1u) * sx)));
    let y0 = u32(floor(f32(id.y) * sy)); let y1 = max(y0 + 1u, u32(floor(f32(id.y + 1u) * sy)));
    var acc = vec3<f32>(0.0); var n = 0.0;
    for (var y = y0; y < y1; y++) { for (var x = x0; x < x1; x++) {
        acc += textureLoad(full_r, vec2<u32>(x, y), 0).rgb; n += 1.0;
    } }
    textureStore(out_tex, id.xy, vec4<f32>(acc / n, 1.0));
}
"#;

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    render: wgpu::ComputePipeline,
    downscale: wgpu::ComputePipeline,
    full: wgpu::Texture,
    uniform: wgpu::Buffer,
}

impl Gpu {
    fn new() -> Gpu {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(instance.request_adapter(&Default::default())).expect("adapter");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("device");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipe = |ep| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: None,
                layout: None,
                module: &module,
                entry_point: Some(ep),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let (render, downscale) = (pipe("render"), pipe("downscale"));
        let full = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("full"),
            size: wgpu::Extent3d {
                width: W,
                height: H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Gpu {
            device,
            queue,
            render,
            downscale,
            full,
            uniform,
        }
    }

    /// Renders and reads back tightly packed RGBA8 at width x height.
    fn render(&self, p: &Project, time: f32, width: u32, height: u32) -> Vec<u8> {
        let srgb = |c: [u8; 3]| {
            [
                c[0] as f32 / 255.0,
                c[1] as f32 / 255.0,
                c[2] as f32 / 255.0,
                1.0,
            ]
        };
        let r = p.box_rect.map(|v| v as f32);
        let mut u = Vec::with_capacity(16);
        u.extend(srgb(p.background));
        u.extend(srgb(p.box_color));
        u.extend(r);
        u.extend([time, width as f32, height as f32, p.noise as f32 / 255.0]);
        let bytes: Vec<u8> = u.iter().flat_map(|f| f.to_le_bytes()).collect();
        self.queue.write_buffer(&self.uniform, 0, &bytes);

        let out = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("out"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let full_view = self.full.create_view(&Default::default());
        let out_view = out.create_view(&Default::default());
        // Separate bind groups: the full texture is written in pass 1 and read in pass 2;
        // wgpu forbids both usages within one dispatch.
        let bg1 = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.render.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&full_view),
                },
            ],
        });
        let bg2 = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.downscale.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&full_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&out_view),
                },
            ],
        });
        let row = (width * 4).div_ceil(256) * 256;
        let read = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * height) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        // Separate passes so the full texture is finished before it is sampled.
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &bg1, &[]);
            pass.set_pipeline(&self.render);
            pass.dispatch_workgroups(W / 16, H.div_ceil(16), 1);
        }
        {
            let mut pass = enc.begin_compute_pass(&Default::default());
            pass.set_bind_group(0, &bg2, &[]);
            pass.set_pipeline(&self.downscale);
            pass.dispatch_workgroups(width.div_ceil(16), height.div_ceil(16), 1);
        }
        enc.copy_texture_to_buffer(
            out.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([enc.finish()]);
        read.slice(..)
            .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
        let data = read.slice(..).get_mapped_range().expect("mapped");
        let mut px = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            let s = (y * row) as usize;
            px.extend_from_slice(&data[s..s + (width * 4) as usize]);
        }
        px
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let server = Server {
        project: Arc::new(Mutex::new(Project {
            revision: 0,
            background: [32, 32, 40],
            box_rect: [200, 200, 400, 300],
            box_color: [200, 60, 40],
            noise: 0,
        })),
        gpu: Arc::new(Gpu::new()),
    };
    server
        .serve(rmcp::transport::stdio())
        .await?
        .waiting()
        .await?;
    Ok(())
}
