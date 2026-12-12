//! WGPU setup and drawing.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use web_time::Instant;

use bytemuck::{Pod, Zeroable};
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use winit::window::Window;

use super::camera::{Camera, HeightField};
use super::grading::{grade, Pad};
use super::instances::{InstanceBatches, UnitInstanceRaw};
use super::meshes::{MeshSet, MeshVertex, Shape};
use super::bloom::{self, Bloom};
use super::gpu_timing::GpuTimer;

mod profile;
pub use profile::{Profile, FEATURES as PROFILE_FEATURES, PARTS as PROFILE_PARTS};
use profile::Skip;
use super::climate::Climate;
use super::detail::detail_levels;
use super::land::LandField;
use super::shore::{smooth_coast, ShoreField};
use super::relief::relief_levels;
use super::tiles::{block_indices, coast_levels, coast_reach, plan_blocks, strays, BlockLayout, BlockPlan, GridPlacement, HeightRanges, Lod, Strays, LOD_ERROR_PIXELS};
use super::waves::wave_levels;
use super::sight::{Presence, Sight};
use super::sun;

/// The most terrain samples a side the grid holds: enough for a 20 km map at full detail.
const MAX_TERRAIN_GRID: u32 = 1025;
/// Samples per pixel, for smooth edges, where the graphics adapter supports it.
const MSAA_SAMPLES: u32 = 4;
/// Off the map: near black, so that the map stands out like a lit table.
const BACKGROUND: wgpu::Color = wgpu::Color { r: 0.006, g: 0.008, b: 0.011, a: 1.0 };

/// How strongly what is in sight is washed pale against the darker land out of sight: a third as
/// strong up close, all of it from halfway out, where the vision bubbles are what the map is read by.
pub fn strategic_share(zoom_from_closest: f64) -> f32 {
    let t = ((zoom_from_closest - 0.28) / 0.22).clamp(0.0, 1.0);
    (0.35 + 0.65 * t * t * (3.0 - 2.0 * t)) as f32
}

/// The size-to-distance ratios where a unit is fully a dot, and fully a cube. Based on
/// apparent size, so that large units stay solid for longer. About 4 and 8 pixels at 1080p.
pub(super) const LOD_DOT_RATIO: f32 = 0.003;
const LOD_CUBE_RATIO: f32 = 0.006;
/// The size-to-distance ratio below which a shape is drawn without its fine parts
/// (`meshes::FINE_PART`): about 32 pixels across at 1080p, where those would be a pixel or two.
const LOD_MID_RATIO: f32 = 0.024;

/// Whether a part is small enough on screen to have begun turning into its dot, as the shader
/// works out (`dot_morph`): from there on its far model is drawn in its place.
fn is_small(part: &UnitInstanceRaw) -> bool {
    part.color[3] > 0.0 && apparent_size(part) <= LOD_CUBE_RATIO
}

/// Whether a part is far enough to be drawn without its fine parts (`LOD_MID_RATIO`).
fn is_middling(part: &UnitInstanceRaw) -> bool {
    apparent_size(part) <= LOD_MID_RATIO
}

/// A part's size over its distance from the eye.
fn apparent_size(part: &UnitInstanceRaw) -> f32 {
    let length = |[x, y, z, _]: [f32; 4]| (x * x + y * y + z * z).sqrt();
    length(part.model_matrix[0]) / length(part.model_matrix[3]).max(0.001)
}
pub const FOG_CELL_UNITS: f64 = 80.0;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    viewport_lod: [f32; 4],
    terrain_origin: [f32; 4],
    terrain_grid: [i32; 4],
    selection_box: [f32; 4],
    terrain_scale: [f32; 4],
    /// The simulation's time in seconds, for waves, the terrain grid's samples a side, how
    /// strongly sight is washed pale, then the quality: 0 for `Low`, 1 for `High`.
    water: [f32; 4],
    /// The terrain's level of detail (tiles.rs): the pixels on screen a unit of height covers
    /// at a unit's distance, over the pixels the ground may stray by (0 to draw it all at full
    /// detail), how near the water's edge the ground stays at full detail and how far each level
    /// after that is, and 1 if the shore limits the detail at all.
    lod: [f32; 4],
    /// Bloom (bloom.rs): 1 while the scene is drawn untoned into bloom's bright target, then
    /// how much brighter glowing parts are drawn.
    post: [f32; 4],
    /// From clip space back to camera-relative directions, for the sky.
    inverse_view_proj: [[f32; 4]; 4],
    /// Light thrown by explosions (`blast_lights`): each one's camera-relative position and
    /// reach, then its color; as many as `post`'s third component says.
    lights: [[f32; 4]; MAX_LIGHTS],
    light_colors: [[f32; 4]; MAX_LIGHTS],
    /// From camera-relative positions to the sun's shadow map (sun.rs).
    sun_view_proj: [[f32; 4]; 4],
    /// 1 while the sun's shadow map is drawn, then its texel's size in world units, and from
    /// where its shadows fade out towards its edge.
    sun_map: [f32; 4],
}

/// How many explosions light the ground and units around them at once: each costs every pixel
/// of ground and units a few sums.
const MAX_LIGHTS: usize = 8;
/// How far an explosion's light reaches, over its glow's size, and how bright it is.
const LIGHT_REACH: f32 = 3.0;
const LIGHT_GAIN: f32 = 4.5;
/// Firelight is warmer on what it falls on than the glow itself looks, which is mostly white hot.
const LIGHT_TINT: [f32; 3] = [1.0, 0.68, 0.38];
/// Glows smaller than this, in world units, light nothing: shots, embers, sparks.
const LIGHT_SMALLEST: f32 = 5.0;
/// Glows farther than this from the eye light nothing, where it would not show.
const LIGHT_FARTHEST: f32 = 2500.0;

/// The explosions that light their surroundings, from the glows drawn (`Shape::Flare`): only
/// round ones (flat ground flashes and long streaks are left out) big enough to matter, the
/// brightest first. Returns how many, their positions and reaches, and their colors.
fn blast_lights(flares: &[UnitInstanceRaw]) -> (usize, [[f32; 4]; MAX_LIGHTS], [[f32; 4]; MAX_LIGHTS]) {
    let length = |[x, y, z, _]: [f32; 4]| (x * x + y * y + z * z).sqrt();
    let mut found: Vec<(f32, [f32; 4], [f32; 4])> = flares
        .iter()
        .filter_map(|flare| {
            let [a, b, c, at] = flare.model_matrix;
            // The ball's mesh is half a unit round, so its scale is its diameter.
            let size = length(a).min(length(b)).min(length(c));
            let strength = f32::from(flare.hull[3]) / 255.0;
            if size < LIGHT_SMALLEST || strength <= 0.0 || length(at) > LIGHT_FARTHEST {
                return None;
            }
            let color: [f32; 3] = std::array::from_fn(|channel| f32::from(flare.glow[channel]) / 255.0 * LIGHT_TINT[channel] * strength * LIGHT_GAIN);
            let reach = size * LIGHT_REACH;
            Some((strength * size, [at[0], at[1], at[2], reach], [color[0], color[1], color[2], 0.0]))
        })
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut lights = [[0.0; 4]; MAX_LIGHTS];
    let mut colors = [[0.0; 4]; MAX_LIGHTS];
    let count = found.len().min(MAX_LIGHTS);
    for (slot, (_, light, color)) in found.into_iter().take(MAX_LIGHTS).enumerate() {
        lights[slot] = light;
        colors[slot] = color;
    }
    (count, lights, colors)
}

/// How much the land and sea shaders draw. `Low` is for weak graphics, such as a laptop's
/// built-in one in the browser, and `High` for the rest. Both draw the same picture until the
/// shaders give `Low` cheaper paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quality {
    Low,
    High,
}

/// The browser's graphics: WebGPU where the browser offers an adapter for it, else WebGL2.
/// `?gpu=webgl` asks for WebGL2 anyway, to compare the two or to get round a browser's faulty
/// WebGPU. Asking for an adapter here, before wgpu does, is how to tell: a browser can have
/// `navigator.gpu` and still give no adapter, as on a blocklisted graphics card, and by the time
/// wgpu found that out the canvas would already be a WebGPU canvas, which cannot become WebGL2.
#[cfg(target_arch = "wasm32")]
async fn web_backend() -> wgpu::Backends {
    use wasm_bindgen::JsCast;
    let wanted_webgl = web_sys::window()
        .and_then(|window| window.location().search().ok())
        .and_then(|search| web_sys::UrlSearchParams::new_with_str(&search).ok())
        .and_then(|params| params.get("gpu"))
        .is_some_and(|name| name == "webgl" || name == "webgl2");
    if wanted_webgl {
        return wgpu::Backends::GL;
    }
    let adapter = async {
        let navigator = js_sys::Reflect::get(&js_sys::global(), &"navigator".into()).ok()?;
        let gpu = js_sys::Reflect::get(&navigator, &"gpu".into()).ok().filter(|gpu| !gpu.is_undefined() && !gpu.is_null())?;
        let request = js_sys::Reflect::get(&gpu, &"requestAdapter".into()).ok()?.dyn_into::<js_sys::Function>().ok()?;
        let options = js_sys::Object::new();
        js_sys::Reflect::set(&options, &"powerPreference".into(), &"high-performance".into()).ok()?;
        let promise = request.call1(&gpu, &options).ok()?.dyn_into::<js_sys::Promise>().ok()?;
        wasm_bindgen_futures::JsFuture::from(promise).await.ok().filter(|adapter| !adapter.is_null() && !adapter.is_undefined())
    };
    if adapter.await.is_some() {
        wgpu::Backends::BROWSER_WEBGPU
    } else {
        log::warn!("WebGPU gives no adapter here: drawing with WebGL2");
        wgpu::Backends::GL
    }
}

