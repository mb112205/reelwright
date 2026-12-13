//! M0-EXP-003 renderer (throwaway): renders 3840x2160 float frames with wgpu
//! and hands the Metal textures to Qt Quick, which composites them.
//!
//! Frames rotate through a ring of textures. Each call to `rw_viewer_frame`:
//!   1. polls wgpu (non-blocking) to learn which submitted frames have finished,
//!   2. submits the next frame into the oldest free slot,
//!   3. returns the newest *finished* frame for Qt to show.
//! No call blocks on the GPU.
//!
//! Every frame writes its frame number into the top row as 24 black/white
//! blocks (bit 0 at the left), so a captured image can be decoded independently.

use std::{
    ffi::c_void,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_metal::{MTLDevice, MTLTexture};

pub const WIDTH: u32 = 3840;
pub const HEIGHT: u32 = 2160;
/// Qt keeps up to ~3 frames in flight; 6 slots keep wgpu from overwriting
/// a texture Qt may still be sampling (no cross-queue fence in this experiment).
const RING: usize = 6;

const SHADER: &str = r#"
struct Params { frame: u32, _pad0: u32, _pad1: u32, _pad2: u32 };
@group(0) @binding(0) var out_tex: texture_storage_2d<rgba16float, write>;
@group(0) @binding(1) var<uniform> p: Params;

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = vec2<f32>(3840.0, 2160.0);
    if (id.x >= 3840u || id.y >= 2160u) { return; }
    let uv = vec2<f32>(id.xy) / size;
    let t = f32(p.frame) / 60.0;
    // Smooth gradient plus a moving bar: judder and tearing are easy to see.
    var c = vec3<f32>(uv.x, uv.y, 0.5 + 0.5 * sin(t + uv.x * 6.2831));
    let bar = fract(t * 0.25);
    if (abs(uv.x - bar) < 0.01) { c = vec3<f32>(1.0, 1.0, 1.0); }
    // Frame number: 24 blocks of 160x80 px along the top, white = 1.
    if (id.y < 80u) {
        let bit = id.x / 160u;
        let on = (p.frame >> bit) & 1u;
        let v = f32(on);
        c = vec3<f32>(v, v, v);
        // Thin red separators so blocks are countable by eye.
        if (id.x % 160u < 4u) { c = vec3<f32>(1.0, 0.0, 0.0); }
    }
    textureStore(out_tex, id.xy, vec4<f32>(c, 1.0));
}
"#;

struct Slot {
    texture: wgpu::Texture,
    raw: Retained<ProtocolObject<dyn MTLTexture>>,
    bind_group: wgpu::BindGroup,
    params: wgpu::Buffer,
    /// Frame number written into this slot, or u64::MAX when never used.
    frame: u64,
    /// Frame number finished on the GPU (set by the completion callback).
    done: Arc<AtomicU64>,
}

pub struct Viewer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    slots: Vec<Slot>,
    next_frame: u64,
    /// Index of the slot last returned to Qt.
    shown: Option<usize>,
    start: Instant,
    /// Total CPU-side time spent inside rw_viewer_frame, in microseconds.
    call_us: u64,
    calls: u64,
    /// GPU time stats (ms) gathered from completion callbacks.
    gpu_done_count: Arc<AtomicU64>,
}

#[repr(C)]
pub struct RwFrame {
    /// `id<MTLTexture>` of the frame to show, or null if none finished yet.
    pub texture: *mut c_void,
    /// Frame number in that texture.
    pub frame: u64,
    /// Frames submitted so far.
    pub submitted: u64,
    /// Frames finished on the GPU so far.
    pub completed: u64,
}

#[repr(C)]
pub struct RwInfo {
    /// `id<MTLDevice>` wgpu renders with.
    pub device: *mut c_void,
    pub width: u32,
    pub height: u32,
}

