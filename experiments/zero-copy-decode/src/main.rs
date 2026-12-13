//! M0-EXP-002 (throwaway): can VideoToolbox-decoded 4K ProRes frames reach
//! wgpu textures without CPU copies?
//!
//! Decode: AVAssetReader (VideoToolbox, hardware ProRes decoder) to
//! IOSurface-backed CVPixelBuffers, 10-bit 4:2:2 bi-planar ('x422').
//! Import: each IOSurface plane becomes an MTLTexture on wgpu's own MTLDevice
//! (`newTextureWithDescriptor:iosurface:plane:`), wrapped as a wgpu texture
//! through wgpu-hal. No CPU touches the pixels.
//!
//! Modes:
//!   verify  pixels vs FFmpeg reference decode, IOSurface identity, alias test
//!   bench   throughput and CPU time: decode only, zero-copy, and CPU-copy path

use std::{ptr::NonNull, time::Instant};

use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_av_foundation::{
    AVAssetReader, AVAssetReaderStatus, AVAssetReaderTrackOutput, AVMediaTypeVideo, AVURLAsset,
};
use objc2_core_foundation::CFString;
use objc2_core_media::CMSampleBuffer;
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBaseAddressOfPlane, CVPixelBufferGetBytesPerRowOfPlane,
    CVPixelBufferGetHeightOfPlane, CVPixelBufferGetIOSurface, CVPixelBufferGetPixelFormatType,
    CVPixelBufferGetPlaneCount, CVPixelBufferGetWidthOfPlane, CVPixelBufferLockBaseAddress,
    CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress, kCVPixelBufferIOSurfacePropertiesKey,
    kCVPixelBufferMetalCompatibilityKey, kCVPixelBufferPixelFormatTypeKey,
    kCVPixelFormatType_422YpCbCr10BiPlanarVideoRange,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};
use objc2_metal::{MTLDevice, MTLPixelFormat, MTLTexture, MTLTextureDescriptor, MTLTextureUsage};

const CLIP: &str = "media/prores422hq_2160p24.mov";
const CLIP_NOISE: &str = "media/prores422hq_2160p24_noise.mov";
const X422: u32 = kCVPixelFormatType_422YpCbCr10BiPlanarVideoRange;
/// 'RGhA': 64-bit RGBA half float, a format the decoder must convert into.
const RGHA: u32 = u32::from_be_bytes(*b"RGhA");

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "verify".into());
    let gpu = Gpu::new();
    println!("GPU: {}", gpu.name);
    match mode.as_str() {
        "verify" => verify(&gpu),
        "bench" => bench(&gpu),
        m => panic!("unknown mode {m}"),
    }
}

// ------------------------------------------------------------------ decode

struct Reader {
    _reader: Retained<AVAssetReader>,
    output: Retained<AVAssetReaderTrackOutput>,
}

fn cfkey(k: &CFString) -> &NSString {
    // CFString and NSString are toll-free bridged.
    unsafe { &*(k as *const CFString as *const NSString) }
}

impl Reader {
    fn open(path: &str, pixel_format: u32) -> Reader {
        unsafe {
            let url = NSURL::fileURLWithPath(&NSString::from_str(path));
            let asset = AVURLAsset::URLAssetWithURL_options(&url, None);
            #[allow(deprecated)]
            let tracks = asset.tracksWithMediaType(AVMediaTypeVideo.unwrap());
            let track = tracks.firstObject().expect("no video track");
            let empty: Retained<NSDictionary<NSString, NSNumber>> = NSDictionary::new();
            let fmt = NSNumber::new_u32(pixel_format);
            let yes = NSNumber::new_bool(true);
            let keys: [&NSString; 3] = [
                cfkey(kCVPixelBufferPixelFormatTypeKey),
                cfkey(kCVPixelBufferMetalCompatibilityKey),
                cfkey(kCVPixelBufferIOSurfacePropertiesKey),
            ];
            let values: [&objc2::runtime::AnyObject; 3] = [&fmt, &yes, &empty];
            let settings = NSDictionary::from_slices(&keys, &values);
            let output = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
                &track,
                Some(&settings),
            );
            output.setAlwaysCopiesSampleData(false);
            let reader = AVAssetReader::assetReaderWithAsset_error(&asset).expect("reader");
            reader.addOutput(&output);
            assert!(reader.startReading(), "startReading failed");
            assert_eq!(reader.status(), AVAssetReaderStatus::Reading);
            Reader {
                _reader: reader,
                output,
            }
        }
    }

    /// Next decoded frame, kept alive by the sample buffer.
    fn next(&self) -> Option<Frame> {
        let sample = unsafe { self.output.copyNextSampleBuffer() }?;
        let pb = unsafe { sample.image_buffer() }?;
        Some(Frame {
            _sample: sample,
            pb,
        })
    }
}