impl Quality {
    /// By name, for --quality and ?quality=.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "low" => Some(Self::Low),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    /// `Low` in the browser, which must run on any laptop, and `High` elsewhere.
    pub const fn default_for_platform() -> Self {
        if cfg!(target_arch = "wasm32") {
            Self::Low
        } else {
            Self::High
        }
    }

    const fn shader_value(self) -> f32 {
        match self {
            Self::Low => 0.0,
            Self::High => 1.0,
        }
    }
}

/// A growable instance buffer.
struct InstanceBuffer {
    buffer: wgpu::Buffer,
    capacity: usize,
}

impl InstanceBuffer {
    fn new(device: &wgpu::Device, capacity: usize) -> Self {
        Self { buffer: Self::create(device, capacity), capacity }
    }

    fn create(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("instances"),
            size: (capacity * std::mem::size_of::<UnitInstanceRaw>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, instances: &[UnitInstanceRaw]) {
        if instances.len() > self.capacity {
            self.capacity = instances.len().next_power_of_two();
            self.buffer = Self::create(device, self.capacity);
        }
        queue.write_buffer(&self.buffer, 0, bytemuck::cast_slice(instances));
    }
}

/// The interface for one frame, ready to draw over the scene.
pub struct UiFrame {
    pub primitives: Vec<egui::ClippedPrimitive>,
    pub textures: egui::TexturesDelta,
    pub screen: egui_wgpu::ScreenDescriptor,
}

/// Everything drawn in one frame.
pub struct FrameScene<'a> {
    pub camera: &'a Camera,
    pub instances: &'a InstanceBatches,
    /// The selection box in pixels, as `(min, max)`.
    pub selection_box: Option<([f64; 2], [f64; 2])>,
    /// Seconds of wall time since the game started, which moves the waves.
    pub time: f32,
}

pub struct Renderer {
    /// What draws: in the browser, WebGPU or WebGL2.
    backend: wgpu::Backend,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// The format everything draws in: the surface's, or its sRGB twin (`new_async`).
    draw_format: wgpu::TextureFormat,
    /// Where a frame is drawn before it is copied onto a surface of another format.
    staging: Option<FrameStaging>,
    /// Depth, with a stencil that lets each pixel be shadowed only once.
    depth_format: wgpu::TextureFormat,
    samples: u32,
    targets: SceneTargets,
    /// The scene's pipelines for the window, and for bloom's bright target once bloom is on.
    pipelines: ScenePipelines,
    /// Bloom and the scene's pipelines for its bright target, once it has been turned on, and
    /// whether it is on.
    bloom: Option<(Bloom, ScenePipelines)>,
    bloom_on: bool,
    /// Whether the adapter can draw bloom's bright target (bloom.rs, `supported`).
    bloom_supported: bool,
    /// What the scene's pipelines are made from, kept to make bloom's when it is turned on.
    scene_layout: wgpu::PipelineLayout,
    /// The sun's shadow map (sun.rs), what draws units into it, and whether it is drawn this frame.
    sun_map: sun::SunMap,
    sun_pipeline: wgpu::RenderPipeline,
    sun_drawn: bool,
    shader: wgpu::ShaderModule,
    bind_group: wgpu::BindGroup,
    globals_buffer: wgpu::Buffer,
    /// The map's climate's colors (climate.rs).
    climate_buffer: wgpu::Buffer,
    mesh_vertices: wgpu::Buffer,
    mesh_indices: wgpu::Buffer,
    shape_indices: Vec<std::ops::Range<u32>>,
    /// Each shape's far model, drawn in its place once it is small on screen.
    far_indices: Vec<std::ops::Range<u32>>,
    /// Each shape's middle-distance model, without its fine parts.
    mid_indices: Vec<std::ops::Range<u32>>,
    terrain_index_buffer: wgpu::Buffer,
    /// Where each block's triangles begin and end in the terrain's indices, at each level.
    block_layout: BlockLayout,
    /// The lowest and highest ground in blocks of the map, for which blocks to draw.
    height_ranges: HeightRanges,
    /// The blocks to draw this frame, for the terrain and for the water, and their levels.
    block_plan: BlockPlan,
    /// Each block's level this frame, one byte each, for the shaders.
    block_level_texture: wgpu::Texture,
    block_level_view: wgpu::TextureView,
    /// For each block, the lowest level the shore allows, if there is water (tiles.rs).
    coast_levels: Option<Vec<f64>>,
    /// How far each block's ground strays when drawn coarser, if the grid covers every sample
    /// (tiles.rs), and the same for the shaders, read smoothly between the blocks' middles.
    strays: Option<Strays>,
    stray_view: wgpu::TextureView,
    /// What the shaders read, kept to rebuild their bindings when the shore field changes.
    bind_group_layout: wgpu::BindGroupLayout,
    height_view: wgpu::TextureView,
    /// The heights the terrain is drawn from: the map's, with the coast rounded off once the
    /// water level is known (`shore::smooth_coast`).
    height_texture: wgpu::Texture,
    fog_view: wgpu::TextureView,
    fog_sampler: wgpu::Sampler,
    shore_view: wgpu::TextureView,
    wave_view: wgpu::TextureView,
    wave_sampler: wgpu::Sampler,
    land_view: wgpu::TextureView,
    detail_view: wgpu::TextureView,
    /// The shaders' tile of random values for smooth noise (`noise_texels`).
    noise_view: wgpu::TextureView,
    relief_view: wgpu::TextureView,
    instance_buffer: InstanceBuffer,
    /// Every shape's instances, one after another, with where each shape's begin and end.
    flat_instances: Vec<UnitInstanceRaw>,
    shape_instances: Vec<std::ops::Range<u32>>,
    /// Where each shape's instances small enough for its far model begin and end.
    far_instances: Vec<std::ops::Range<u32>>,
    /// Where each shape's instances drawn from its middle-distance model begin and end.
    mid_instances: Vec<std::ops::Range<u32>>,
    samples_per_side: i32,
    /// Samples a side in the terrain grid: the whole map, unless it is larger than the grid.
    grid_size: u32,
    cell_units: f64,
    height_scale: f32,
    /// Ground below this height is drawn as water.
    water_level: f32,
    /// The lowest ground on the map, so that water nowhere above it is not drawn at all.
    lowest_ground: f32,
    /// The ground's heights, for telling where shadows fall when leaving out what is out of sight.
    ground: HeightField,
    /// The heights the terrain is drawn from before the ground round structures is graded
    /// (grading.rs): the map's, with the coast rounded off once the water level is known.
    drawn: HeightField,
    /// The slabs the ground is graded round now, to grade it afresh when they change.
    pads: Vec<Pad>,
    icon_scale: f32,
    fog_texture: wgpu::Texture,
    fog_side: u32,
    fog_scale: f32,
    egui: egui_wgpu::Renderer,
    draw_box: bool,
    last_acquire: Duration,
    quality: Quality,
    /// Timing of the scene's parts on the graphics card, once asked for and if it can.
    gpu_timer: Option<GpuTimer>,
    /// Parts of the scene left out, while profiling (`profile_scene`) only.
    skip: Skip,
}

/// What the scene draws into before it lands in the window: depth, and with more than one
/// sample per pixel, the color that is then averaged down into the window.
/// A frame's own sRGB picture, for a surface that has no sRGB format (a WebGPU canvas): the
/// frame is drawn here as it would be on the desktop, then copied onto the surface byte for byte.
struct FrameStaging {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl FrameStaging {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, width: u32, height: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("frame staging"),
            size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view }
    }
}

struct SceneTargets {
    depth: wgpu::TextureView,
    color: Option<wgpu::TextureView>,
}

impl SceneTargets {
    fn new(device: &wgpu::Device, width: u32, height: u32, color_format: wgpu::TextureFormat, depth_format: wgpu::TextureFormat, samples: u32) -> Self {
        let texture = |label, format| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self { depth: texture("depth", depth_format), color: (samples > 1).then(|| texture("multisampled color", color_format)) }
    }
}