impl Viewer {
    fn new() -> Viewer {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::METAL;
        let instance = wgpu::Instance::new(desc);
        let adapter =
            pollster::block_on(instance.request_adapter(&Default::default())).expect("adapter");
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("device");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });
        let slots = (0..RING)
            .map(|_| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("viewer frame"),
                    size: wgpu::Extent3d {
                        width: WIDTH,
                        height: HEIGHT,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::STORAGE_BINDING
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                let raw = unsafe {
                    let hal = texture
                        .as_hal::<wgpu::hal::api::Metal>()
                        .expect("metal texture");
                    let r: Retained<ProtocolObject<dyn MTLTexture>> = hal.raw_handle().into();
                    r
                };
                let params = device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let view = texture.create_view(&Default::default());
                let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &pipeline.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: params.as_entire_binding(),
                        },
                    ],
                });
                Slot {
                    texture,
                    raw,
                    bind_group,
                    params,
                    frame: u64::MAX,
                    done: Arc::new(AtomicU64::new(u64::MAX)),
                }
            })
            .collect();
        Viewer {
            device,
            queue,
            pipeline,
            slots,
            next_frame: 0,
            shown: None,
            start: Instant::now(),
            call_us: 0,
            calls: 0,
            gpu_done_count: Arc::new(AtomicU64::new(0)),
        }
    }

    fn is_done(s: &Slot) -> bool {
        s.frame != u64::MAX && s.done.load(Ordering::Acquire) == s.frame
    }

    fn frame(&mut self) -> RwFrame {
        let t0 = Instant::now();
        // 1. Non-blocking: run completion callbacks for finished submissions.
        let _ = self.device.poll(wgpu::PollType::Poll);

        // 2. Newest finished frame becomes the one to show.
        let newest = (0..RING)
            .filter(|&i| Self::is_done(&self.slots[i]))
            .max_by_key(|&i| self.slots[i].frame);
        if let Some(i) = newest {
            self.shown = Some(i);
        }

        // 3. Submit the next frame into the oldest slot that is finished (or unused)
        //    and is not the one being shown.
        let free = (0..RING)
            .filter(|&i| Some(i) != self.shown)
            .filter(|&i| self.slots[i].frame == u64::MAX || Self::is_done(&self.slots[i]))
            .min_by_key(|&i| {
                let f = self.slots[i].frame;
                if f == u64::MAX { 0 } else { f + 1 }
            });
        if let Some(i) = free {
            let n = self.next_frame;
            self.next_frame += 1;
            let slot = &mut self.slots[i];
            slot.frame = n;
            self.queue
                .write_buffer(&slot.params, 0, &(n as u32).to_le_bytes().repeat(4));
            let mut enc = self.device.create_command_encoder(&Default::default());
            {
                let mut pass = enc.begin_compute_pass(&Default::default());
                pass.set_pipeline(&self.pipeline);
                pass.set_bind_group(0, &slot.bind_group, &[]);
                pass.dispatch_workgroups(WIDTH / 16, HEIGHT.div_ceil(16), 1);
            }
            self.queue.submit([enc.finish()]);
            let done = slot.done.clone();
            let count = self.gpu_done_count.clone();
            self.queue.on_submitted_work_done(move || {
                done.store(n, Ordering::Release);
                count.fetch_add(1, Ordering::Relaxed);
            });
        }

        self.call_us += t0.elapsed().as_micros() as u64;
        self.calls += 1;
        let _ = self.start;
        match self.shown {
            Some(i) => RwFrame {
                texture: Retained::as_ptr(&self.slots[i].raw) as *mut c_void,
                frame: self.slots[i].frame,
                submitted: self.next_frame,
                completed: self.gpu_done_count.load(Ordering::Relaxed),
            },
            None => RwFrame {
                texture: std::ptr::null_mut(),
                frame: 0,
                submitted: self.next_frame,
                completed: self.gpu_done_count.load(Ordering::Relaxed),
            },
        }
    }
}

/// Creates the renderer. Call from the thread that will call `rw_viewer_frame`.
#[unsafe(no_mangle)]
pub extern "C" fn rw_viewer_new() -> *mut Viewer {
    Box::into_raw(Box::new(Viewer::new()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rw_viewer_info(v: *mut Viewer) -> RwInfo {
    let v = unsafe { &*v };
    let hal = unsafe { v.device.as_hal::<wgpu::hal::api::Metal>() }.expect("metal");
    let dev: &ProtocolObject<dyn MTLDevice> = hal.raw_device();
    RwInfo {
        device: dev as *const _ as *mut c_void,
        width: WIDTH,
        height: HEIGHT,
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rw_viewer_frame(v: *mut Viewer) -> RwFrame {
    unsafe { &mut *v }.frame()
}

/// Mean CPU time spent inside `rw_viewer_frame`, in microseconds.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rw_viewer_mean_call_us(v: *mut Viewer) -> f64 {
    let v = unsafe { &*v };
    v.call_us as f64 / v.calls.max(1) as f64
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn rw_viewer_free(v: *mut Viewer) {
    if !v.is_null() {
        let v = unsafe { Box::from_raw(v) };
        let _ = v.device.poll(wgpu::PollType::wait_indefinitely());
        drop(v);
    }
}

#[allow(dead_code)]
fn _unused(s: &Slot) -> &wgpu::Texture {
    &s.texture
}