struct Frame {
    _sample: Retained<CMSampleBuffer>,
    pb: objc2_core_foundation::CFRetained<CVPixelBuffer>,
}

// ------------------------------------------------------------------ GPU

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    name: String,
}

impl Gpu {
    fn new() -> Gpu {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::METAL;
        let instance = wgpu::Instance::new(desc);
        let adapter =
            pollster::block_on(instance.request_adapter(&Default::default())).expect("adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::TEXTURE_FORMAT_16BIT_NORM,
            ..Default::default()
        }))
        .expect("device");
        Gpu {
            device,
            queue,
            name: adapter.get_info().name,
        }
    }

    fn mtl_device(&self) -> Retained<ProtocolObject<dyn MTLDevice>> {
        let hal = unsafe { self.device.as_hal::<wgpu::hal::api::Metal>() }.expect("metal");
        hal.raw_device().clone()
    }

    /// Wraps plane `plane` of the pixel buffer's IOSurface as a wgpu texture. No copy:
    /// the MTLTexture is backed by the IOSurface's memory.
    fn import_plane(
        &self,
        mtl: &ProtocolObject<dyn MTLDevice>,
        pb: &CVPixelBuffer,
        plane: usize,
    ) -> (wgpu::Texture, Retained<ProtocolObject<dyn MTLTexture>>) {
        let surface = CVPixelBufferGetIOSurface(Some(pb)).expect("pixel buffer has no IOSurface");
        let w = CVPixelBufferGetWidthOfPlane(pb, plane);
        let h = CVPixelBufferGetHeightOfPlane(pb, plane);
        let (mtl_fmt, wgpu_fmt) = match plane {
            0 => (MTLPixelFormat::R16Unorm, wgpu::TextureFormat::R16Unorm),
            _ => (MTLPixelFormat::RG16Unorm, wgpu::TextureFormat::Rg16Unorm),
        };
        let raw = unsafe {
            let desc =
                MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                    mtl_fmt, w, h, false,
                );
            desc.setUsage(MTLTextureUsage::ShaderRead);
            mtl.newTextureWithDescriptor_iosurface_plane(&desc, &surface, plane)
                .expect("newTextureWithDescriptor:iosurface:plane: failed")
        };
        let size = wgpu::Extent3d {
            width: w as u32,
            height: h as u32,
            depth_or_array_layers: 1,
        };
        let hal_tex = unsafe {
            wgpu::hal::metal::Device::texture_from_raw(
                raw.clone(),
                wgpu_fmt,
                objc2_metal::MTLTextureType::Type2D,
                1,
                1,
                wgpu::hal::CopyExtent {
                    width: size.width,
                    height: size.height,
                    depth: 1,
                },
                None,
            )
        };
        let tex = unsafe {
            self.device
                .create_texture_from_hal::<wgpu::hal::api::Metal>(
                    hal_tex,
                    &wgpu::TextureDescriptor {
                        label: Some("decoded plane"),
                        size,
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu_fmt,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    },
                    wgpu::TextureUses::RESOURCE,
                    true,
                )
        };
        (tex, raw)
    }

    /// CPU-copy path for comparison: lock the pixel buffer and upload each plane.
    fn upload_planes(&self, pb: &CVPixelBuffer) -> [wgpu::Texture; 2] {
        unsafe { CVPixelBufferLockBaseAddress(pb, CVPixelBufferLockFlags::ReadOnly) };
        let tex = std::array::from_fn(|plane| {
            let w = CVPixelBufferGetWidthOfPlane(pb, plane) as u32;
            let h = CVPixelBufferGetHeightOfPlane(pb, plane) as u32;
            let stride = CVPixelBufferGetBytesPerRowOfPlane(pb, plane);
            let base = CVPixelBufferGetBaseAddressOfPlane(pb, plane) as *const u8;
            let bytes = unsafe { std::slice::from_raw_parts(base, stride * h as usize) };
            let format = if plane == 0 {
                wgpu::TextureFormat::R16Unorm
            } else {
                wgpu::TextureFormat::Rg16Unorm
            };
            let size = wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            };
            let t = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("uploaded plane"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.queue.write_texture(
                t.as_image_copy(),
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride as u32),
                    rows_per_image: Some(h),
                },
                size,
            );
            t
        });
        unsafe { CVPixelBufferUnlockBaseAddress(pb, CVPixelBufferLockFlags::ReadOnly) };
        tex
    }

    fn wait(&self) {
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .expect("poll");
    }
}