impl Renderer {
    /// Draws ground below this height as water.
    pub fn set_water_level(&mut self, level: f32) {
        self.water_level = level;
        // How far each point is from the water's edge, for the foam and wet sand. Without
        // water, one texel deep inland.
        // The coast is drawn rounded off, and the fields that light and color the ground near it
        // follow the heights as drawn.
        let started = Instant::now();
        let drawn = smooth_coast(&self.ground, f64::from(level));
        self.drawn = HeightField::new(drawn.samples(), drawn.heights().to_vec(), drawn.cell_units(), drawn.units_per_step());
        self.upload_terrain(&grade(&drawn, &self.pads));
        log::info!("coast rounded off in {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
        let started = Instant::now();
        let shore = ShoreField::bake(&drawn, f64::from(level));
        log::info!("shore field baked in {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
        // Only a grid of every sample is drawn coarser far away (`prepare`).
        self.coast_levels = shore.as_ref().filter(|_| self.grid_size as i32 >= self.samples_per_side).and_then(|field| coast_levels(field, self.ground.samples(), self.cell_units));
        let (side, bytes) = shore.map_or((1, vec![0]), |field| (field.side() as u32, field.bytes()));
        self.shore_view = r8_texture(&self.device, &self.queue, "shore", side, &bytes);
        // How the sun and sky fall on the ground, and where it is damp.
        let started = Instant::now();
        let land = LandField::bake(&drawn, super::land::SUN_DIRECTION, f64::from(level));
        log::info!("land map baked in {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
        self.land_view = rgba_texture(&self.device, &self.queue, "land", &[(land.side() as u32, land.texels())]);
        self.bind_group = make_bind_group(&self.device, &self.bind_group_layout, self);
    }

    /// Draws the terrain from these heights: the grid, the light and colors that follow the
    /// ground (relief.rs), and the culling of blocks by how high they reach.
    fn upload_terrain(&mut self, heights: &HeightField) {
        let samples = heights.samples() as u32;
        self.queue.write_texture(
            wgpu::ImageCopyTexture { texture: &self.height_texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(heights.heights()),
            wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(samples * 2), rows_per_image: Some(samples) },
            wgpu::Extent3d { width: samples, height: samples, depth_or_array_layers: 1 },
        );
        let relief = relief_levels(heights);
        self.relief_view = half_float_texture(&self.device, &self.queue, "relief", &relief.iter().map(|level| (level.side, level.texels.as_slice())).collect::<Vec<_>>());
        self.height_ranges = HeightRanges::new(heights.samples(), heights.heights());
    }

    /// Grades the ground round structures' slabs (grading.rs), when they have changed since the
    /// last frame: a structure finished, begun or gone.
    fn grade_ground(&mut self, pads: &[Pad]) {
        if pads == self.pads.as_slice() {
            return;
        }
        let started = Instant::now();
        self.pads = pads.to_vec();
        let graded = grade(&self.drawn, pads);
        self.upload_terrain(&graded);
        self.bind_group = make_bind_group(&self.device, &self.bind_group_layout, self);
        log::debug!("ground graded round {} slabs in {:.1} ms", pads.len(), started.elapsed().as_secs_f64() * 1000.0);
    }

    /// Draws land, sea and sky in this climate's colors from the next frame on.
    pub fn set_climate(&mut self, climate: &Climate) {
        self.queue.write_buffer(&self.climate_buffer, 0, bytemuck::bytes_of(climate));
    }

    /// Draws land and sea at this quality from the next frame on.
    pub fn set_quality(&mut self, quality: Quality) {
        self.quality = quality;
    }

    /// What draws: in the browser, WebGPU or WebGL2.
    pub const fn backend(&self) -> wgpu::Backend {
        self.backend
    }

    pub const fn quality(&self) -> Quality {
        self.quality
    }

    /// Whether this graphics adapter can draw bloom at all (`set_bloom`).
    pub const fn bloom_supported(&self) -> bool {
        self.bloom_supported
    }

    /// Turns bloom on or off from the next frame on. Whether it is on: never where the adapter
    /// cannot draw its bright target.
    pub fn set_bloom(&mut self, on: bool) -> bool {
        if !on || !self.bloom_supported {
            if on {
                log::warn!("bloom is not available: the graphics adapter cannot draw into {:?}", bloom::HDR_FORMAT);
            }
            self.bloom_on = false;
            return false;
        }
        if self.bloom.is_none() {
            let started = Instant::now();
            let effect = Bloom::new(&self.device, self.draw_format, self.config.width, self.config.height, self.samples);
            let multisample = wgpu::MultisampleState { count: self.samples, ..Default::default() };
            let pipelines = ScenePipelines::new(&self.device, &self.scene_layout, &self.shader, bloom::HDR_FORMAT, self.depth_format, multisample);
            log::info!("bloom set up in {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
            self.bloom = Some((effect, pipelines));
        }
        self.bloom_on = true;
        true
    }

    pub const fn bloom(&self) -> bool {
        self.bloom_on
    }

    /// Bloom and its pipelines, while it is on.
    fn active_bloom(&self) -> Option<&(Bloom, ScenePipelines)> {
        self.bloom.as_ref().filter(|_| self.bloom_on)
    }

    /// Starts timing the terrain, units, and water on the graphics card, for test runs. Whether
    /// the adapter can.
    pub fn start_gpu_timing(&mut self) -> bool {
        self.gpu_timer = GpuTimer::new(&self.device, &self.queue);
        self.gpu_timer.is_some()
    }

    /// The average milliseconds the terrain, units, and water took on the graphics card, in
    /// that order, and over how many frames, if timing was started and has read any.
    pub fn gpu_timing(&self) -> Option<([f64; 3], u32)> {
        let timer = self.gpu_timer.as_ref()?;
        timer.averages_ms().map(|averages| (averages, timer.frames()))
    }

    /// `fog_side` is the size of the fog of war grid, if the session has fog.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(window: Arc<Window>, heights: &HeightField, fog_side: Option<usize>) -> Self {
        pollster::block_on(Self::new_async(window, heights, fog_side))
    }

    /// As `new`, for where waiting on the graphics device must not block, as in the browser.
    pub async fn new_async(window: Arc<Window>, heights: &HeightField, fog_side: Option<usize>) -> Self {
        let size = window.inner_size();
        let icon_scale = window.scale_factor() as f32;
        // In the browser, WebGPU where it gives an adapter, and WebGL2, which every current
        // browser has, where it does not. A canvas holds only one kind of context, so which is
        // settled before the surface is made (`web_backend`).
        #[cfg(target_arch = "wasm32")]
        let backends = web_backend().await;
        #[cfg(not(target_arch = "wasm32"))]
        let backends = wgpu::Backends::PRIMARY;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = instance.create_surface(window).expect("window supports a surface");
        let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }).await
        .expect("a graphics adapter is available");
        log::info!("adapter: {:?}", adapter.get_info());
        let backend = if backends == wgpu::Backends::BROWSER_WEBGPU { wgpu::Backend::BrowserWebGpu } else { adapter.get_info().backend };
        let (device, queue) = adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("device"),
                required_features: adapter.features() & (wgpu::Features::DEPTH32FLOAT_STENCIL8 | GpuTimer::FEATURES),
                // A browser's GPU may offer less than the native defaults, as WebGL2 does: ask for
                // what it has, which is more than the game needs.
                required_limits: if cfg!(target_arch = "wasm32") { adapter.limits() } else { wgpu::Limits::default() },
            },
            None,
        ).await
        .expect("the graphics device is available");

        let capabilities = surface.get_capabilities(&adapter);
        let surface_format = capabilities
            .formats
            .iter()
            .copied()
            .find(wgpu::TextureFormat::is_srgb)
            .unwrap_or(capabilities.formats[0]);
        // Everything draws into an sRGB target, as on the desktop. A WebGPU canvas offers only
        // plain formats, so a frame is drawn into an sRGB texture of its own and copied onto the
        // canvas (`FrameStaging`): drawn into the plain format, every color came out too dark,
        // and even into an sRGB view of the canvas, multisampled drawing resolved too dark.
        let format = surface_format.add_srgb_suffix();
        let config = wgpu::SurfaceConfiguration {
            usage: if format == surface_format { wgpu::TextureUsages::RENDER_ATTACHMENT } else { wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_DST },
            format: surface_format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: capabilities.alpha_modes[0],
            view_formats: vec![],
        };
        surface.configure(&device, &config);
        let depth_format = if device.features().contains(wgpu::Features::DEPTH32FLOAT_STENCIL8) {
            wgpu::TextureFormat::Depth32FloatStencil8
        } else {
            wgpu::TextureFormat::Depth24PlusStencil8
        };
        let supports = |format| adapter.get_texture_format_features(format).flags.sample_count_supported(MSAA_SAMPLES);
        let msaa_samples = if supports(format) && supports(depth_format) { MSAA_SAMPLES } else { 1 };
        let multisample = wgpu::MultisampleState { count: msaa_samples, ..Default::default() };
        let bloom_supported = bloom::supported(&adapter, msaa_samples);

