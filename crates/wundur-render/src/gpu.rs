//! Drawing on the GPU (wgpu: Metal on macOS, DX12 or Vulkan on Windows), frames read back as
//! images, behind the same [`FrameRenderer`] as the CPU renderer. The same studio light, floor
//! shadow, backdrop, materials and texture sampling as `raster.rs`, so a model looks the same
//! in a tab as in `look_at_model`; edges are smoothed with 4× multisampling.
//!
//! gpui shows frames as images (its `surface()` element only takes video buffers), so a frame
//! is copied back after drawing; on shared-memory machines that's a copy within memory.
//!
//! With no usable GPU it draws on the CPU instead ([`GpuRenderer::name`] says which).

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, mpsc};

use glam::{Mat4, Vec3, Vec4};
use image::RgbaImage;

use crate::gltf::{Alpha, Lit, Material, Model, TexRef};
use crate::pose::Scene;
use crate::raster::{Camera, Lights, Shadow};
use crate::view::{CpuRenderer, FrameRenderer, FrameSpec};

const SAMPLES: u32 = 4;
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// The light on skin, and how far away it is.
const GLOW: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Draws on the GPU when there is one, else on the CPU.
pub struct GpuRenderer {
    gpu: Option<Gpu>,
    tried: bool,
    cpu: CpuRenderer,
}

impl Default for GpuRenderer {
    fn default() -> Self {
        GpuRenderer { gpu: None, tried: false, cpu: CpuRenderer }
    }
}

impl GpuRenderer {
    /// Starts the GPU now (else on the first frame). Whether there is one.
    pub fn start(&mut self) -> bool {
        if !self.tried {
            self.tried = true;
            self.gpu = shared().map(|s| Gpu { s, loaded: None, target: None });
        }
        self.gpu.is_some()
    }
}

impl FrameRenderer for GpuRenderer {
    fn name(&self) -> &'static str {
        if self.gpu.is_some() { "GPU" } else { "CPU" }
    }

    fn render(&mut self, model: &Model, scene: &Scene, cam: &Camera, spec: &FrameSpec) -> RgbaImage {
        self.start();
        match &mut self.gpu {
            Some(g) => g.render(model, scene, cam, spec),
            None => self.cpu.render(model, scene, cam, spec),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 3],
    nrm: [f32; 3],
    uv0: [f32; 2],
    uv1: [f32; 2],
    col: [f32; 4],
}

/// The frame's uniforms (WGSL `Frame`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameU {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    /// Direction to each light.
    light: [[f32; 4]; 3],
    /// Each light's colour times its strength.
    light_col: [[f32; 4]; 3],
    /// Direction to the key light, w: the tone curve that keeps colours.
    key: [f32; 4],
    /// Sky colour, w: ambient.
    sky: [f32; 4],
    /// Ground colour, w: environment.
    ground: [f32; 4],
    /// Key light colour, w: shading (0 material, 1 toon, 2 unlit, 3 clay).
    key_col: [f32; 4],
    /// x: floor y, y: floor on, z: backdrop (0 light, 1 dark, 2 a portrait's, 3 a rainy night's), w: viewport height.
    floor: [f32; 4],
    /// x, y: shadow origin; z: cell; w: cells a side.
    shadow: [f32; 4],
    /// From the world to where the key light sees it.
    seen: [[f32; 4]; 4],
    /// What light can't get past: x: on, y: how wide the map is, z: how deep, w: how many texels it has.
    cast: [f32; 4],
}

/// One texture slot of a material (WGSL `Slot`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default)]
struct SlotU {
    /// x: present, y: uv set, z: amount (normal scale, occlusion strength), w: has transform.
    info: [f32; 4],
    /// offset xy, scale zw.
    xform: [f32; 4],
    /// x: rotation. Of the first: half a drawn line's width; of the second: its colour.
    rot: [f32; 4],
}

/// A material (WGSL `Mat`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MatU {
    base: [f32; 4],
    /// xyz emissive, w unlit.
    emissive: [f32; 4],
    /// x metallic, y roughness, z alpha cutoff (0: none).
    pbr: [f32; 4],
    slots: [SlotU; 5],
}

/// How a picture is sampled: wrapped across and down, nearest, with mipmaps, along what is seen aslant.
type Sampled = (u32, u32, bool, bool, bool);