// ------------------------------------------------------------------ shaders

/// Reads both planes back as 10-bit code values (for verification only).
const READBACK_WGSL: &str = r#"
@group(0) @binding(0) var y_tex: texture_2d<f32>;
@group(0) @binding(1) var c_tex: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> out_y: array<u32>;
@group(0) @binding(3) var<storage, read_write> out_c: array<u32>;

fn code(v: f32) -> u32 { return u32(round(v * 65535.0)) >> 6u; }

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let dy = textureDimensions(y_tex);
    if (id.x < dy.x && id.y < dy.y) {
        out_y[id.y * dy.x + id.x] = code(textureLoad(y_tex, id.xy, 0).r);
    }
    let dc = textureDimensions(c_tex);
    if (id.x < dc.x && id.y < dc.y) {
        let c = textureLoad(c_tex, id.xy, 0);
        // Pack Cb in the low 16 bits, Cr in the high 16 bits.
        out_c[id.y * dc.x + id.x] = code(c.r) | (code(c.g) << 16u);
    }
}
"#;

/// The real first step of the render graph: 10-bit video-range Rec.709 YCbCr
/// 4:2:2 to float RGB (no color management here; that is M0-EXP-001's job).
const CONVERT_WGSL: &str = r#"
@group(0) @binding(0) var y_tex: texture_2d<f32>;
@group(0) @binding(1) var c_tex: texture_2d<f32>;
@group(0) @binding(2) var out_tex: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(16, 16)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
    let d = textureDimensions(y_tex);
    if (id.x >= d.x || id.y >= d.y) { return; }
    let y = (textureLoad(y_tex, id.xy, 0).r * 65535.0 / 64.0 - 64.0) / 876.0;
    let c = (textureLoad(c_tex, vec2<u32>(id.x / 2u, id.y), 0).rg * 65535.0 / 64.0 - 512.0) / 896.0;
    let r = y + 1.5748 * c.y;
    let g = y - 0.1873 * c.x - 0.4681 * c.y;
    let b = y + 1.8556 * c.x;
    textureStore(out_tex, id.xy, vec4<f32>(r, g, b, 1.0));
}
"#;

fn pipeline(gpu: &Gpu, src: &str) -> wgpu::ComputePipeline {
    let module = gpu
        .device
        .create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(src.into()),
        });
    gpu.device
        .create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        })
}

fn view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&Default::default())
}

// ------------------------------------------------------------------ verify

fn read_buffer(gpu: &Gpu, src: &wgpu::Buffer) -> Vec<u32> {
    let size = src.size();
    let read = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.copy_buffer_to_buffer(src, 0, &read, 0, size);
    gpu.queue.submit([enc.finish()]);
    read.slice(..)
        .map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    gpu.wait();
    let data = read.slice(..).get_mapped_range().expect("mapped");
    bytemuck::cast_slice::<u8, u32>(&data).to_vec()
}

/// Runs the readback shader over imported planes; returns (Y codes, packed CbCr codes).
fn read_planes(
    gpu: &Gpu,
    pipe: &wgpu::ComputePipeline,
    y: &wgpu::Texture,
    c: &wgpu::Texture,
) -> (Vec<u32>, Vec<u32>) {
    let mk = |t: &wgpu::Texture| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (t.width() * t.height() * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        })
    };
    let (by, bc) = (mk(y), mk(c));
    let (vy, vc) = (view(y), view(c));
    let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipe.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&vy),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&vc),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: by.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: bc.as_entire_binding(),
            },
        ],
    });
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_compute_pass(&Default::default());
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &bg, &[]);
        pass.dispatch_workgroups(y.width().div_ceil(16), y.height().div_ceil(16), 1);
    }
    gpu.queue.submit([enc.finish()]);
    gpu.wait();
    (read_buffer(gpu, &by), read_buffer(gpu, &bc))
}