        // The height map, read directly in the vertex shader.
        let samples = heights.samples() as u32;
        let height_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("heights"),
            size: wgpu::Extent3d { width: samples, height: samples, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R16Sint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &height_texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(heights.heights()),
            wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(samples * 2), rows_per_image: Some(samples) },
            wgpu::Extent3d { width: samples, height: samples, depth_or_array_layers: 1 },
        );
        let height_view = height_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // The fog of war, sampled with smoothing. Without fog, one white texel leaves terrain unchanged.
        let fog_extent = fog_side.map_or(1, |side| side as u32);
        let fog_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fog of war"),
            size: wgpu::Extent3d { width: fog_extent, height: fog_extent, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let fog_view = fog_texture.create_view(&wgpu::TextureViewDescriptor::default());
        // Blending between sizes, for the relief field's smaller copies; the other textures
        // sampled with it have one size.
        let fog_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("fog of war"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        queue.write_texture(
            fog_texture.as_image_copy(),
            &vec![255u8; (fog_extent * fog_extent) as usize],
            wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(fog_extent), rows_per_image: Some(fog_extent) },
            wgpu::Extent3d { width: fog_extent, height: fog_extent, depth_or_array_layers: 1 },
        );
        let fog_scale = fog_side.map_or(0.0, |side| (heights.cell_units() / (side as f64 * FOG_CELL_UNITS)) as f32);
        let egui = egui_wgpu::Renderer::new(&device, format, None, 1);

        let globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let climate_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("climate"),
            contents: bytemuck::bytes_of(&Climate::default()),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Sint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // The shore field, sampled with the fog's sampler, and read by the terrain's
                // vertices for their level of detail.
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // The small waves' slopes, tiled.
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                // The land map, sampled with the fog's sampler, and read by units too.
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // The ground's close-up patterns, tiled with the waves' sampler.
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // The climate's colors.
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // The ground's slopes, creases and height, sampled with the fog's sampler.
                wgpu::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // Each terrain block's level of detail this frame.
                wgpu::BindGroupLayoutEntry {
                    binding: 11,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // How far each block's ground strays when drawn coarser, sampled with the fog's
                // sampler.
                wgpu::BindGroupLayoutEntry {
                    binding: 12,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                // A tile of random values for the shaders' smooth noise (`value_noise`), sampled
                // with the waves' sampler, which repeats it.
                wgpu::BindGroupLayoutEntry {
                    binding: 13,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let shore_view = r8_texture(&device, &queue, "shore", 1, &[0]);
        let noise_view = r8_texture(&device, &queue, "noise", NOISE_SIDE, &noise_texels());
        let levels = wave_levels();
        let wave_view = rgba_texture(&device, &queue, "waves", &levels.iter().map(|level| (level.side, level.texels.as_slice())).collect::<Vec<_>>());
        let levels = detail_levels();
        let detail_view = rgba_texture(&device, &queue, "ground detail", &levels.iter().map(|level| (level.side, level.texels.as_slice())).collect::<Vec<_>>());
        // Fully lit and open, until the map's own is baked.
        let land_view = rgba_texture(&device, &queue, "land", &[(1, &[255, 255, 0, 255])]);
        let started = Instant::now();
        let relief = relief_levels(heights);
        log::info!("relief field baked in {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
        let relief_view = half_float_texture(&device, &queue, "relief", &relief.iter().map(|level| (level.side, level.texels.as_slice())).collect::<Vec<_>>());
        // As many samples a side as the map has, so that the ground, and the shore where the
        // water meets it, can be drawn at full detail at every zoom. A coarser grid zoomed out
        // drew a curving coast as straight lines, which changed shape as the camera came down;
        // the far blocks that are drawn coarser now keep away from the shore (tiles.rs).
        let grid_size = (heights.samples() as u32).clamp(2, MAX_TERRAIN_GRID);
        let (grid_indices, block_layout) = block_indices(grid_size);
        let blocks = block_layout.blocks();
        let block_level_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("block levels"),
            size: wgpu::Extent3d { width: blocks, height: blocks, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let block_level_view = block_level_texture.create_view(&wgpu::TextureViewDescriptor::default());
        // Only a grid of every sample is drawn coarser far away (`prepare`).
        let started = Instant::now();
        let strays = (grid_size as usize >= heights.samples()).then(|| strays(heights.heights(), heights.samples(), heights.units_per_step()));
        log::info!("terrain strays worked out in {:.0} ms", started.elapsed().as_secs_f64() * 1000.0);
        let stray_view = match &strays {
            Some(strays) => {
                debug_assert_eq!(strays.bound.len(), (blocks * blocks) as usize);
                half_float_r_texture(&device, &queue, "terrain strays", blocks, &strays.field)
            }
            None => half_float_r_texture(&device, &queue, "terrain strays", 1, &[0]),
        };
        let wave_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("waves"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Linear,
            anisotropy_clamp: 4,
            ..Default::default()
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &bind_group_layout,
            entries: &bind_group_entries(&Bindings {
                globals: &globals_buffer,
                climate: &climate_buffer,
                heights: &height_view,
                fog: &fog_view,
                fog_sampler: &fog_sampler,
                shore: &shore_view,
                waves: &wave_view,
                wave_sampler: &wave_sampler,
                land: &land_view,
                detail: &detail_view,
                relief: &relief_view,
                block_levels: &block_level_view,
                strays: &stray_view,
                noise: &noise_view,
            }),
        });
        let sun_map = sun::SunMap::new(&device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[&bind_group_layout, &sun_map.layout],
            push_constant_ranges: &[],
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("shaders.wgsl"));
        let sun_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sun shadow map"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });
        let sun_pipeline = sun_depth_pipeline(&device, &sun_layout, &shader);

        let scene_pipelines = ScenePipelines::new(&device, &layout, &shader, format, depth_format, multisample);

        let meshes = MeshSet::build();
        let mesh_vertices = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("mesh vertices"),
            contents: bytemuck::cast_slice(&meshes.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let mesh_indices = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("mesh indices"),
            contents: bytemuck::cast_slice(&meshes.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let terrain_index_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("terrain indices"),
            contents: bytemuck::cast_slice(&grid_indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let height_ranges = HeightRanges::new(heights.samples(), heights.heights());

        let targets = SceneTargets::new(&device, config.width, config.height, format, depth_format, msaa_samples);
        let staging = (format != surface_format).then(|| FrameStaging::new(&device, format, config.width, config.height));
        let instance_buffer = InstanceBuffer::new(&device, 16_384);
        Self {
            backend,
            surface,
            device,
            queue,
            staging,
            config,
            draw_format: format,
            depth_format,
            samples: msaa_samples,
            targets,
            pipelines: scene_pipelines,
            bloom: None,
            bloom_on: false,
            bloom_supported,
            scene_layout: layout,
            shader,
            bind_group,
            sun_map,
            sun_pipeline,
            sun_drawn: false,
            globals_buffer,
            climate_buffer,
            mesh_vertices,
            mesh_indices,
            shape_indices: meshes.ranges,
            far_indices: meshes.far_ranges,
            mid_indices: meshes.mid_ranges,
            terrain_index_buffer,
            block_plan: BlockPlan::default(),
            block_layout,
            block_level_texture,
            block_level_view,
            coast_levels: None,
            strays,
            stray_view,
            height_ranges,
            bind_group_layout,
            height_view,
            height_texture,
            fog_view,
            fog_sampler,
            shore_view,
            wave_view,
            wave_sampler,
            land_view,
            detail_view,
            noise_view,
            relief_view,
            instance_buffer,
            flat_instances: Vec::new(),
            shape_instances: Vec::with_capacity(Shape::COUNT),
            far_instances: Vec::with_capacity(Shape::COUNT),
            mid_instances: Vec::with_capacity(Shape::COUNT),
            samples_per_side: heights.samples() as i32,
            grid_size,
            cell_units: heights.cell_units(),
            height_scale: heights.units_per_step() as f32,
            water_level: -1.0e6,
            lowest_ground: heights.heights().iter().copied().min().map_or(0.0, |lowest| f32::from(lowest) * heights.units_per_step() as f32),
            ground: HeightField::new(heights.samples(), heights.heights().to_vec(), heights.cell_units(), heights.units_per_step()),
            drawn: HeightField::new(heights.samples(), heights.heights().to_vec(), heights.cell_units(), heights.units_per_step()),
            pads: Vec::new(),
            icon_scale,
            fog_texture,
            fog_side: fog_extent,
            fog_scale,
            egui,
            draw_box: false,
            last_acquire: Duration::ZERO,
            quality: Quality::default_for_platform(),
            gpu_timer: None,
            skip: Skip::NONE,
        }
    }

    /// Uploads the latest fog of war, one byte per cell.
    pub fn update_fog(&self, bytes: &[u8]) {
        let side = self.fog_side;
        if bytes.len() == (side * side) as usize {
            self.queue.write_texture(
                self.fog_texture.as_image_copy(),
                bytes,
                wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(side), rows_per_image: Some(side) },
                wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
            );
        }
    }

    /// Uploads textures for a frame's interface. Call once per frame, before drawing it.
    pub fn begin_ui(&mut self, frame: &UiFrame) {
        for (id, delta) in &frame.textures.set {
            self.egui.update_texture(&self.device, &self.queue, *id, delta);
        }
    }

    /// Releases what a frame's interface no longer needs. Call once per frame, after drawing it.
    pub fn end_ui(&mut self, frame: &UiFrame) {
        for id in &frame.textures.free {
            self.egui.free_texture(id);
        }
    }

    /// Records the interface over whatever is already in the target.
    fn encode_ui(&mut self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, frame: &UiFrame) -> Vec<wgpu::CommandBuffer> {
        let extra = self.egui.update_buffers(&self.device, &self.queue, encoder, &frame.primitives, &frame.screen);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("interface"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        self.egui.render(&mut pass, &frame.primitives, &frame.screen);
        drop(pass);
        extra
    }

    /// How long the last frame waited for a drawable, which is how vsync paces frames.
    pub const fn last_acquire(&self) -> Duration {
        self.last_acquire
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.targets = SceneTargets::new(&self.device, width, height, self.draw_format, self.depth_format, self.samples);
        if self.staging.is_some() {
            self.staging = Some(FrameStaging::new(&self.device, self.draw_format, width, height));
        }
        if let Some((effect, _)) = &mut self.bloom {
            effect.resize(&self.device, width, height);
        }
    }

    fn prepare(&mut self, scene: &FrameScene<'_>) {
        self.grade_ground(&scene.instances.pads);
        let camera = scene.camera;
        let eye = camera.eye();
        let viewport = camera.viewport();

        // A grid covering the whole map draws every sample. Only on a map too big for it does
        // its spacing double with altitude, its first sample snapping to that spacing so that
        // hills do not shimmer as the camera moves.
        let (first, step) = if self.grid_size as i32 >= self.samples_per_side {
            ([0, 0], 1)
        } else {
            let cells = f64::from(self.grid_size - 1);
            let wanted_reach = camera.altitude() * 16.0;
            let wanted_step = (wanted_reach / (cells * self.cell_units)).ceil().max(1.0) as i32;
            let step = (wanted_step as u32).next_power_of_two().min((self.samples_per_side - 1).max(1) as u32) as i32;
            let focus = camera.focus();
            let half_span = (self.grid_size as i32 / 2) * step;
            let center = |value: f64| (value / self.cell_units) as i32;
            let snapped = |value: i32| (value - half_span).div_euclid(step) * step;
            ([snapped(center(focus[0])), snapped(center(focus[1]))], step)
        };

        // Blocks are drawn coarser where the grid covers every sample, as far as their ground
        // then strays by no more than `LOD_ERROR_PIXELS` on screen.
        let lod_reach = coast_reach(self.cell_units).filter(|_| step == 1 && self.strays.is_some());
        let screen_per_error = if lod_reach.is_some() { camera.screen_scale() / LOD_ERROR_PIXELS } else { 0.0 };
        let (coast_margin, coast_step) = lod_reach.unwrap_or((0.0, 1.0));

        let selection_box = scene.selection_box.map_or([0.0; 4], |(min, max)| {
            let x = |value: f64| (value / viewport[0] * 2.0 - 1.0) as f32;
            let y = |value: f64| (1.0 - value / viewport[1] * 2.0) as f32;
            [x(min[0]), y(max[1]), x(max[0]), y(min[1])]
        });
        self.draw_box = scene.selection_box.is_some();

        let (light_count, lights, light_colors) = blast_lights(scene.instances.shape(Shape::Flare));
        let focus = camera.focus();
        let focus_ground = self.ground.height_at(focus[0], focus[1]).max(f64::from(self.water_level));
        let sun_placement = sun::place(eye, [focus[0], focus[1], focus_ground], camera.altitude()).filter(|_| !self.skip.has(Skip::SHADOWS));
        self.sun_drawn = sun_placement.is_some();
        let (sun_view_proj, sun_map) = sun_placement.map_or(([[0.0; 4]; 4], [0.0; 4]), |placement| (placement.view_proj.to_cols_array_2d(), [1.0, placement.texel, sun::EDGE_FADE, 0.0]));
        let globals = Globals {
            view_proj: camera.view_projection().to_cols_array_2d(),
            viewport_lod: [viewport[0] as f32, viewport[1] as f32, LOD_DOT_RATIO, LOD_CUBE_RATIO],
            terrain_origin: [
                (f64::from(first[0]) * self.cell_units - eye[0]) as f32,
                (f64::from(first[1]) * self.cell_units - eye[1]) as f32,
                eye[2] as f32,
                self.cell_units as f32,
            ],
            terrain_grid: [first[0], first[1], step, self.samples_per_side],
            selection_box,
            terrain_scale: [self.height_scale, self.icon_scale, self.fog_scale, self.water_level],
            water: [scene.time, self.grid_size as f32, strategic_share(camera.zoom_from_closest()), self.quality.shader_value()],
            lod: [screen_per_error as f32, coast_margin as f32, coast_step as f32, if self.coast_levels.is_some() { 1.0 } else { 0.0 }],
            post: [if self.bloom_on { 1.0 } else { 0.0 }, if self.bloom_on { bloom::EMISSIVE_GAIN } else { 1.0 }, light_count as f32, 0.0],
            inverse_view_proj: camera.view_projection().inverse().to_cols_array_2d(),
            lights,
            light_colors,
            sun_view_proj,
            sun_map,
        };
        self.queue.write_buffer(&self.globals_buffer, 0, bytemuck::bytes_of(&globals));
        let placement = GridPlacement { first, step, size: self.grid_size, cell_units: self.cell_units, height_scale: f64::from(self.height_scale) };
        let water_level = if self.water_level > self.lowest_ground { f64::from(self.water_level) } else { f64::NEG_INFINITY };
        let lod = Lod { screen_per_error, strays: self.strays.as_ref().filter(|_| lod_reach.is_some()), coast: self.coast_levels.as_deref() };
        self.block_plan = plan_blocks(&placement, &self.height_ranges, &self.block_layout, camera.view_projection(), eye, water_level, &lod);
        let blocks = self.block_layout.blocks();
        self.queue.write_texture(
            self.block_level_texture.as_image_copy(),
            &self.block_plan.levels,
            wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(blocks), rows_per_image: Some(blocks) },
            wgpu::Extent3d { width: blocks, height: blocks, depth_or_array_layers: 1 },
        );
        // Only what can show in the picture is sent: the rest of the map's units, scenery, and
        // effects would be worked through by the graphics card and then thrown away.
        let sight = Sight::new(camera.view_projection(), viewport[1] as f32, self.icon_scale);
        let water = f64::from(self.water_level);
        let heights = &self.ground;
        let ground = |x: f32, y: f32| (heights.height_at(f64::from(x) + eye[0], f64::from(y) + eye[1]).max(water) - eye[2]) as f32;
        self.flat_instances.clear();
        self.shape_instances.clear();
        self.mid_instances.clear();
        self.far_instances.clear();
        for shape in Shape::ALL {
            let presence = match shape {
                Shape::Scar => Presence::OnGround,
                shape if shape.casts_shadow() => Presence::Shadowed,
                _ => Presence::Solid,
            };
            // Those small on screen are drawn from the shape's far model, if it has one: a few
            // boxes in place of hundreds of triangles that would each cover less than a pixel.
            // (Scars, smoke, and domes are drawn their own ways, and never as dots.)
            // Farther than a few dozen pixels across, the shape's fine parts are left out.
            let drawn_own_way = matches!(shape, Shape::Dome | Shape::Scar | Shape::Smoke | Shape::Flare);
            let has_far = self.far_indices[shape as usize] != self.shape_indices[shape as usize] && !drawn_own_way;
            let has_mid = self.mid_indices[shape as usize] != self.shape_indices[shape as usize] && !drawn_own_way;
            let far = |part: &UnitInstanceRaw| has_far && is_small(part);
            let mid = |part: &UnitInstanceRaw| has_mid && !far(part) && is_middling(part);
            let seen = || scene.instances.shape(shape).iter().filter(|part| sight.sees(part, presence, ground));
            let start = self.flat_instances.len() as u32;
            self.flat_instances.extend(seen().filter(|part| !far(part) && !mid(part)));
            let mid_start = self.flat_instances.len() as u32;
            self.shape_instances.push(start..mid_start);
            if has_mid {
                self.flat_instances.extend(seen().filter(|part| mid(part)));
            }
            let far_start = self.flat_instances.len() as u32;
            self.mid_instances.push(mid_start..far_start);
            if has_far {
                self.flat_instances.extend(seen().filter(|part| far(part)));
            }
            self.far_instances.push(far_start..self.flat_instances.len() as u32);
        }
        self.instance_buffer.write(&self.device, &self.queue, &self.flat_instances);
    }

    /// Draws the scene into `target`: directly, or with bloom on, into bloom's bright target,
    /// and from there with its glow.
    fn encode(&self, encoder: &mut wgpu::CommandEncoder, target: &wgpu::TextureView) {
        self.encode_sun(encoder);
        match self.active_bloom() {
            Some((effect, pipelines)) => {
                let (view, resolve_target) = effect.scene_attachment();
                self.encode_scene(encoder, view, resolve_target, pipelines);
                effect.encode(encoder, target);
            }
            None => match &self.targets.color {
                Some(color) => self.encode_scene(encoder, color, Some(target), &self.pipelines),
                None => self.encode_scene(encoder, target, None, &self.pipelines),
            },
        }
    }

    /// Draws what casts a shadow near enough the camera into the sun's shadow map (sun.rs), or
    /// clears it while it is not drawn, so that it shadows nothing.
    fn encode_sun(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sun shadow map"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.sun_map.view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        if !self.sun_drawn {
            return;
        }
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_pipeline(&self.sun_pipeline);
        pass.set_vertex_buffer(0, self.mesh_vertices.slice(..));
        pass.set_vertex_buffer(1, self.instance_buffer.buffer.slice(..));
        pass.set_index_buffer(self.mesh_indices.slice(..), wgpu::IndexFormat::Uint32);
        // Only shapes near enough to be drawn whole or from their middle models: those drawn
        // from their far models are too small for shadows on them to show.
        for ((indices, instances), shape) in self.shape_indices.iter().zip(&self.shape_instances).zip(Shape::ALL) {
            if !instances.is_empty() && shape.casts_shadow() && self.skip.draws(shape) {
                pass.draw_indexed(indices.clone(), 0, instances.clone());
            }
        }
        for ((indices, instances), shape) in self.mid_indices.iter().zip(&self.mid_instances).zip(Shape::ALL) {
            if !instances.is_empty() && shape.casts_shadow() && self.skip.draws(shape) {
                pass.draw_indexed(indices.clone(), 0, instances.clone());
            }
        }
    }

    /// Draws the scene into `view` with `pipelines`, made for its format. With several samples
    /// per pixel, they are averaged into `resolve_target` as the pass ends.
    fn encode_scene(&self, encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView, resolve_target: Option<&wgpu::TextureView>, pipelines: &ScenePipelines) {
        let store = if resolve_target.is_some() { wgpu::StoreOp::Discard } else { wgpu::StoreOp::Store };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(BACKGROUND), store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.targets.depth,
                // Reversed Z: the far plane is 0.
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0), store: wgpu::StoreOp::Discard }),
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_bind_group(1, &self.sun_map.bind_group, &[]);
        let timer = self.gpu_timer.as_ref();
        let stamp = |pass: &mut wgpu::RenderPass<'_>, index| {
            if let Some(timer) = timer {
                timer.stamp(pass, index);
            }
        };

        let skip = self.skip;
        stamp(&mut pass, 0);
        pass.set_pipeline(&pipelines.terrain);
        pass.set_index_buffer(self.terrain_index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        for run in self.block_plan.terrain.iter().filter(|_| !skip.has(Skip::TERRAIN)) {
            pass.draw_indexed(run.clone(), 0, 0..1);
        }
        if !self.block_plan.far_terrain.is_empty() && !skip.has(Skip::TERRAIN) {
            pass.set_pipeline(&pipelines.far_terrain);
            for run in &self.block_plan.far_terrain {
                pass.draw_indexed(run.clone(), 0, 0..1);
            }
        }
        // The sky and the dark round the map, where the ground left the far plane showing.
        pass.set_pipeline(&pipelines.sky);
        pass.draw(0..3, 0..1);
        stamp(&mut pass, 1);

        pass.set_vertex_buffer(0, self.mesh_vertices.slice(..));
        pass.set_vertex_buffer(1, self.instance_buffer.buffer.slice(..));
        pass.set_index_buffer(self.mesh_indices.slice(..), wgpu::IndexFormat::Uint32);
        // Battle scars go on the bare ground, under the shadows.
        let scars = &self.shape_instances[Shape::Scar as usize];
        if !scars.is_empty() && !skip.has(Skip::SHADOWS) {
            pass.set_pipeline(&pipelines.scar);
            pass.draw_indexed(self.shape_indices[Shape::Scar as usize].clone(), 0, scars.clone());
        }
        // Shadows go on the bare ground, before the units that cast them stand over them.
        pass.set_pipeline(&pipelines.shadow);
        pass.set_stencil_reference(0);
        for ((indices, instances), shape) in self.shape_indices.iter().zip(&self.shape_instances).zip(Shape::ALL) {
            if !instances.is_empty() && shape.casts_shadow() && !skip.has(Skip::SHADOWS) && skip.draws(shape) {
                pass.draw_indexed(indices.clone(), 0, instances.clone());
            }
        }
        let distant = self.mid_indices.iter().zip(&self.mid_instances).chain(self.far_indices.iter().zip(&self.far_instances));
        for ((indices, instances), shape) in distant.zip(Shape::ALL.into_iter().cycle()) {
            if !instances.is_empty() && shape.casts_shadow() && !skip.has(Skip::SHADOWS) && skip.draws(shape) {
                pass.draw_indexed(indices.clone(), 0, instances.clone());
            }
        }
        pass.set_pipeline(&pipelines.unit);
        for ((indices, instances), shape) in self.shape_indices.iter().zip(&self.shape_instances).zip(Shape::ALL) {
            if !instances.is_empty() && !matches!(shape, Shape::Dome | Shape::Scar | Shape::Smoke | Shape::Flare) && !skip.has(Skip::NEAR) && skip.draws(shape) {
                pass.draw_indexed(indices.clone(), 0, instances.clone());
            }
        }
        let distant = self.mid_indices.iter().zip(&self.mid_instances).chain(self.far_indices.iter().zip(&self.far_instances));
        for ((indices, instances), shape) in distant.zip(Shape::ALL.into_iter().cycle()) {
            if !instances.is_empty() && !skip.has(Skip::DISTANT) && skip.draws(shape) {
                pass.draw_indexed(indices.clone(), 0, instances.clone());
            }
        }
        stamp(&mut pass, 2);
        // Water over the units, so that what is under it shows through, tinted by its depth.
        // Only over the blocks in the picture with ground under the water.
        if !self.block_plan.water.is_empty() && !skip.has(Skip::WATER) {
            pass.set_pipeline(&pipelines.water);
            pass.set_index_buffer(self.terrain_index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            for run in &self.block_plan.water {
                pass.draw_indexed(run.clone(), 0, 0..1);
            }
            pass.set_index_buffer(self.mesh_indices.slice(..), wgpu::IndexFormat::Uint32);
        }
        stamp(&mut pass, 3);
        // Ships' wakes, on the water just drawn: the scars' instances again, of which the wake
        // shader keeps only the wakes.
        let scars = &self.shape_instances[Shape::Scar as usize];
        if !scars.is_empty() && !self.block_plan.water.is_empty() && !skip.has(Skip::WAKES) {
            pass.set_pipeline(&pipelines.wake);
            pass.draw_indexed(self.shape_indices[Shape::Scar as usize].clone(), 0, scars.clone());
        }
        let smoke = &self.shape_instances[Shape::Smoke as usize];
        if !smoke.is_empty() && !skip.has(Skip::SMOKE) {
            pass.set_pipeline(&pipelines.smoke);
            pass.draw_indexed(self.shape_indices[Shape::Smoke as usize].clone(), 0, smoke.clone());
        }
        // Light from fire, shots and sparks, added over everything, smoke too.
        let flares = &self.shape_instances[Shape::Flare as usize];
        if !flares.is_empty() && !skip.has(Skip::SMOKE) {
            pass.set_pipeline(&pipelines.flare);
            pass.draw_indexed(self.shape_indices[Shape::Flare as usize].clone(), 0, flares.clone());
        }
        let domes = &self.shape_instances[Shape::Dome as usize];
        if !domes.is_empty() && !skip.has(Skip::DOMES) {
            pass.set_pipeline(&pipelines.dome);
            pass.draw_indexed(self.shape_indices[Shape::Dome as usize].clone(), 0, domes.clone());
        }

        if self.draw_box {
            pass.set_pipeline(&pipelines.selection_box);
            pass.draw(0..24, 0..1);
        }
    }

    pub fn render(&mut self, scene: &FrameScene<'_>, ui: Option<&UiFrame>) {
        self.prepare(scene);
        let acquire_started = Instant::now();
        let acquired = self.surface.get_current_texture();
        self.last_acquire = acquire_started.elapsed();
        let frame = match acquired {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            Err(error) => {
                log::warn!("skipping frame: {error}");
                return;
            }
        };
        let surface_view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let staging = self.staging.take();
        let view = staging.as_ref().map_or(&surface_view, |staging| &staging.view);
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame") });
        self.encode(&mut encoder, view);
        if let Some(timer) = &mut self.gpu_timer {
            timer.resolve(&mut encoder);
        }
        let extra = ui.map_or_else(Vec::new, |ui| self.encode_ui(&mut encoder, view, ui));
        if let Some(staging) = &staging {
            // The same bytes: formats that differ only in being sRGB copy one to the other.
            encoder.copy_texture_to_texture(staging.texture.as_image_copy(), frame.texture.as_image_copy(), wgpu::Extent3d { width: self.config.width, height: self.config.height, depth_or_array_layers: 1 });
        }
        self.staging = staging;
        self.queue.submit(extra.into_iter().chain([encoder.finish()]));
        if let Some(timer) = &mut self.gpu_timer {
            timer.after_submit(&self.device);
        }
        frame.present();
    }

    /// Draws a scene offscreen and saves it as a 24-bit BMP, for test runs.
    pub fn capture(&mut self, scene: &FrameScene<'_>, ui: Option<&UiFrame>, path: &Path) -> io::Result<()> {
        let (width, height, pixels) = self.capture_rgba(scene, ui);
        fs::write(path, encode_bmp(&pixels, width, height, width * 4, true))
    }

    /// The size of the picture drawn, in pixels.
    pub const fn picture_size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    /// Draws a scene offscreen `frames` times and returns how long the terrain, units, and water
    /// took on the graphics card, in milliseconds on average, if the adapter can time them (not
    /// every one can: Apple's cannot, inside a pass), and how long each frame took from start to
    /// finish, waited for, which every adapter can. For comparing fixed views before and after
    /// a change (`--landscape-frames`).
    pub fn time_scene(&mut self, scene: &FrameScene<'_>, frames: u32) -> (Option<[f64; 3]>, f64) {
        let timer = GpuTimer::new(&self.device, &self.queue);
        let timed = timer.is_some();
        let running = std::mem::replace(&mut self.gpu_timer, timer);
        self.prepare(scene);
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("timing"),
            size: wgpu::Extent3d { width: self.config.width, height: self.config.height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.draw_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        // A timer reads every other frame back, so this draws about twice as many, with a limit
        // for an adapter whose timestamps never arrive.
        let started = Instant::now();
        let mut drawn = 0_u32;
        for _ in 0..frames * 4 + 4 {
            if self.gpu_timer.as_ref().is_some_and(|timer| timer.frames() >= frames) || !timed && drawn >= frames {
                break;
            }
            let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("timing") });
            self.encode(&mut encoder, &view);
            if let Some(timer) = &mut self.gpu_timer {
                timer.resolve(&mut encoder);
            }
            self.queue.submit([encoder.finish()]);
            if let Some(timer) = &mut self.gpu_timer {
                timer.after_submit(&self.device);
            }
            self.device.poll(wgpu::Maintain::Wait);
            drawn += 1;
        }
        let wall_ms = started.elapsed().as_secs_f64() * 1000.0 / f64::from(drawn.max(1));
        let timer = std::mem::replace(&mut self.gpu_timer, running);
        (timer.and_then(|timer| timer.averages_ms()), wall_ms)
    }

    /// Draws a scene offscreen and returns its width, height, and pixels, four bytes each in
    /// red, green, blue, alpha order, row by row from the top.
    pub fn capture_rgba(&mut self, scene: &FrameScene<'_>, ui: Option<&UiFrame>) -> (u32, u32, Vec<u8>) {
        self.prepare(scene);
        let (width, height) = (self.config.width, self.config.height);
        let extent = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
        let target = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.draw_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let bytes_per_row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let readback = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture readback"),
            size: u64::from(bytes_per_row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("capture") });
        self.encode(&mut encoder, &view);
        let extra = ui.map_or_else(Vec::new, |ui| self.encode_ui(&mut encoder, &view, ui));
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::ImageCopyBuffer {
                buffer: &readback,
                layout: wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(bytes_per_row), rows_per_image: Some(height) },
            },
            extent,
        );
        self.queue.submit(extra.into_iter().chain([encoder.finish()]));
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |result| result.expect("capture buffer maps"));
        self.device.poll(wgpu::Maintain::Wait);
        let is_rgba = matches!(self.draw_format, wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Rgba8UnormSrgb);
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        {
            let mapped = slice.get_mapped_range();
            for y in 0..height {
                let row = &mapped[(y * bytes_per_row) as usize..(y * bytes_per_row + width * 4) as usize];
                for pixel in row.as_chunks::<4>().0 {
                    if is_rgba {
                        pixels.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
                    } else {
                        pixels.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
                    }
                }
            }
        }
        readback.unmap();
        (width, height, pixels)
    }
}