/// The device and what every renderer shares: started once, for the whole app.
struct Shared {
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// What the key light sees, for the shadows on skin and hair.
    seen: wgpu::RenderPipeline,
    seen_layout: wgpu::BindGroupLayout,
    frame_layout: wgpu::BindGroupLayout,
    mat_layout: wgpu::BindGroupLayout,
    /// By (double sided, flat, the soft part of [`Alpha::Soft`]).
    pipelines: HashMap<(bool, bool, For), wgpu::RenderPipeline>,
    /// By (double sided, flat): only the light on it is drawn.
    glowing: HashMap<(bool, bool), wgpu::RenderPipeline>,
    backdrop: wgpu::RenderPipeline,
    samplers: Mutex<HashMap<Sampled, wgpu::Sampler>>,
    white: wgpu::TextureView,
    magenta: wgpu::TextureView,
}

/// The GPU, started the first time any renderer needs it (`None`: there isn't a usable one).
fn shared() -> Option<&'static Shared> {
    static SHARED: OnceLock<Option<Shared>> = OnceLock::new();
    SHARED.get_or_init(Shared::new).as_ref()
}

/// One renderer's own: the model it last drew, uploaded, and its frame.
struct Gpu {
    s: &'static Shared,
    loaded: Option<Loaded>,
    target: Option<Target>,
}

struct Loaded {
    /// The model, its materials, and its textures.
    key: (usize, Vec<Material>, Vec<Option<u64>>),
    /// Per material (and one more: glTF's default material).
    mats: Vec<wgpu::BindGroup>,
}

struct Target {
    size: (u32, u32),
    msaa: wgpu::TextureView,
    resolve: wgpu::Texture,
    depth: wgpu::TextureView,
    readback: wgpu::Buffer,
    row: u32,
    /// The light on what light goes into, and how far away it is; made once there is any.
    glow: Option<[wgpu::TextureView; 2]>,
}

/// What a model is drawn for: to be seen, to be blended over that, for the light on its skin, or to be
/// seen as strands, whose edges cover part of a pixel.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum For {
    Seen,
    Soft,
    Glow,
    Strands,
}