fn verify(gpu: &Gpu) {
    let mtl = gpu.mtl_device();
    let pipe = pipeline(gpu, READBACK_WGSL);
    // VERIFY_NOISE=1 checks the high-bitrate clip (frames 0, 47, 95) instead.
    let noise = std::env::var_os("VERIFY_NOISE").is_some();
    // VERIFY_VT_REF=1 compares against FFmpeg driving VideoToolbox instead of FFmpeg's own decoder.
    let vt = if std::env::var_os("VERIFY_VT_REF").is_some() {
        "vt_"
    } else {
        ""
    };
    let (clip, prefix, picks) = if noise {
        (CLIP_NOISE, "noise_ref_frame", [0, 47, 95])
    } else {
        (CLIP, "ref_frame", [0, 23, 47])
    };
    let reader = Reader::open(clip, X422);
    let mut all_ok = true;
    let mut index = 0;
    while let Some(frame) = reader.next() {
        let pb = &*frame.pb;
        if index == 0 {
            let f = CVPixelBufferGetPixelFormatType(pb);
            println!(
                "decoded format '{}', planes {}, Y {}x{}, CbCr {}x{}",
                String::from_utf8_lossy(&f.to_be_bytes()),
                CVPixelBufferGetPlaneCount(pb),
                CVPixelBufferGetWidthOfPlane(pb, 0),
                CVPixelBufferGetHeightOfPlane(pb, 0),
                CVPixelBufferGetWidthOfPlane(pb, 1),
                CVPixelBufferGetHeightOfPlane(pb, 1)
            );
            assert_eq!(f, X422);
        }
        if !picks.contains(&index) {
            index += 1;
            continue;
        }
        let (ty, my) = gpu.import_plane(&mtl, pb, 0);
        let (tc, mc) = gpu.import_plane(&mtl, pb, 1);

        // 1. Identity: both Metal textures sit on the decoder's IOSurface.
        let sid = CVPixelBufferGetIOSurface(Some(pb)).unwrap().id();
        let ids = [my.iosurface().unwrap().id(), mc.iosurface().unwrap().id()];
        let same = ids.iter().all(|&i| i == sid);

        // 2. Pixels vs FFmpeg's independent decode of the same frame.
        let (gy, gc) = read_planes(gpu, &pipe, &ty, &tc);
        // Negative control: WRONG_REF=1 compares against a different frame's reference.
        let ref_index = if std::env::var_os("WRONG_REF").is_some() {
            [picks[1], picks[2], picks[0]][picks.iter().position(|&i| i == index).unwrap()]
        } else {
            index
        };
        let reference =
            std::fs::read(format!("media/{vt}{prefix}{ref_index}.yuv")).expect("reference");
        let refp: &[u16] = bytemuck::cast_slice(&reference);
        let (w, h) = (ty.width() as usize, ty.height() as usize);
        let cw = w / 2;
        let (ry, rest) = refp.split_at(w * h);
        let (ru, rv) = rest.split_at(cw * h);
        let mut stats = Diff::default();
        for i in 0..w * h {
            stats.add(gy[i], ry[i]);
        }
        for i in 0..cw * h {
            stats.add(gc[i] & 0xffff, ru[i]);
            stats.add(gc[i] >> 16, rv[i]);
        }
        let ok = same && stats.max <= 1;
        all_ok &= ok;
        println!(
            "frame {index:2}: IOSurface ids decoder={sid} Y-texture={} CbCr-texture={} same={same} | vs FFmpeg: {} samples, exact {:.4}%, max |Δ| {} code values, mean |Δ| {:.5} | {}",
            ids[0],
            ids[1],
            stats.n,
            100.0 * stats.exact as f64 / stats.n as f64,
            stats.max,
            stats.sum as f64 / stats.n as f64,
            if ok { "ok" } else { "FAIL" }
        );

        // 3. Alias test (frame 0): write into the IOSurface from the CPU *after* import;
        // if the wgpu texture were a copy, the GPU would not see the change.
        if index == 0 {
            let marker: u16 = 1000; // 10-bit code value, stored MSB-aligned
            let before = gy[0];
            unsafe {
                CVPixelBufferLockBaseAddress(pb, CVPixelBufferLockFlags(0));
                let p = CVPixelBufferGetBaseAddressOfPlane(pb, 0) as *mut u16;
                *p = marker << 6;
                CVPixelBufferUnlockBaseAddress(pb, CVPixelBufferLockFlags(0));
            }
            let (gy2, _) = read_planes(gpu, &pipe, &ty, &tc);
            let seen = gy2[0];
            let aliased = seen == marker as u32 && before != marker as u32;
            all_ok &= aliased;
            println!(
                "alias test: Y(0,0) before={before}, CPU wrote {marker} into the IOSurface after import, GPU now reads {seen} -> {}",
                if aliased {
                    "same memory (no copy)"
                } else {
                    "FAIL: texture is not the decoder's memory"
                }
            );
        }
        drop(frame);
        index += 1;
    }
    println!("frames decoded: {index}");
    println!("verify: {}", if all_ok { "PASS" } else { "FAIL" });
    std::process::exit(if all_ok { 0 } else { 1 });
}