/// The scene's pipelines, for drawing into a target of one format: the window's, or the
/// bright one that bloom spreads light from (bloom.rs).
struct ScenePipelines {
    unit: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    scar: wgpu::RenderPipeline,
    wake: wgpu::RenderPipeline,
    terrain: wgpu::RenderPipeline,
    /// The same for blocks drawn coarser, lit from the relief field at each pixel.
    far_terrain: wgpu::RenderPipeline,
    selection_box: wgpu::RenderPipeline,
    dome: wgpu::RenderPipeline,
    water: wgpu::RenderPipeline,
    smoke: wgpu::RenderPipeline,
    flare: wgpu::RenderPipeline,
    /// The sky, and the dark round the map, wherever nothing else was drawn.
    sky: wgpu::RenderPipeline,
}

impl ScenePipelines {
    fn new(device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &wgpu::ShaderModule, format: wgpu::TextureFormat, depth_format: wgpu::TextureFormat, multisample: wgpu::MultisampleState) -> Self {
        let depth = |write: bool, compare| {
            Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: write,
                depth_compare: compare,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            })
        };
        let targets = [Some(wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })];

        let mesh_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 9 => Uint32, 10 => Float32x3];
        let instance_attributes = wgpu::vertex_attr_array![
            2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Unorm8x4, 8 => Unorm8x4, 11 => Uint32
        ];
        let unit_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("units"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_unit",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &mesh_attributes,
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<UnitInstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &instance_attributes,
                    },
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_unit",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &targets,
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth(true, wgpu::CompareFunction::Greater),
            multisample,
            multiview: None,
        });
        let terrain = |label, fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: shader,
                    entry_point: "vs_terrain",
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: shader,
                    entry_point: fragment,
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &targets,
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: depth(true, wgpu::CompareFunction::Greater),
                multisample,
                multiview: None,
            })
        };
        let terrain_pipeline = terrain("terrain", "fs_terrain");
        let far_terrain_pipeline = terrain("far terrain", "fs_terrain_far");
        let box_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("selection box"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_box",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_box",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &targets,
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth(false, wgpu::CompareFunction::Always),
            multisample,
            multiview: None,
        });

        // Shadows darken the ground already drawn, each pixel only once however many shapes
        // cover it: the first to reach a pixel marks it in the stencil, and the rest skip it.
        let darken = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::Src, operation: wgpu::BlendOperation::Add },
                alpha: wgpu::BlendComponent::REPLACE,
            }),
            write_mask: wgpu::ColorWrites::COLOR,
        })];
        let once = wgpu::StencilFaceState {
            compare: wgpu::CompareFunction::Equal,
            fail_op: wgpu::StencilOperation::Keep,
            depth_fail_op: wgpu::StencilOperation::Keep,
            pass_op: wgpu::StencilOperation::IncrementClamp,
        };
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadows"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_shadow",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &mesh_attributes,
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<UnitInstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &instance_attributes,
                    },
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_shadow",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &darken,
            }),
            // Flattened onto the ground, a shape's faces overlap both ways up.
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: depth_format,
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Greater,
                stencil: wgpu::StencilState { front: once, back: once, read_mask: 0xff, write_mask: 0xff },
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample,
            multiview: None,
        });

        // Craters and scorch marks, blended onto the ground before the shadows fall on them.
        let blended_scars = [Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::COLOR })];
        let scar_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("battle scars"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_scar",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &mesh_attributes,
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<UnitInstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &instance_attributes,
                    },
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_scar",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &blended_scars,
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: depth(false, wgpu::CompareFunction::Greater),
            multisample,
            multiview: None,
        });
        // Ships' wakes: the same flat marks, blended over the water after it is drawn.
        let wake_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("wakes"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_scar",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &mesh_attributes,
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<UnitInstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &instance_attributes,
                    },
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_wake",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &blended_scars,
            }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: depth(false, wgpu::CompareFunction::Greater),
            multisample,
            multiview: None,
        });

        // See-through, so drawn last, tested against the scene but leaving its depth alone.
        let blended = [Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })];
        let dome_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shield domes"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_dome",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &mesh_attributes,
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<UnitInstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &instance_attributes,
                    },
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_dome",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &blended,
            }),
            // Only the near side, so that the far side does not haze over what is inside.
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: depth(false, wgpu::CompareFunction::Greater),
            multisample,
            multiview: None,
        });

        // The water's surface: the terrain grid again, flat at the water's height, see-through,
        // and hidden wherever the ground stands above it.
        let water_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("water"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_water",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_water",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                // The water's color comes already multiplied by how much it covers, so that its
                // sun glints add light over the seabed instead of hiding it.
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth(false, wgpu::CompareFunction::Greater),
            multisample,
            multiview: None,
        });

        // Smoke: lit like the units, but see-through, over everything solid.
        let smoke_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("smoke"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_smoke",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &mesh_attributes,
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<UnitInstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &instance_attributes,
                    },
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_smoke",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &blended,
            }),
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: depth(false, wgpu::CompareFunction::Greater),
            multisample,
            multiview: None,
        });
        // Light from fire, shots and sparks: added onto what is behind it, never hiding it.
        let added = [Some(wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::One, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
                alpha: wgpu::BlendComponent { src_factor: wgpu::BlendFactor::Zero, dst_factor: wgpu::BlendFactor::One, operation: wgpu::BlendOperation::Add },
            }),
            write_mask: wgpu::ColorWrites::COLOR,
        })];
        let flare_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("flare"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_smoke",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<MeshVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &mesh_attributes,
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<UnitInstanceRaw>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &instance_attributes,
                    },
                ],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_flare",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &added,
            }),
            primitive: wgpu::PrimitiveState { cull_mode: Some(wgpu::Face::Back), ..Default::default() },
            depth_stencil: depth(false, wgpu::CompareFunction::Greater),
            multisample,
            multiview: None,
        });

        // Only where the depth is still as cleared, at the far plane: nothing else drawn there.
        let sky_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: "vs_sky",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: "fs_sky",
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &targets,
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth(false, wgpu::CompareFunction::Equal),
            multisample,
            multiview: None,
        });

        Self {
            unit: unit_pipeline,
            shadow: shadow_pipeline,
            scar: scar_pipeline,
            wake: wake_pipeline,
            terrain: terrain_pipeline,
            far_terrain: far_terrain_pipeline,
            selection_box: box_pipeline,
            dome: dome_pipeline,
            water: water_pipeline,
            smoke: smoke_pipeline,
            flare: flare_pipeline,
            sky: sky_pipeline,
        }
    }
}