impl Shared {
    fn new() -> Option<Shared> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::PRIMARY, ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).ok()?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor { label: Some("wundur-render"), ..Default::default() })).ok()?;
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("wundur-render"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let uniform = |binding: u32, vis: wgpu::ShaderStages| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vis,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let frag = wgpu::ShaderStages::FRAGMENT;
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[
                uniform(0, both),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: frag,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
            ],
        });
        // Drawing the map itself, it isn't there to be read.
        let seen_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("seen"), entries: &[uniform(0, both)] });
        let mut entries = vec![uniform(0, both)];
        for i in 0..5u32 {
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: 1 + i * 2,
                visibility: frag,
                ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                count: None,
            });
            entries.push(wgpu::BindGroupLayoutEntry { binding: 2 + i * 2, visibility: frag, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None });
        }
        let mat_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("material"), entries: &entries });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("model"), bind_group_layouts: &[Some(&frame_layout), Some(&mat_layout)], immediate_size: 0 });
        let seen_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("seen"), bind_group_layouts: &[Some(&seen_layout), Some(&mat_layout)], immediate_size: 0 });
        let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2, 4 => Float32x4];
        let seen = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("seen"),
            layout: Some(&seen_pipeline_layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_seen"), compilation_options: Default::default(), buffers: &[Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_seen"), compilation_options: Default::default(), targets: &[] }),
            multiview_mask: None,
            cache: None,
        });
        let backdrop_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("backdrop"), bind_group_layouts: &[Some(&frame_layout)], immediate_size: 0 });
        let backdrop = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("backdrop"),
            layout: Some(&backdrop_layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_backdrop"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(false), depth_compare: Some(wgpu::CompareFunction::Always), stencil: Default::default(), bias: Default::default() }),
            multisample: wgpu::MultisampleState { count: SAMPLES, ..Default::default() },
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_backdrop"), compilation_options: Default::default(), targets: &[Some(COLOR.into())] }),
            multiview_mask: None,
            cache: None,
        });
        let tex1 = |c: [u8; 4]| {
            let t = device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: COLOR,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(t.as_image_copy(), &c, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4), rows_per_image: None }, wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 });
            t.create_view(&Default::default())
        };
        let white = tex1([255; 4]);
        let magenta = tex1([255, 0, 255, 255]);
        let (mut pipelines, mut glowing) = (HashMap::new(), HashMap::new());
        for double_sided in [false, true] {
            for flat in [false, true] {
                for what in [For::Seen, For::Soft, For::Strands] {
                    pipelines.insert((double_sided, flat, what), Self::pipeline(&device, &module, &pipeline_layout, double_sided, flat, what));
                }
                glowing.insert((double_sided, flat), Self::pipeline(&device, &module, &pipeline_layout, double_sided, flat, For::Glow));
            }
        }
        Some(Shared { device, queue, seen, seen_layout, frame_layout, mat_layout, pipelines, glowing, backdrop, samplers: Mutex::new(HashMap::new()), white, magenta })
    }

    fn pipeline(device: &wgpu::Device, module: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, double_sided: bool, flat: bool, what: For) -> wgpu::RenderPipeline {
        {
            let attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2, 3 => Float32x2, 4 => Float32x4];
            let (soft, glow, strands) = (what == For::Soft, what == For::Glow, what == For::Strands);
            let constants = [("FLAT", if flat { 1.0 } else { 0.0 }), ("SOFT", if soft { 1.0 } else { 0.0 }), ("GLOW", if glow { 1.0 } else { 0.0 }), ("STRANDS", if strands { 1.0 } else { 0.0 })];
            // How much of a pixel a strand covers is not how solid the picture is there.
            let target = wgpu::ColorTargetState { write_mask: if strands { wgpu::ColorWrites::COLOR } else { wgpu::ColorWrites::ALL }, blend: soft.then_some(wgpu::BlendState::ALPHA_BLENDING), ..if glow { GLOW } else { COLOR }.into() };
            let opts = wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("model"),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some("vs_model"),
                    compilation_options: opts.clone(),
                    buffers: &[Some(wgpu::VertexBufferLayout { array_stride: std::mem::size_of::<Vertex>() as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attrs })],
                },
                primitive: wgpu::PrimitiveState { cull_mode: if double_sided { None } else { Some(wgpu::Face::Back) }, front_face: wgpu::FrontFace::Ccw, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState { format: DEPTH, depth_write_enabled: Some(!soft), depth_compare: Some(wgpu::CompareFunction::Less), stencil: Default::default(), bias: Default::default() }),
                multisample: wgpu::MultisampleState { count: if glow { 1 } else { SAMPLES }, alpha_to_coverage_enabled: strands, ..Default::default() },
                fragment: Some(wgpu::FragmentState { module, entry_point: Some("fs_model"), compilation_options: opts, targets: &[Some(target)] }),
                multiview_mask: None,
                cache: None,
            })
        }
    }

    /// (`long`: for what is much finer across than along, as strands are.)
    fn sampler(&self, r: &TexRef, long: bool) -> wgpu::Sampler {
        let long = long && r.mipmaps && !r.nearest;
        let key = (r.wrap[0], r.wrap[1], r.nearest, r.mipmaps, long);
        self.samplers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(key)
            .or_insert_with(|| {
                let mode = |w: u32| match w {
                    33071 => wgpu::AddressMode::ClampToEdge,
                    33648 => wgpu::AddressMode::MirrorRepeat,
                    _ => wgpu::AddressMode::Repeat,
                };
                let f = if r.nearest { wgpu::FilterMode::Nearest } else { wgpu::FilterMode::Linear };
                self.device.create_sampler(&wgpu::SamplerDescriptor {
                    address_mode_u: mode(r.wrap[0]),
                    address_mode_v: mode(r.wrap[1]),
                    mag_filter: f,
                    min_filter: f,
                    mipmap_filter: if r.mipmaps { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest },
                    lod_max_clamp: if r.mipmaps { 32.0 } else { 0.0 },
                    anisotropy_clamp: if long { 8 } else { 1 },
                    ..Default::default()
                })
            })
            .clone()
    }

    fn buffer(&self, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        let size = (bytes.len() as u64).max(16).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT);
        let b = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut padded = bytes.to_vec();
        padded.resize(size as usize, 0);
        self.queue.write_buffer(&b, 0, &padded);
        b
    }
}