#[derive(Default)]
struct Diff {
    n: u64,
    exact: u64,
    max: u32,
    sum: u64,
}

impl Diff {
    fn add(&mut self, got: u32, want: u16) {
        let d = got.abs_diff(want as u32);
        self.n += 1;
        self.exact += (d == 0) as u64;
        self.max = self.max.max(d);
        self.sum += d as u64;
    }
}

// ------------------------------------------------------------------ bench

fn cpu_seconds() -> f64 {
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut ru) };
    let t = |tv: libc::timeval| tv.tv_sec as f64 + tv.tv_usec as f64 * 1e-6;
    t(ru.ru_utime) + t(ru.ru_stime)
}

#[derive(Clone, Copy, PartialEq)]
enum Path {
    DecodeOnly,
    ZeroCopy,
    CpuCopy,
}

fn bench(gpu: &Gpu) {
    let mtl = gpu.mtl_device();
    let pipe = pipeline(gpu, CONVERT_WGSL);
    let out = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rgb"),
        size: wgpu::Extent3d {
            width: 3840,
            height: 2160,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::STORAGE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let out_view = view(&out);

    println!("| Clip | Decoder output | Path | Frames | Frames/s | Wall ms/frame | CPU ms/frame |");
    println!("| --- | --- | --- | --- | --- | --- | --- |");
    let runs: &[(&str, u32, Path)] = &[
        (CLIP_NOISE, RGHA, Path::DecodeOnly),
        (CLIP_NOISE, X422, Path::DecodeOnly),
        (CLIP_NOISE, X422, Path::ZeroCopy),
        (CLIP_NOISE, X422, Path::CpuCopy),
        (CLIP, X422, Path::ZeroCopy),
        (CLIP, X422, Path::CpuCopy),
    ];
    for &(clip, fmt, path) in runs {
        let reader = Reader::open(clip, fmt);
        let cpu0 = cpu_seconds();
        let t0 = Instant::now();
        let mut n = 0u32;
        while let Some(frame) = reader.next() {
            let pb = &*frame.pb;
            let planes = match path {
                Path::DecodeOnly => None,
                Path::ZeroCopy => {
                    let (y, _) = gpu.import_plane(&mtl, pb, 0);
                    let (c, _) = gpu.import_plane(&mtl, pb, 1);
                    Some([y, c])
                }
                Path::CpuCopy => Some(gpu.upload_planes(pb)),
            };
            if let Some([y, c]) = planes {
                let (vy, vc) = (view(&y), view(&c));
                let bg = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &pipe.get_bind_group_layout(0),
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&vy),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&vc),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::TextureView(&out_view),
                        },
                    ],
                });
                let mut enc = gpu.device.create_command_encoder(&Default::default());
                {
                    let mut pass = enc.begin_compute_pass(&Default::default());
                    pass.set_pipeline(&pipe);
                    pass.set_bind_group(0, &bg, &[]);
                    pass.dispatch_workgroups(3840 / 16, 2160 / 16, 1);
                }
                gpu.queue.submit([enc.finish()]);
                // The frame (and its IOSurface) must outlive the GPU work.
                gpu.wait();
            }
            drop(frame);
            n += 1;
        }
        let wall = t0.elapsed().as_secs_f64();
        let cpu = cpu_seconds() - cpu0;
        let name = |p: Path| match p {
            Path::DecodeOnly => "decode only",
            Path::ZeroCopy => "zero-copy import + YCbCr->RGB on GPU",
            Path::CpuCopy => "CPU copy (lock + upload) + YCbCr->RGB on GPU",
        };
        println!(
            "| `{}` | `{}` | {} | {n} | {:.1} | {:.2} | {:.2} |",
            clip.trim_start_matches("media/"),
            String::from_utf8_lossy(&fmt.to_be_bytes()),
            name(path),
            n as f64 / wall,
            wall * 1e3 / n as f64,
            cpu * 1e3 / n as f64
        );
    }
}

#[allow(dead_code)]
fn _assert_nonnull(_: NonNull<u8>) {}