/// Encodes 4-byte pixels as a top-down 24-bit BMP. BMP stores blue first.
/// A one-byte-a-texel texture, `side` texels a side, filled with `bytes`, and its view.
/// How many texels a side the noise tile has: the shaders' noise repeats every this many of
/// its cells, which at the finest scale they use is a few hundred units.
const NOISE_SIDE: u32 = 256;

/// The noise tile: one random value a texel, from an integer hash of where it is, so that it
/// is the same on every machine. The shaders sample it between texels, eased (`value_noise`),
/// which gives the same smooth noise as working the hash out at every corner, in one fetch.
fn noise_texels() -> Vec<u8> {
    (0..NOISE_SIDE * NOISE_SIDE)
        .map(|index| {
            let mut value = index.wrapping_mul(0x9e37_79b9) ^ 0x85eb_ca6b;
            value ^= value >> 15;
            value = value.wrapping_mul(0x2c1b_3c6d);
            value ^= value >> 12;
            value = value.wrapping_mul(0x297a_2d39);
            value ^= value >> 15;
            (value >> 24) as u8
        })
        .collect()
}

fn r8_texture(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, side: u32, bytes: &[u8]) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    // Rows of a texture write need not be aligned, only those of a buffer copy.
    queue.write_texture(
        texture.as_image_copy(),
        bytes,
        wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(side), rows_per_image: Some(side) },
        wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// A four-byte-a-texel texture from its mip levels, largest first, each `(side, texels)`, and its