impl Gpu {
    /// Upload `model`'s textures and materials, unless it's the one already uploaded.
    fn load(&mut self, model: &Model) {
        let key = (model as *const Model as usize, model.materials.clone(), model.images.iter().map(|t| t.as_ref().map(|t| t.id)).collect());
        if self.loaded.as_ref().is_some_and(|l| l.key == key) {
            return;
        }
        let views: Vec<Option<wgpu::TextureView>> = model
            .images
            .iter()
            .map(|img| {
                let t = img.as_ref()?;
                let (w, h, _) = t.levels[0];
                let tex = self.s.device.create_texture(&wgpu::TextureDescriptor {
                    label: None,
                    size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                    mip_level_count: t.levels.len() as u32,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: COLOR,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                for (level, (lw, lh, px)) in t.levels.iter().enumerate() {
                    self.s.queue.write_texture(
                        wgpu::TexelCopyTextureInfo { texture: &tex, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                        px,
                        wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(lw * 4), rows_per_image: None },
                        wgpu::Extent3d { width: *lw, height: *lh, depth_or_array_layers: 1 },
                    );
                }
                Some(tex.create_view(&Default::default()))
            })
            .collect();
        let default = DEFAULT_MATERIAL.clone();
        let mut mats = Vec::new();
        for m in model.materials.iter().chain(std::iter::once(&default)) {
            let refs = [&m.base_tex, &m.mr_tex, &m.normal_tex, &m.occlusion_tex, &m.emissive_tex];
            let mut u = MatU {
                base: m.base.to_array(),
                emissive: [m.emissive.x, m.emissive.y, m.emissive.z, if m.lit == Lit::Line { 2.0 } else if m.lit == Lit::Shell { 1.25 } else if m.unlit { 1.0 } else { 0.0 }],
                pbr: [
                    m.metallic,
                    m.roughness,
                    match m.alpha {
                        Alpha::Mask(c) => c.max(1e-6),
                        Alpha::Blend => 0.5,
                        Alpha::Soft(c) => c,
                        Alpha::Opaque => 0.0,
                    },
                    match m.lit {
                        Lit::Plain | Lit::Line | Lit::Shell => 0.0,
                        Lit::Skin => 1.0,
                        Lit::Deep(k) => 1.0 + 0.25 * k as f32 / 255.0,
                        Lit::Hair => 2.0,
                        Lit::Strands => 2.25,
                        Lit::Toned => 2.4,
                        Lit::Eye => 3.0,
                        Lit::Clear => 4.0,
                        Lit::Glass => 5.0,
                    },
                ],
                slots: [SlotU::default(); 5],
            };
            let mut bound: Vec<(wgpu::TextureView, wgpu::Sampler)> = Vec::new();
            for (i, r) in refs.iter().enumerate() {
                match r {
                    Some(r) => {
                        // Normal and occlusion maps without an image are left out; the others
                        // show magenta, as on the CPU.
                        let skip = (i == 2 || i == 3) && r.image.is_none();
                        let view = r.image.and_then(|k| views.get(k).cloned().flatten());
                        let (x, y, rot) = match r.transform {
                            Some((off, rot, scale)) => ([off.x, off.y, scale.x, scale.y], 1.0, rot),
                            None => ([0.0, 0.0, 1.0, 1.0], 0.0, 0.0),
                        };
                        u.slots[i] = SlotU { info: [if skip { 0.0 } else { 1.0 }, r.tex_coord as f32, r.amount, y], xform: x, rot: [rot, 0.0, 0.0, 0.0] };
                        bound.push((view.unwrap_or_else(|| self.s.magenta.clone()), self.s.sampler(r, m.lit == Lit::Strands)));
                    }
                    None => bound.push((self.s.white.clone(), self.s.sampler(&PLAIN, false))),
                }
            }
            // What nothing else needs of the slots says how a line is drawn.
            if let Some(d) = m.drawn {
                u.slots[0].rot[1] = d.half;
                u.slots[1].rot[1..].copy_from_slice(&d.color.to_array());
            }
            let buf = self.s.buffer(bytemuck::bytes_of(&u), wgpu::BufferUsages::UNIFORM);
            let mut entries = vec![wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }];
            for (i, (v, s)) in bound.iter().enumerate() {
                entries.push(wgpu::BindGroupEntry { binding: 1 + i as u32 * 2, resource: wgpu::BindingResource::TextureView(v) });
                entries.push(wgpu::BindGroupEntry { binding: 2 + i as u32 * 2, resource: wgpu::BindingResource::Sampler(s) });
            }
            mats.push(self.s.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.s.mat_layout, entries: &entries }));
        }
        self.loaded = Some(Loaded { key, mats });
    }

    fn target(&mut self, w: u32, h: u32) -> &Target {
        if self.target.as_ref().is_none_or(|t| t.size != (w, h)) {
            let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
            let make = |format, samples, usage| {
                self.s.device.create_texture(&wgpu::TextureDescriptor { label: None, size, mip_level_count: 1, sample_count: samples, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] })
            };
            let msaa = make(COLOR, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
            let resolve = make(COLOR, 1, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
            let depth = make(DEPTH, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
            let row = (w * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
            let readback = self.s.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
            self.target = Some(Target { size: (w, h), msaa, resolve, depth, readback, row, glow: None });
        }
        self.target.as_ref().unwrap()
    }

    fn render(&mut self, model: &Model, scene: &Scene, cam: &Camera, spec: &FrameSpec) -> RgbaImage {
        let (w, h) = (spec.width.max(1), spec.height.max(1));
        self.load(model);
        // Geometry, grouped into draws by material and flat shading.
        let verts: Vec<Vertex> = (0..scene.pos.len())
            .map(|i| Vertex {
                pos: scene.pos[i].to_array(),
                nrm: scene.nrm.get(i).copied().unwrap_or(Vec3::Y).to_array(),
                uv0: scene.uv0.get(i).map(|v| v.to_array()).unwrap_or_default(),
                uv1: scene.uv1.get(i).map(|v| v.to_array()).unwrap_or_default(),
                col: scene.col.get(i).copied().unwrap_or(Vec4::ONE).to_array(),
            })
            .collect();
        let default_mat = model.materials.len();
        let mut groups: HashMap<(usize, bool), Vec<u32>> = HashMap::new();
        for (t, tri) in scene.tris.iter().enumerate() {
            let m = scene.tri_mat[t].map(|m| m as usize).filter(|&m| m < default_mat).unwrap_or(default_mat);
            groups.entry((m, scene.tri_flat[t])).or_default().extend_from_slice(tri);
        }
        let mut draws: Vec<((usize, bool), std::ops::Range<u32>)> = Vec::new();
        let mut indices: Vec<u32> = Vec::with_capacity(scene.tris.len() * 3);
        let mut keys: Vec<_> = groups.keys().copied().collect();
        keys.sort();
        for k in keys {
            let start = indices.len() as u32;
            indices.extend_from_slice(&groups[&k]);
            draws.push((k, start..indices.len() as u32));
        }

        // The camera, as the CPU renderer frames it.
        let aspect = w as f32 / h as f32;
        let dist = (cam.target - cam.eye).length();
        let near = (dist * 1e-3).max(1e-5);
        let far = dist * 100.0 + (scene.max - scene.min).length() * 10.0;
        let view = Mat4::look_at_rh(cam.eye, cam.target, cam.up);
        let proj = Mat4::perspective_rh(cam.fov, aspect, near, far);
        let vp = proj * view;
        let b = cam.basis();
        let lights = Lights::new(&b, &spec.look);
        let (light, light_col, sky, ground, key_col) = lights.uniforms();
        let floor_on = spec.look.floor && b.eye.y > scene.min.y + 1e-4;
        let shadow = if floor_on { Some(Shadow::new(scene)) } else { None };
        let (shadow_px, shadow_n) = match &shadow {
            Some(s) => (s.v.clone(), s.n as u32),
            None => (vec![0.0], 1),
        };
        // Only what is lit as skin or hair has shadows on it.
        let casts = model.materials.iter().any(|m| m.lit != Lit::Plain);
        let is_line = |m: usize| model.materials.get(m).is_some_and(|m| m.lit == Lit::Line);
        let map: u32 = if casts { 3072 } else { 1 };
        let (wide, deep) = ((dist * (cam.fov * 0.5).tan() * 1.7 * aspect.max(1.0)).min((scene.max - scene.min).length() * 0.55).max(1e-3), (scene.max - scene.min).length() * 1.2 + 1e-3);
        let up = if lights.key.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
        let seen = Mat4::orthographic_rh(-wide, wide, -wide, wide, 0.0, 2.0 * deep) * Mat4::look_at_rh(cam.target + lights.key.normalize() * deep, cam.target, up);
        let frame = FrameU {
            seen: seen.to_cols_array_2d(),
            cast: [if casts { 1.0 } else { 0.0 }, 2.0 * wide, 2.0 * deep, map as f32],
            view_proj: vp.to_cols_array_2d(),
            inv_view_proj: vp.inverse().to_cols_array_2d(),
            eye: b.eye.extend(1.0).to_array(),
            light,
            light_col,
            key: lights.key.extend(if lights.true_color { 1.0 } else { 0.0 }).to_array(),
            sky,
            ground,
            key_col,
            floor: [scene.min.y, if floor_on { 1.0 } else { 0.0 }, match spec.look.light { crate::Rig::Portrait => 2.0, crate::Rig::Rain => 3.0, _ if spec.look.dark => 1.0, _ => 0.0 }, h as f32],
            shadow: match &shadow {
                Some(s) => [s.origin.x, s.origin.y, s.cell, s.n as f32],
                None => [0.0, 0.0, 1.0, 1.0],
            },
        };
        let frame_buf = self.s.buffer(bytemuck::bytes_of(&frame), wgpu::BufferUsages::UNIFORM);
        let shadow_tex = self.s.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: shadow_n, height: shadow_n, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.s.queue.write_texture(
            shadow_tex.as_image_copy(),
            bytemuck::cast_slice(&shadow_px),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(shadow_n * 4), rows_per_image: None },
            wgpu::Extent3d { width: shadow_n, height: shadow_n, depth_or_array_layers: 1 },
        );
        let shadow_view = shadow_tex.create_view(&Default::default());
        let cast_view = self.s.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: map, height: map, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        }).create_view(&Default::default());
        let seen_group = self.s.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.s.seen_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() }] });
        // What light goes into: first how much of it there is, then how much comes out where.
        let glows = key_col[3] == 0.0 && model.materials.iter().any(|m| matches!(m.lit, Lit::Deep(_)));
        self.target(w, h);
        if glows && self.target.as_ref().is_some_and(|t| t.glow.is_none()) {
            let size = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
            let make = |format| self.s.device.create_texture(&wgpu::TextureDescriptor { label: Some("glow"), size, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING, view_formats: &[] }).create_view(&Default::default());
            let made = [make(GLOW), make(DEPTH)];
            self.target.iter_mut().for_each(|t| t.glow = Some(made.clone()));
        }
        let glow = self.target.as_ref().and_then(|t| t.glow.clone()).filter(|_| glows);
        let group = |glow: &wgpu::TextureView| self.s.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.s.frame_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame_buf.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&cast_view) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(glow) },
            ],
        });
        // It isn't there to be read while it is drawn.
        let (glow_group, frame_group) = (group(&self.s.white), group(glow.as_ref().map_or(&self.s.white, |g| &g[0])));
        let vbuf = self.s.buffer(bytemuck::cast_slice(&verts), wgpu::BufferUsages::VERTEX);
        let ibuf = self.s.buffer(bytemuck::cast_slice(&indices), wgpu::BufferUsages::INDEX);
        let t = self.target.as_ref().unwrap();
        let loaded = self.loaded.as_ref().unwrap();
        let mut enc = self.s.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &cast_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if casts {
                pass.set_pipeline(&self.s.seen);
                pass.set_bind_group(0, &seen_group, &[]);
                pass.set_vertex_buffer(0, vbuf.slice(..));
                pass.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
                for ((m, _), range) in draws.iter().filter(|d| !is_line(d.0.0)) {
                    pass.set_bind_group(1, &loaded.mats[*m], &[]);
                    pass.draw_indexed(range.clone(), 0, 0..1);
                }
            }
        }
        if let Some([glow, depth]) = &glow {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("glow"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: glow, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &glow_group, &[]);
            pass.set_vertex_buffer(0, vbuf.slice(..));
            pass.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
            // Only skin gives any to skin, and what is in front of it is told by how far away it is.
            for ((m, flat), range) in &draws {
                let Some(mat) = model.materials.get(*m).filter(|m| matches!(m.lit, Lit::Deep(_))) else { continue };
                pass.set_pipeline(&self.s.glowing[&(mat.double_sided, *flat)]);
                pass.set_bind_group(1, &loaded.mats[*m], &[]);
                pass.draw_indexed(range.clone(), 0, 0..1);
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &t.msaa,
                    depth_slice: None,
                    resolve_target: Some(&t.resolve.create_view(&Default::default())),
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Discard },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &t.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &frame_group, &[]);
            pass.set_pipeline(&self.s.backdrop);
            pass.draw(0..3, 0..1);
            pass.set_vertex_buffer(0, vbuf.slice(..));
            pass.set_index_buffer(ibuf.slice(..), wgpu::IndexFormat::Uint32);
            // What is blended comes after everything solid.
            for soft in [false, true] {
                for ((m, flat), range) in &draws {
                    let mat = model.materials.get(*m);
                    if soft && mat.is_none_or(|mm| !matches!(mm.alpha, Alpha::Soft(_))) {
                        continue;
                    }
                    let what = if soft { For::Soft } else if mat.is_some_and(|mm| mm.lit == Lit::Strands && matches!(mm.alpha, Alpha::Mask(_))) { For::Strands } else { For::Seen };
                    pass.set_pipeline(&self.s.pipelines[&(mat.is_some_and(|mm| mm.double_sided), *flat, what)]);
                    pass.set_bind_group(1, &loaded.mats[*m], &[]);
                    // A line, to so many sides.
                    pass.draw_indexed(range.clone(), 0, 0..if is_line(*m) { 12 } else { 1 });
                }
            }
        }
        enc.copy_texture_to_buffer(
            t.resolve.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &t.readback, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(t.row), rows_per_image: None } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.s.queue.submit([enc.finish()]);
        let slice = t.readback.slice(..);
        let (tx, rx) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.s.device.poll(wgpu::PollType::wait_indefinitely());
        let mut img = RgbaImage::new(w, h);
        if let Ok(Ok(())) = rx.recv()
            && let Ok(data) = slice.get_mapped_range()
        {
            for y in 0..h as usize {
                let src = &data[y * t.row as usize..y * t.row as usize + w as usize * 4];
                img.as_mut()[y * w as usize * 4..(y + 1) * w as usize * 4].copy_from_slice(src);
            }
            drop(data);
            t.readback.unmap();
        }
        img
    }
}