/// view.
fn rgba_texture(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, levels: &[(u32, &[u8])]) -> wgpu::TextureView {
    let side = levels[0].0;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (mip_level, &(side, texels)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::ImageCopyTexture { texture: &texture, mip_level: mip_level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            texels,
            wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(side * 4), rows_per_image: Some(side) },
            wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        );
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// A texture of four half floats a texel from its mip levels, largest first, each `(side,
/// texels)`, and its view.
fn half_float_texture(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, levels: &[(u32, &[u16])]) -> wgpu::TextureView {
    let side = levels[0].0;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (mip_level, &(side, texels)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::ImageCopyTexture { texture: &texture, mip_level: mip_level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            bytemuck::cast_slice(texels),
            wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(side * 8), rows_per_image: Some(side) },
            wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
        );
    }
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// A texture of one half float a texel, `side` a side, and its view.
fn half_float_r_texture(device: &wgpu::Device, queue: &wgpu::Queue, label: &str, side: u32, texels: &[u16]) -> wgpu::TextureView {
    let size = wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(texture.as_image_copy(), bytemuck::cast_slice(texels), wgpu::ImageDataLayout { offset: 0, bytes_per_row: Some(side * 2), rows_per_image: Some(side) }, size);
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// What the shaders read, in binding order.
struct Bindings<'a> {
    globals: &'a wgpu::Buffer,
    climate: &'a wgpu::Buffer,
    heights: &'a wgpu::TextureView,
    fog: &'a wgpu::TextureView,
    fog_sampler: &'a wgpu::Sampler,
    shore: &'a wgpu::TextureView,
    waves: &'a wgpu::TextureView,
    wave_sampler: &'a wgpu::Sampler,
    land: &'a wgpu::TextureView,
    detail: &'a wgpu::TextureView,
    relief: &'a wgpu::TextureView,
    block_levels: &'a wgpu::TextureView,
    strays: &'a wgpu::TextureView,
    noise: &'a wgpu::TextureView,
}

fn bind_group_entries<'a>(bindings: &Bindings<'a>) -> [wgpu::BindGroupEntry<'a>; 14] {
    [
        wgpu::BindGroupEntry { binding: 0, resource: bindings.globals.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(bindings.heights) },
        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(bindings.fog) },
        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(bindings.fog_sampler) },
        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(bindings.shore) },
        wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(bindings.waves) },
        wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::Sampler(bindings.wave_sampler) },
        wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(bindings.land) },
        wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(bindings.detail) },
        wgpu::BindGroupEntry { binding: 9, resource: bindings.climate.as_entire_binding() },
        wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(bindings.relief) },
        wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(bindings.block_levels) },
        wgpu::BindGroupEntry { binding: 12, resource: wgpu::BindingResource::TextureView(bindings.strays) },
        wgpu::BindGroupEntry { binding: 13, resource: wgpu::BindingResource::TextureView(bindings.noise) },
    ]
}

fn make_bind_group(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, renderer: &Renderer) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("globals"),
        layout,
        entries: &bind_group_entries(&Bindings {
            globals: &renderer.globals_buffer,
            climate: &renderer.climate_buffer,
            heights: &renderer.height_view,
            fog: &renderer.fog_view,
            fog_sampler: &renderer.fog_sampler,
            shore: &renderer.shore_view,
            waves: &renderer.wave_view,
            wave_sampler: &renderer.wave_sampler,
            land: &renderer.land_view,
            detail: &renderer.detail_view,
            relief: &renderer.relief_view,
            block_levels: &renderer.block_level_view,
            strays: &renderer.stray_view,
            noise: &renderer.noise_view,
        }),
    })
}

fn encode_bmp(pixels: &[u8], width: u32, height: u32, stride: u32, rgba_input: bool) -> Vec<u8> {
    let row_size = (width * 3).next_multiple_of(4);
    let image_size = row_size * height;
    let mut out = Vec::with_capacity(54 + image_size as usize);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(54 + image_size).to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&(-(height as i32)).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&24u16.to_le_bytes());
    out.extend_from_slice(&[0; 4]);
    out.extend_from_slice(&image_size.to_le_bytes());
    out.extend_from_slice(&[0; 16]);
    for y in 0..height {
        let row = &pixels[(y * stride) as usize..];
        for x in 0..width as usize {
            let pixel = &row[x * 4..x * 4 + 4];
            if rgba_input {
                out.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
            } else {
                out.extend_from_slice(&pixel[..3]);
            }
        }
        out.resize(out.len() + (row_size - width * 3) as usize, 0);
    }
    out
}

/// What draws units into the sun's shadow map: their depth only, seen from the sun, pushed a
/// little further away by their slope so that faces do not shadow themselves.
fn sun_depth_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, shader: &wgpu::ShaderModule) -> wgpu::RenderPipeline {
    let mesh_attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 9 => Uint32, 10 => Float32x3];
    let instance_attributes = wgpu::vertex_attr_array![
        2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Unorm8x4, 8 => Unorm8x4, 11 => Uint32
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sun shadow map"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: "vs_sun_depth",
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[
                wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<MeshVertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &mesh_attributes,
                },
                wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<UnitInstanceRaw>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &instance_attributes,
                },
            ],
        },
        fragment: None,
        // Both faces: thin parts such as plates and wings have only one side towards the sun.
        primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: sun::FORMAT,
            depth_write_enabled: true,
            depth_compare: wgpu::CompareFunction::Less,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Big round glows light their surroundings, the brightest first; shots, embers and flat
    /// flashes do not.
    #[test]
    fn explosions_light_their_surroundings() {
        let glow = |at: [f32; 3], size: [f32; 3], strength: u8| UnitInstanceRaw {
            model_matrix: [[size[0], 0.0, 0.0, 0.0], [0.0, size[1], 0.0, 0.0], [0.0, 0.0, size[2], 0.0], [at[0], at[1], at[2], 1.0]],
            color: [1.0; 4],
            hull: [255, 200, 100, strength],
            glow: [255, 200, 100, 0],
            marks: 0,
        };
        let flares = [
            glow([10.0, 0.0, 0.0], [12.0; 3], 100),
            glow([20.0, 0.0, 0.0], [1.0, 1.0, 4.0], 255),
            glow([30.0, 0.0, 0.0], [30.0, 30.0, 1.2], 255),
            glow([40.0, 0.0, 0.0], [20.0; 3], 255),
            glow([5000.0, 0.0, 0.0], [20.0; 3], 255),
        ];
        let (count, lights, colors) = blast_lights(&flares);
        assert_eq!(count, 2, "only the two big round glows near the eye");
        assert_eq!(lights[0][0], 40.0, "the brighter first");
        assert!((lights[0][3] - 20.0 * LIGHT_REACH).abs() < 1e-3);
        assert!(colors[0][0] > colors[1][0], "dimmer as it fades");
        let many = vec![glow([0.0; 3], [10.0; 3], 255); 20];
        assert_eq!(blast_lights(&many).0, MAX_LIGHTS);
    }

    /// The shaders compile, as the graphics device would compile them, so that a mistake in them
    /// fails here rather than only when the game starts.
    #[test]
    fn the_shaders_compile() {
        let module = naga::front::wgsl::parse_str(include_str!("shaders.wgsl")).unwrap_or_else(|error| panic!("{}", error.emit_to_string(include_str!("shaders.wgsl"))));
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
            .validate(&module)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(include_str!("shaders.wgsl"))));
    }

    /// The uniforms are laid out as the shaders read them.
    #[test]
    fn the_globals_match_the_shaders() {
        let module = naga::front::wgsl::parse_str(include_str!("shaders.wgsl")).expect("the shaders parse");
        let globals = module.types.iter().find(|(_, ty)| ty.name.as_deref() == Some("Globals")).expect("the shaders have Globals").1;
        let naga::TypeInner::Struct { span, .. } = globals.inner else { panic!("Globals is a struct") };
        assert_eq!(span as usize, std::mem::size_of::<Globals>());
    }

    /// A part is drawn from its far model from where the shader begins to turn it into its dot,
    /// and one that never becomes a dot, such as a foundation, never is.
    #[test]
    fn a_part_is_small_from_where_it_begins_to_turn_into_its_dot() {
        let part = |distance: f32, icon: f32| UnitInstanceRaw {
            model_matrix: [[0.0, -18.0, 0.0, 0.0], [18.0, 0.0, 0.0, 0.0], [0.0, 0.0, 18.0, 0.0], [0.0, 0.0, -distance, 1.0]],
            color: [1.0, 1.0, 1.0, icon],
            hull: [0; 4],
            glow: [0; 4],
            marks: 0,
        };
        let begins = 18.0 / LOD_CUBE_RATIO;
        assert!(!is_small(&part(begins * 0.99, 2.5)), "still wholly its model");
        assert!(is_small(&part(begins * 1.01, 2.5)));
        assert!(is_small(&part(18.0 / LOD_DOT_RATIO * 2.0, 2.5)), "and all the way to a dot");
        assert!(!is_small(&part(begins * 100.0, 0.0)), "what has no dot is never small");
    }

    #[test]
    fn bmp_is_top_down_with_padded_rows() {
        // Two 1 x 1 rows of BGRA input with a 4-byte stride.
        let bmp = encode_bmp(&[1, 2, 3, 255, 4, 5, 6, 255], 1, 2, 4, false);
        assert_eq!(&bmp[..2], b"BM");
        assert_eq!(bmp.len(), 54 + 8);
        assert_eq!(&bmp[54..58], &[1, 2, 3, 0]);
        assert_eq!(&bmp[58..62], &[4, 5, 6, 0]);
    }
}