static PLAIN: TexRef = TexRef { image: None, tex_coord: 0, wrap: [33071, 33071], nearest: false, mipmaps: false, transform: None, amount: 1.0 };

static DEFAULT_MATERIAL: Material = Material {
    lit: Lit::Plain,
    drawn: None,
    name: String::new(),
    base: Vec4::ONE,
    base_tex: None,
    metallic: 1.0,
    roughness: 1.0,
    mr_tex: None,
    normal_tex: None,
    occlusion_tex: None,
    emissive: Vec3::ZERO,
    emissive_tex: None,
    alpha: Alpha::Opaque,
    double_sided: false,
    unlit: false,
};

const SHADER: &str = include_str!("gpu.wgsl");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gpu_draws_what_the_cpu_draws() {
        let dir = std::env::temp_dir().join(format!("wundur-gpu-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cube.glb");
        std::fs::write(&path, crate::test_cube([0.8, 0.1, 0.1], None)).unwrap();
        let model = crate::gltf::load(&path).unwrap();
        let scene = crate::pose::pose(&model, None);
        let orbit = crate::view::Orbit::fit(&scene, 35.0, 12.0, 1.5);
        let mut g = GpuRenderer::default();
        if !g.start() {
            eprintln!("no GPU here: skipped");
            return;
        }
        // Every shading with the studio light, and every light with the material shading.
        let mut looks: Vec<crate::Look> = crate::Shading::ALL.into_iter().map(|shading| crate::Look { floor: true, shading, ..Default::default() }).collect();
        looks.extend(crate::Rig::ALL.into_iter().chain(crate::Rig::DRAWN).map(|light| crate::Look { floor: true, light, fixed_light: true, ..Default::default() }));
        for look in looks {
            let spec = FrameSpec { width: 150, height: 100, look, best: false };
            let a = g.render(&model, &scene, &orbit.camera(), &spec);
            let b = CpuRenderer.render(&model, &scene, &orbit.camera(), &spec);
            assert_eq!(a.dimensions(), (150, 100));
            // Pixel by pixel within a little (edges are smoothed differently).
            let mut far = 0;
            for (pa, pb) in a.pixels().zip(b.pixels()) {
                let d = (0..3).map(|c| (pa[c] as i32 - pb[c] as i32).abs()).max().unwrap();
                if d > 24 {
                    far += 1;
                }
            }
            assert!(far < 150 * 100 / 20, "{look:?}: {far} pixels differ much");
        }
    }

    /// The far side that is a line of ink is where it is, but behind: what is really there hides it,
    /// for both renderers.
    #[test]
    fn a_shell_is_drawn_behind_itself() {
        let dir = std::env::temp_dir().join(format!("wundur-gpu-shell-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cube.glb");
        std::fs::write(&path, crate::test_cube([0.8, 0.1, 0.1], None)).unwrap();
        let cube = crate::gltf::load(&path).unwrap();
        // The cube with a black one in the same place, drawn so far behind it.
        let with = |back: f32| {
            let mut m = crate::gltf::load(&path).unwrap();
            let prim = crate::gltf::Prim { material: Some(m.materials.len()), ..m.meshes[0].prims[0].clone() };
            m.materials.push(Material { lit: Lit::Shell, base: Vec4::new(0.0, 0.0, 0.0, 1.0), unlit: true, metallic: back, ..Default::default() });
            m.meshes[0].prims.push(prim);
            m
        };
        let (both, before) = (with(0.05), with(-0.05));
        let orbit = crate::view::Orbit::fit(&crate::pose::pose(&cube, None), 35.0, 12.0, 1.5);
        let spec = FrameSpec { width: 150, height: 100, look: crate::Look::default(), best: false };
        let mut gpu = GpuRenderer::default();
        let on_gpu = gpu.start();
        let mut draw = |m: &Model, on_gpu: bool| {
            let (scene, camera) = (crate::pose::pose(m, None), orbit.camera());
            if on_gpu { gpu.render(m, &scene, &camera, &spec) } else { CpuRenderer.render(m, &scene, &camera, &spec) }
        };
        for on_gpu in [false, true].into_iter().filter(|g| on_gpu || !g) {
            let (alone, behind, ahead) = (draw(&cube, on_gpu), draw(&both, on_gpu), draw(&before, on_gpu));
            let differ = |b: &image::RgbaImage| alone.pixels().zip(b.pixels()).filter(|(a, b)| (0..3).any(|c| a[c].abs_diff(b[c]) > 24)).count();
            assert!(differ(&behind) < 150, "on the GPU {on_gpu}: {}", differ(&behind));
            assert!(differ(&ahead) > 1500, "on the GPU {on_gpu}: {}", differ(&ahead));
        }
    }

    /// Light that goes into skin comes out again round there, red further off than blue; and what
    /// isn't skin is drawn as it was, before and after.
    #[test]
    fn light_goes_into_skin_red_the_furthest() {
        let dir = std::env::temp_dir().join(format!("wundur-gpu-skin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cube.glb");
        std::fs::write(&path, crate::test_cube([0.6, 0.6, 0.6], None)).unwrap();
        let mut model = crate::gltf::load(&path).unwrap();
        // As small as a fingertip: light goes a few millimetres.
        for n in &mut model.nodes {
            n.scale *= 0.012;
            n.translation *= 0.012;
        }
        let scene = crate::pose::pose(&model, None);
        let orbit = crate::view::Orbit::fit(&scene, 35.0, 20.0, 1.0);
        let mut g = GpuRenderer::default();
        if !g.start() {
            eprintln!("no GPU here: skipped");
            return;
        }
        let spec = FrameSpec { width: 200, height: 200, look: crate::Look::default(), best: false };
        let mut draw = |lit| {
            model.materials.iter_mut().for_each(|m| m.lit = lit);
            g.render(&model, &scene, &orbit.camera(), &spec)
        };
        let plain = draw(Lit::Plain);
        let (on, into) = (draw(Lit::Skin), draw(Lit::Deep(255)));
        assert!(draw(Lit::Plain) == plain);
        // Where it is brighter now than with light that stays where it falls.
        let more = [0, 1, 2].map(|c| on.pixels().zip(into.pixels()).filter(|(a, b)| b[c] as i32 - a[c] as i32 > 4).count());
        assert!(more[0] > 100 && more[0] > more[2] * 5 / 4, "{more:?}");
    }
}
