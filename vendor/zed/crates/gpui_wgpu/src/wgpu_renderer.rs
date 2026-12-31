use crate::wgpu_meshes::MeshPass;
use crate::wgpu_planars::{PlanarParams, PlanarPass};
use crate::{CompositorGpuHint, DeviceErrorState, WgpuAtlas, WgpuContext};
use anyhow::{Context as _, Result};
use bytemuck::{Pod, Zeroable};
use collections::FxHashMap;
use gpui::{
    AtlasTextureId, Background, Bounds, Corners, DevicePixels, GpuSpecs, Path, Point,
    PrimitiveBatch, ScaledPixels, Scene, Size, get_gamma_correction_ratios,
};
use log::warn;
#[cfg(not(target_family = "wasm"))]
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use smallvec::SmallVec;
use std::cell::RefCell;
use std::num::NonZeroU64;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

const MAX_INSTANCE_BUFFER_SIZE: u64 = 256 * 1024 * 1024;

const INSTANCE_TEXTURE_TEXEL_SIZE: u64 = 16;

/// SKWIR: the path textures cover the box of a frame's paths, its sides
/// rounded up to this many device pixels, so a box that moves or grows a
/// little (a route dragged on a map) keeps them.
const PATH_TEXTURE_STEP: u32 = 128;

/// SKWIR: path textures larger than a frame's box by this factor in area are
/// made again at its size.
const PATH_TEXTURE_SHRINK: u64 = 4;

/// Shader variant for backends with storage buffer support: the shared shader
/// logic plus the storage-buffer instance transport.
const STORAGE_BUFFER_SHADERS: &str = concat!(
    include_str!("shaders.wgsl"),
    include_str!("shaders_storage.wgsl"),
);

/// Shader variant for WebGL2, which has no storage buffers: the shared shader
/// logic plus the texture-based instance transport.
const WEBGL_SHADERS: &str = concat!(
    include_str!("shaders.wgsl"),
    include_str!("shaders_webgl.wgsl"),
);

/// Subpixel text rendering requires dual-source blending, which WebGL2 lacks, so
/// this variant only ever runs with the storage-buffer transport. The `enable`
/// directive must precede all declarations.
const SUBPIXEL_SHADERS: &str = concat!(
    "enable dual_source_blending;\n",
    include_str!("shaders.wgsl"),
    include_str!("shaders_storage.wgsl"),
    include_str!("shaders_subpixel.wgsl"),
);

fn least_common_multiple(left: u64, right: u64) -> u64 {
    let mut first = left;
    let mut second = right;
    while second != 0 {
        let remainder = first % second;
        first = second;
        second = remainder;
    }
    left / first * right
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GlobalParams {
    viewport_size: [f32; 2],
    premultiplied_alpha: u32,
    pad: u32,
    /// SKWIR: where the path textures lie in the frame, in device pixels,
    /// and how large they are.
    path_texture_origin: [f32; 2],
    path_texture_size: [f32; 2],
}

/// SKWIR: where a frame's path textures lie in it, in device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PathTextureRect {
    origin: [f32; 2],
    size: [f32; 2],
}

impl PathTextureRect {
    /// A frame without paths, whose textures are never sampled.
    const UNUSED: Self = Self {
        origin: [0.0, 0.0],
        size: [1.0, 1.0],
    };
}

/// SKWIR: the box of what paths draw in a frame of `size`, in whole device
/// pixels (its origin, its width and height), or `None` where they draw
/// nothing in it.
fn paths_box(
    bounds: impl IntoIterator<Item = Bounds<ScaledPixels>>,
    size: Size<DevicePixels>,
) -> Option<((u32, u32), (u32, u32))> {
    let union = bounds
        .into_iter()
        .reduce(|union, bounds| union.union(&bounds))?;
    let clamp = |value: f32, limit: i32| value.clamp(0.0, limit.max(0) as f32);
    let left = clamp(union.origin.x.0.floor(), size.width.0);
    let top = clamp(union.origin.y.0.floor(), size.height.0);
    let right = clamp((union.origin.x.0 + union.size.width.0).ceil(), size.width.0);
    let bottom = clamp(
        (union.origin.y.0 + union.size.height.0).ceil(),
        size.height.0,
    );
    (right > left && bottom > top).then_some((
        (left as u32, top as u32),
        ((right - left) as u32, (bottom - top) as u32),
    ))
}

/// SKWIR: the size path textures are made at for a box of `needed`, in a
/// frame of `size`, when those there now (`current`) do not fit it: rounded
/// up to [`PATH_TEXTURE_STEP`] within the frame, and on a side where they
/// were larger, as large as they were, so frames whose box is wide and frames
/// whose box is tall do not make them again in turn. `None` keeps them: they
/// hold the box, and are not [`PATH_TEXTURE_SHRINK`] times larger.
fn path_texture_size(
    needed: (u32, u32),
    size: Size<DevicePixels>,
    current: Option<(u32, u32)>,
) -> Option<(u32, u32)> {
    let round_up = |extent: u32, limit: i32| {
        extent
            .next_multiple_of(PATH_TEXTURE_STEP)
            .min(limit.max(1) as u32)
            .max(extent)
    };
    let wanted = (
        round_up(needed.0, size.width.0),
        round_up(needed.1, size.height.0),
    );
    match current {
        Some((width, height)) if width >= needed.0 && height >= needed.1 => {
            let area = u64::from(width) * u64::from(height);
            let wanted_area = u64::from(wanted.0) * u64::from(wanted.1);
            (area > wanted_area * PATH_TEXTURE_SHRINK).then_some(wanted)
        }
        Some((width, height)) => Some((wanted.0.max(width), wanted.1.max(height))),
        None => Some(wanted),
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PodBounds {
    origin: [f32; 2],
    size: [f32; 2],
}

impl From<Bounds<ScaledPixels>> for PodBounds {
    fn from(bounds: Bounds<ScaledPixels>) -> Self {
        Self {
            origin: [bounds.origin.x.0, bounds.origin.y.0],
            size: [bounds.size.width.0, bounds.size.height.0],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SurfaceParams {
    bounds: PodBounds,
    content_mask: PodBounds,
    content_mask_rounded_bounds: PodBounds,
    content_mask_corner_radii: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GammaParams {
    gamma_ratios: [f32; 4],
    grayscale_enhanced_contrast: f32,
    subpixel_enhanced_contrast: f32,
    is_bgr: u32,
    _pad: u32,
}

#[derive(Clone, Debug)]
#[repr(C)]
struct PathSprite {
    bounds: Bounds<ScaledPixels>,
}

#[derive(Clone, Debug)]
#[repr(C)]
struct PathRasterizationVertex {
    xy_position: Point<ScaledPixels>,
    st_position: Point<f32>,
    color: Background,
    bounds: Bounds<ScaledPixels>,
    rounded_bounds: Bounds<ScaledPixels>,
    corner_radii: Corners<ScaledPixels>,
}

pub struct WgpuSurfaceConfig {
    pub size: Size<DevicePixels>,
    pub transparent: bool,
    /// Preferred presentation mode. When `Some`, the renderer will use this
    /// mode if supported by the surface, falling back to `Fifo`.
    /// When `None`, defaults to `Fifo` (VSync).
    ///
    /// Mobile platforms may prefer `Mailbox` (triple-buffering) to avoid
    /// blocking in `get_current_texture()` during lifecycle transitions.
    pub preferred_present_mode: Option<wgpu::PresentMode>,
}

#[derive(Clone)]
struct WgpuPipelines {
    quads: wgpu::RenderPipeline,
    shadows: wgpu::RenderPipeline,
    path_rasterization: wgpu::RenderPipeline,
    paths: wgpu::RenderPipeline,
    underlines: wgpu::RenderPipeline,
    mono_sprites: wgpu::RenderPipeline,
    subpixel_sprites: Option<wgpu::RenderPipeline>,
    poly_sprites: wgpu::RenderPipeline,
    #[allow(dead_code)]
    surfaces: wgpu::RenderPipeline,
    /// SKWIR: images in planes (0123).
    planars: wgpu::RenderPipeline,
}

/// One frame allocation of instance data, ready to bind.
struct InstanceBinding {
    bind_group: wgpu::BindGroup,
    /// Index of the allocation's first instance within the bound data. Always
    /// zero on the storage-buffer path, where the binding offset already
    /// positions the array; on the WebGL texture path the shader indexes the
    /// shared instance texture absolutely, so draws must offset their
    /// instance (or vertex) ranges by this value.
    first_instance: u32,
}

struct InstanceBindings {
    quads: InstanceBinding,
    shadows: InstanceBinding,
    underlines: InstanceBinding,
    monochrome_sprites: InstanceBinding,
    subpixel_sprites: InstanceBinding,
    polychrome_sprites: InstanceBinding,
}

#[derive(Clone)]
pub(crate) struct WgpuBindGroupLayouts {
    globals: wgpu::BindGroupLayout,
    instances: wgpu::BindGroupLayout,
    texture: wgpu::BindGroupLayout,
    surfaces: wgpu::BindGroupLayout,
    planars: wgpu::BindGroupLayout,
}

/// SKWIR: what a renderer's pipelines depend on, beside the device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PipelineKey {
    target_format: wgpu::TextureFormat,
    alpha_mode: wgpu::CompositeAlphaMode,
    path_sample_count: u32,
    dual_source_blending: bool,
    pub(crate) uses_webgl_instance_data: bool,
}

/// SKWIR: one set of pipelines and the bind group layouts they were built
/// against, shared by every renderer on a device drawing to the same kind of
/// target (`WgpuContext::shared_pipelines`). Each window parsed the shaders
/// and built every pipeline again: memory for each window open, and time
/// before each new window's first frame. From Mandara's gpui (Apache-2.0).
#[derive(Clone)]
pub(crate) struct SharedPipelines {
    pub(crate) key: PipelineKey,
    pub(crate) layouts: WgpuBindGroupLayouts,
    pipelines: WgpuPipelines,
}

/// Shared GPU context reference, used to coordinate device recovery across multiple windows.
pub type GpuContext = Rc<RefCell<Option<WgpuContext>>>;

enum InstanceData {
    Storage(wgpu::Buffer),
    // WebGL2 has no storage buffers. A uint texture keeps the records available to both shader
    // stages while preserving integer and floating-point bit patterns exactly.
    Texture {
        texture: wgpu::Texture,
        view: wgpu::TextureView,
        width: u32,
        height: u32,
    },
}

/// GPU resources that must be dropped together during device recovery.
struct WgpuResources {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    pipelines: WgpuPipelines,
    bind_group_layouts: WgpuBindGroupLayouts,
    atlas_sampler: wgpu::Sampler,
    atlas_texture_bind_groups: FxHashMap<AtlasTextureId, CachedTextureBindGroup>,
    globals_buffer: wgpu::Buffer,
    globals_bind_group: wgpu::BindGroup,
    path_globals_bind_group: wgpu::BindGroup,
    instance_data: InstanceData,
    path_intermediate_texture: Option<wgpu::Texture>,
    path_intermediate_view: Option<wgpu::TextureView>,
    path_msaa_texture: Option<wgpu::Texture>,
    path_msaa_view: Option<wgpu::TextureView>,
    meshes: MeshPass,
    /// SKWIR: the planes of images drawn (0123).
    planars: PlanarPass,
}

struct CachedTextureBindGroup {
    texture_generation: u64,
    bind_group: wgpu::BindGroup,
}

impl WgpuResources {
    fn invalidate_intermediate_textures(&mut self) {
        self.path_intermediate_texture = None;
        self.path_intermediate_view = None;
        self.path_msaa_texture = None;
        self.path_msaa_view = None;
    }
}

struct WgpuRendererCore {
    resources: WgpuResources,
    atlas: Arc<WgpuAtlas>,
    path_globals_offset: u64,
    gamma_offset: u64,
    instance_data_capacity: u64,
    max_instance_data_size: u64,
    instance_data_alignment: u64,
    uses_webgl_instance_data: bool,
    rendering_params: RenderingParameters,
    is_bgr: bool,
    dual_source_blending: bool,
    adapter_info: wgpu::AdapterInfo,
    target_format: wgpu::TextureFormat,
    max_texture_size: u32,
}

/// GPU resources of a windowed renderer. A surface is only ever configured against the
/// device that owns `core`, so it cannot outlive it: there is no surface-only state.
enum RendererState {
    /// Frames can be drawn.
    Ready {
        surface: wgpu::Surface<'static>,
        core: WgpuRendererCore,
    },
    /// The native surface is gone (Android `TerminateWindow`, browser context loss) but
    /// the device, pipelines, and atlas remain so `replace_surface` can resume without
    /// re-uploading cached textures.
    Unconfigured { core: WgpuRendererCore },
    /// Released by `destroy`, or dropped for a device recovery that has not succeeded yet.
    Released,
}

/// SKWIR: when a recovery from a lost device is tried. The driver is given
/// a while to settle after the loss, then each failure doubles the wait, up
/// to a cap: a GPU that stays away costs a try every 10 s, and one back after
/// a resume is still taken. Nothing sleeps: the window waits on a timer.
/// From Mandara's gpui (Apache-2.0).
#[derive(Default)]
struct RecoveryPacing {
    failures: u32,
    not_before: Option<std::time::Instant>,
}

impl RecoveryPacing {
    /// How long the driver is given to settle after a loss.
    const SETTLE: std::time::Duration = std::time::Duration::from_millis(350);
    const MAX_DELAY: std::time::Duration = std::time::Duration::from_secs(10);

    /// How long until the next try, `None` once it is due. The first call
    /// after a loss starts the settling.
    fn wait(&mut self, now: std::time::Instant) -> Option<std::time::Duration> {
        match self.not_before {
            None => {
                self.not_before = Some(now + Self::SETTLE);
                Some(Self::SETTLE)
            }
            Some(at) if now < at => Some(at - now),
            Some(_) => None,
        }
    }

    /// A try failed: how long until the next.
    fn failed(&mut self, now: std::time::Instant) -> std::time::Duration {
        self.failures = self.failures.saturating_add(1);
        let delay = Self::SETTLE
            .saturating_mul(1u32 << self.failures.min(8))
            .min(Self::MAX_DELAY);
        self.not_before = Some(now + delay);
        delay
    }
}

/// SKWIR: what a call of [`WgpuRenderer::recover`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recovery {
    /// The renderer draws again.
    Recovered,
    /// Not yet: call `recover` again after this long.
    RetryIn(std::time::Duration),
}

pub struct WgpuRenderer {
    /// Shared GPU context for device recovery coordination (unused on WASM).
    #[allow(dead_code)]
    context: Option<GpuContext>,
    /// Compositor GPU hint for adapter selection (unused on WASM).
    #[allow(dead_code)]
    compositor_gpu: Option<CompositorGpuHint>,
    state: RendererState,
    surface_config: wgpu::SurfaceConfiguration,
    atlas: Arc<WgpuAtlas>,
    transparent_alpha_mode: wgpu::CompositeAlphaMode,
    opaque_alpha_mode: wgpu::CompositeAlphaMode,
    max_texture_size: u32,
    is_bgr: bool,
    failed_frame_count: u32,
    device_errors: Arc<DeviceErrorState>,
    observed_error_generation: u64,
    last_surface_error: Option<String>,
    needs_redraw: bool,
    /// SKWIR: whether its context draws on the CPU, where no GPU could:
    /// kept while a recovery that failed left it `Released`, so the next
    /// try still recovers on the CPU.
    drew_on_the_cpu: bool,
    /// SKWIR: when the next recovery from a lost device is tried.
    recovery: RecoveryPacing,
}

impl WgpuRenderer {
    fn core(&self) -> Option<&WgpuRendererCore> {
        match &self.state {
            RendererState::Ready { core, .. } | RendererState::Unconfigured { core } => Some(core),
            RendererState::Released => None,
        }
    }

    fn core_mut(&mut self) -> Option<&mut WgpuRendererCore> {
        match &mut self.state {
            RendererState::Ready { core, .. } | RendererState::Unconfigured { core } => Some(core),
            RendererState::Released => None,
        }
    }

    /// Creates a new WgpuRenderer from raw window handles.
    ///
    /// The `gpu_context` is a shared reference that coordinates GPU context across
    /// multiple windows. The first window to create a renderer will initialize the
    /// context; subsequent windows will share it.
    ///
    /// # Safety
    /// The caller must ensure that the window handle remains valid for the lifetime
    /// of the returned renderer.
    #[cfg(not(target_family = "wasm"))]
    pub fn new<W>(
        gpu_context: GpuContext,
        window: &W,
        config: WgpuSurfaceConfig,
        compositor_gpu: Option<CompositorGpuHint>,
    ) -> anyhow::Result<Self>
    where
        W: HasWindowHandle + HasDisplayHandle + std::fmt::Debug + Send + Sync + Clone + 'static,
    {
        // Use the existing context's instance if available, otherwise create a new one.
        // The surface must be created with the same instance that will be used for
        // adapter selection, otherwise wgpu will panic.
        let instance = gpu_context
            .borrow()
            .as_ref()
            .map(|ctx| ctx.instance.clone());

        let mut ctx_ref = gpu_context.borrow_mut();
        // Safety: The caller guarantees that the window handle is valid for the
        // lifetime of this renderer. In practice, the RawWindow struct is created
        // from the native window handles and the surface is dropped before the window.
        let (context, surface) = match (ctx_ref.as_mut(), instance) {
            (Some(context), Some(instance)) => {
                let surface = create_surface(&instance, window)
                    .map_err(|e| anyhow::anyhow!("Failed to create surface: {e}"))?;
                context.check_compatible_with_surface(&surface)?;
                (context, surface)
            }
            _ => {
                let (context, surface) = first_context(window, compositor_gpu, false)?;
                (ctx_ref.insert(context), surface)
            }
        };

        let atlas = Arc::new(WgpuAtlas::from_context(context));

        Self::new_internal(
            Some(Rc::clone(&gpu_context)),
            context,
            surface,
            config,
            compositor_gpu,
            atlas,
        )
    }

    #[cfg(target_family = "wasm")]
    pub fn new_from_canvas(
        context: &WgpuContext,
        canvas: &web_sys::HtmlCanvasElement,
        config: WgpuSurfaceConfig,
    ) -> anyhow::Result<Self> {
        let surface = context
            .instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| anyhow::anyhow!("Failed to create surface: {e}"))?;
        Self::new_from_surface(context, surface, config)
    }

    #[cfg(target_family = "wasm")]
    #[allow(clippy::arc_with_non_send_sync)]
    pub fn new_from_surface(
        context: &WgpuContext,
        surface: wgpu::Surface<'static>,
        config: WgpuSurfaceConfig,
    ) -> anyhow::Result<Self> {
        let atlas = Arc::new(WgpuAtlas::from_context(context));
        Self::new_internal(None, context, surface, config, None, atlas)
    }

    fn new_internal(
        gpu_context: Option<GpuContext>,
        context: &WgpuContext,
        surface: wgpu::Surface<'static>,
        config: WgpuSurfaceConfig,
        compositor_gpu: Option<CompositorGpuHint>,
        atlas: Arc<WgpuAtlas>,
    ) -> anyhow::Result<Self> {
        let surface_caps = surface.get_capabilities(&context.adapter);
        let preferred_formats = [
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
        ];
        let surface_format = preferred_formats
            .iter()
            .find(|f| surface_caps.formats.contains(f))
            .copied()
            .or_else(|| {
                surface_caps
                    .formats
                    .iter()
                    .find(|format| !format.has_srgb_suffix())
                    .copied()
            })
            .or_else(|| surface_caps.formats.first().copied())
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Surface reports no supported texture formats for adapter {:?}",
                    context.adapter.get_info().name
                )
            })?;

        let pick_alpha_mode =
            |preferences: &[wgpu::CompositeAlphaMode]| -> anyhow::Result<wgpu::CompositeAlphaMode> {
                preferences
                    .iter()
                    .find(|p| surface_caps.alpha_modes.contains(p))
                    .copied()
                    .or_else(|| surface_caps.alpha_modes.first().copied())
                    .ok_or_else(|| {
                        anyhow::anyhow!(
                            "Surface reports no supported alpha modes for adapter {:?}",
                            context.adapter.get_info().name
                        )
                    })
            };

        let transparent_alpha_mode = pick_alpha_mode(&[
            wgpu::CompositeAlphaMode::PreMultiplied,
            wgpu::CompositeAlphaMode::Inherit,
        ])?;

        let opaque_alpha_mode = pick_alpha_mode(&[
            wgpu::CompositeAlphaMode::Opaque,
            wgpu::CompositeAlphaMode::Inherit,
        ])?;

        let alpha_mode = if config.transparent {
            transparent_alpha_mode
        } else {
            opaque_alpha_mode
        };

        let device = Arc::clone(&context.device);
        let max_texture_size = device.limits().max_texture_dimension_2d;

        let requested_width = config.size.width.0 as u32;
        let requested_height = config.size.height.0 as u32;
        let clamped_width = requested_width.min(max_texture_size);
        let clamped_height = requested_height.min(max_texture_size);

        if clamped_width != requested_width || clamped_height != requested_height {
            warn!(
                "Requested surface size ({}, {}) exceeds maximum texture dimension {}. \
                 Clamping to ({}, {}). Window content may not fill the entire window.",
                requested_width, requested_height, max_texture_size, clamped_width, clamped_height
            );
        }

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: clamped_width.max(1),
            height: clamped_height.max(1),
            present_mode: config
                .preferred_present_mode
                .filter(|mode| surface_caps.present_modes.contains(mode))
                .unwrap_or(wgpu::PresentMode::Fifo),
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: vec![],
        };
        // Configure the surface immediately. The adapter selection process already validated
        // that this adapter can successfully configure this surface.
        surface.configure(&context.device, &surface_config);

        let core = WgpuRendererCore::new(context, atlas.clone(), surface_format, alpha_mode);

        Ok(Self {
            context: gpu_context,
            compositor_gpu,
            state: RendererState::Ready { surface, core },
            surface_config,
            atlas,
            transparent_alpha_mode,
            opaque_alpha_mode,
            max_texture_size,
            is_bgr: false,
            failed_frame_count: 0,
            device_errors: Arc::clone(context.errors()),
            observed_error_generation: 0,
            last_surface_error: None,
            needs_redraw: false,
            drew_on_the_cpu: context.adapter.get_info().device_type == wgpu::DeviceType::Cpu,
            recovery: RecoveryPacing::default(),
        })
    }
}

impl WgpuRendererCore {
    /// SKWIR: the pipelines for drawing to `format` in `alpha_mode`, taken
    /// from what `context` keeps for every renderer on its device where it
    /// is this one's (0116), else built for this renderer alone.
    fn take_pipelines(
        &mut self,
        context: Option<&WgpuContext>,
        format: wgpu::TextureFormat,
        alpha_mode: wgpu::CompositeAlphaMode,
    ) {
        let key = PipelineKey {
            target_format: format,
            alpha_mode,
            path_sample_count: self.rendering_params.path_sample_count,
            dual_source_blending: self.dual_source_blending,
            uses_webgl_instance_data: self.uses_webgl_instance_data,
        };
        let resources = &mut self.resources;
        let build = |device: &wgpu::Device, layouts: &WgpuBindGroupLayouts| {
            WgpuRendererCore::create_pipelines(
                device,
                layouts,
                format,
                alpha_mode,
                key.path_sample_count,
                key.dual_source_blending,
                key.uses_webgl_instance_data,
            )
        };
        // SKWIR: the set the context keeps for the new alpha mode, built
        // against the layouts its sets share (0116), else one of its own.
        // Only a renderer on the context's device asks: one whose device
        // the context replaced since (another window recovered from a lost
        // device, this one not drawn since) would put in its cache
        // pipelines of another device.
        let shared = context.and_then(|context| {
            if !Arc::ptr_eq(&context.device, &resources.device) {
                return None;
            }
            let shared = context.shared_pipelines(key, |layouts| {
                let layouts = layouts.unwrap_or_else(|| resources.bind_group_layouts.clone());
                SharedPipelines {
                    key,
                    pipelines: build(&resources.device, &layouts),
                    layouts,
                }
            });
            let layouts = &resources.bind_group_layouts;
            (shared.layouts.globals == layouts.globals
                && shared.layouts.instances == layouts.instances
                && shared.layouts.texture == layouts.texture
                && shared.layouts.surfaces == layouts.surfaces
                && shared.layouts.planars == layouts.planars)
                .then_some(shared.pipelines)
        });
        resources.pipelines =
            shared.unwrap_or_else(|| build(&resources.device, &resources.bind_group_layouts));
    }

    fn create_bind_group_layouts(
        device: &wgpu::Device,
        uses_webgl_instance_data: bool,
    ) -> WgpuBindGroupLayouts {
        let globals =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("globals_layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(
                                std::mem::size_of::<GlobalParams>() as u64
                            ),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(
                                std::mem::size_of::<GammaParams>() as u64
                            ),
                        },
                        count: None,
                    },
                ],
            });

        let instance_data_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: if uses_webgl_instance_data {
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                }
            } else {
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                }
            },
            count: None,
        };

        let instances = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("instances_layout"),
            entries: &[instance_data_entry],
        });

        let texture = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let surfaces = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("surfaces_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(
                            std::mem::size_of::<SurfaceParams>() as u64
                        ),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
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
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        // SKWIR: as a surface's, its parameters larger (0123).
        let planars = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("planars_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(
                            std::mem::size_of::<PlanarParams>() as u64
                        ),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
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
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        WgpuBindGroupLayouts {
            globals,
            instances,
            texture,
            surfaces,
            planars,
        }
    }

    fn create_instance_texture(
        device: &wgpu::Device,
        requested_capacity: u64,
        max_texture_dimension: u32,
    ) -> (InstanceData, u64) {
        let texel_count = requested_capacity.div_ceil(INSTANCE_TEXTURE_TEXEL_SIZE);
        let width = texel_count.min(u64::from(max_texture_dimension)).max(1) as u32;
        let height = texel_count
            .div_ceil(u64::from(width))
            .min(u64::from(max_texture_dimension))
            .max(1) as u32;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("instance_texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let capacity = u64::from(width) * u64::from(height) * INSTANCE_TEXTURE_TEXEL_SIZE;
        (
            InstanceData::Texture {
                texture,
                view,
                width,
                height,
            },
            capacity,
        )
    }

    fn create_pipelines(
        device: &wgpu::Device,
        layouts: &WgpuBindGroupLayouts,
        surface_format: wgpu::TextureFormat,
        alpha_mode: wgpu::CompositeAlphaMode,
        path_sample_count: u32,
        dual_source_blending: bool,
        uses_webgl_instance_data: bool,
    ) -> WgpuPipelines {
        // Diagnostic guard: verify the device actually has
        // DUAL_SOURCE_BLENDING. We have a crash report (ZED-5G1) where a
        // feature mismatch caused a wgpu-hal abort, but we haven't
        // identified the code path that produces the mismatch. This
        // guard prevents the crash and logs more evidence.
        // Remove this check once:
        // a) We find and fix the root cause, or
        // b) There are no reports of this warning appearing for some time.
        let device_has_feature = device
            .features()
            .contains(wgpu::Features::DUAL_SOURCE_BLENDING);
        if dual_source_blending && !device_has_feature {
            log::error!(
                "BUG: dual_source_blending flag is true but device does not \
                 have DUAL_SOURCE_BLENDING enabled (device features: {:?}). \
                 Falling back to mono text rendering. Please report this at \
                 https://github.com/zed-industries/zed/issues",
                device.features(),
            );
        }
        let dual_source_blending =
            dual_source_blending && device_has_feature && !uses_webgl_instance_data;

        let shader_source = if uses_webgl_instance_data {
            WEBGL_SHADERS
        } else {
            STORAGE_BUFFER_SHADERS
        };
        let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gpui_shaders"),
            source: wgpu::ShaderSource::Wgsl(shader_source.into()),
        });

        let subpixel_shader_module = if dual_source_blending {
            Some(device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("gpui_subpixel_shaders"),
                source: wgpu::ShaderSource::Wgsl(SUBPIXEL_SHADERS.into()),
            }))
        } else {
            None
        };

        let blend_mode = match alpha_mode {
            wgpu::CompositeAlphaMode::PreMultiplied => {
                wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING
            }
            _ => wgpu::BlendState::ALPHA_BLENDING,
        };

        let color_target = wgpu::ColorTargetState {
            format: surface_format,
            blend: Some(blend_mode),
            write_mask: wgpu::ColorWrites::ALL,
        };

        let create_pipeline = |name: &str,
                               vs_entry: &str,
                               fs_entry: &str,
                               globals_layout: &wgpu::BindGroupLayout,
                               data_layout: &wgpu::BindGroupLayout,
                               texture_layout: Option<&wgpu::BindGroupLayout>,
                               topology: wgpu::PrimitiveTopology,
                               color_targets: &[Option<wgpu::ColorTargetState>],
                               sample_count: u32,
                               module: &wgpu::ShaderModule| {
            let mut bind_group_layouts = vec![Some(globals_layout), Some(data_layout)];
            bind_group_layouts.extend(texture_layout.map(Some));
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(&format!("{name}_layout")),
                bind_group_layouts: &bind_group_layouts,
                immediate_size: 0,
            });

            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs_entry),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs_entry),
                    targets: color_targets,
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: wgpu::MultisampleState {
                    count: sample_count,
                    mask: !0,
                    alpha_to_coverage_enabled: false,
                },
                multiview_mask: None,
                cache: None,
            })
        };

        let quads = create_pipeline(
            "quads",
            "vs_quad",
            "fs_quad",
            &layouts.globals,
            &layouts.instances,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            1,
            &shader_module,
        );

        let shadows = create_pipeline(
            "shadows",
            "vs_shadow",
            "fs_shadow",
            &layouts.globals,
            &layouts.instances,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            1,
            &shader_module,
        );

        let path_rasterization = create_pipeline(
            "path_rasterization",
            "vs_path_rasterization",
            "fs_path_rasterization",
            &layouts.globals,
            &layouts.instances,
            None,
            wgpu::PrimitiveTopology::TriangleList,
            &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            path_sample_count,
            &shader_module,
        );

        let paths = create_pipeline(
            "paths",
            "vs_path",
            "fs_path",
            &layouts.globals,
            &layouts.instances,
            Some(&layouts.texture),
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            1,
            &shader_module,
        );

        let underlines = create_pipeline(
            "underlines",
            "vs_underline",
            "fs_underline",
            &layouts.globals,
            &layouts.instances,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            1,
            &shader_module,
        );

        let mono_sprites = create_pipeline(
            "mono_sprites",
            "vs_mono_sprite",
            "fs_mono_sprite",
            &layouts.globals,
            &layouts.instances,
            Some(&layouts.texture),
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            1,
            &shader_module,
        );

        let subpixel_sprites = if let Some(subpixel_module) = &subpixel_shader_module {
            let subpixel_blend = wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Src1,
                    dst_factor: wgpu::BlendFactor::OneMinusSrc1,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
            };

            Some(create_pipeline(
                "subpixel_sprites",
                "vs_subpixel_sprite",
                "fs_subpixel_sprite",
                &layouts.globals,
                &layouts.instances,
                Some(&layouts.texture),
                wgpu::PrimitiveTopology::TriangleStrip,
                &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(subpixel_blend),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
                1,
                subpixel_module,
            ))
        } else {
            None
        };

        let poly_sprites = create_pipeline(
            "poly_sprites",
            "vs_poly_sprite",
            "fs_poly_sprite",
            &layouts.globals,
            &layouts.instances,
            Some(&layouts.texture),
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            1,
            &shader_module,
        );

        let surfaces = create_pipeline(
            "surfaces",
            "vs_surface",
            "fs_surface",
            &layouts.globals,
            &layouts.surfaces,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            1,
            &shader_module,
        );

        let planars = create_pipeline(
            "planars",
            "vs_planar",
            "fs_planar",
            &layouts.globals,
            &layouts.planars,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target)],
            1,
            &shader_module,
        );

        WgpuPipelines {
            quads,
            shadows,
            path_rasterization,
            paths,
            underlines,
            mono_sprites,
            subpixel_sprites,
            poly_sprites,
            surfaces,
            planars,
        }
    }

    fn create_path_intermediate(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("path_intermediate"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        (texture, view)
    }

    fn create_msaa_if_needed(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        sample_count: u32,
    ) -> Option<(wgpu::Texture, wgpu::TextureView)> {
        if sample_count <= 1 {
            return None;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("path_msaa"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Some((texture, view))
    }
}

impl WgpuRenderer {
    /// Records the new drawable size and reconfigures the surface when one is present.
    /// The size is kept even without GPU resources so that recovery restores it.
    pub fn update_drawable_size(&mut self, size: Size<DevicePixels>) {
        let width = size.width.0 as u32;
        let height = size.height.0 as u32;

        if width == self.surface_config.width && height == self.surface_config.height {
            return;
        }

        let clamped_width = width.min(self.max_texture_size);
        let clamped_height = height.min(self.max_texture_size);
        if clamped_width != width || clamped_height != height {
            warn!(
                "Requested surface size ({}, {}) exceeds maximum texture dimension {}. \
                 Clamping to ({}, {}). Window content may not fill the entire window.",
                width, height, self.max_texture_size, clamped_width, clamped_height
            );
        }
        self.surface_config.width = clamped_width.max(1);
        self.surface_config.height = clamped_height.max(1);

        let Some(core) = self.core_mut() else {
            return;
        };
        let resources = &mut core.resources;

        // Wait for any in-flight GPU work to complete before destroying textures
        if let Err(e) = resources.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        }) {
            warn!("Failed to poll device during resize: {e:?}");
        }

        // Destroy old textures before allocating new ones to avoid GPU memory spikes
        if let Some(ref texture) = resources.path_intermediate_texture {
            texture.destroy();
        }
        if let Some(ref texture) = resources.path_msaa_texture {
            texture.destroy();
        }

        // Invalidate intermediate textures - they will be lazily recreated
        // in draw() after we confirm the surface is healthy. This avoids
        // panics when the device/surface is in an invalid state during resize.
        resources.invalidate_intermediate_textures();

        if let RendererState::Ready { surface, core } = &self.state {
            surface.configure(&core.resources.device, &self.surface_config);
        }
    }

    pub fn set_subpixel_layout(&mut self, is_bgr: bool) {
        self.is_bgr = is_bgr;
        if let Some(core) = self.core_mut() {
            core.is_bgr = is_bgr;
        }
    }

    pub fn update_transparency(&mut self, transparent: bool) {
        let new_alpha_mode = if transparent {
            self.transparent_alpha_mode
        } else {
            self.opaque_alpha_mode
        };
        if new_alpha_mode == self.surface_config.alpha_mode {
            return;
        }
        self.surface_config.alpha_mode = new_alpha_mode;
        let format = self.surface_config.format;
        let context = self.context.clone();

        let Some(core) = self.core_mut() else {
            return;
        };
        let context = context.as_ref().map(|context| context.borrow());
        core.take_pipelines(
            context.as_ref().and_then(|c| c.as_ref()),
            format,
            new_alpha_mode,
        );
        drop(context);

        if let RendererState::Ready { surface, core } = &self.state {
            surface.configure(&core.resources.device, &self.surface_config);
        }
    }

    #[allow(dead_code)]
    pub fn viewport_size(&self) -> Size<DevicePixels> {
        Size {
            width: DevicePixels(self.surface_config.width as i32),
            height: DevicePixels(self.surface_config.height as i32),
        }
    }

    pub fn sprite_atlas(&self) -> &Arc<WgpuAtlas> {
        &self.atlas
    }

    pub fn supports_dual_source_blending(&self) -> bool {
        self.core().is_some_and(|core| core.dual_source_blending)
    }

    /// Returns `None` once GPU resources have been released by `destroy` or a pending
    /// device recovery.
    pub fn gpu_specs(&self) -> Option<GpuSpecs> {
        let adapter_info = &self.core()?.adapter_info;
        Some(GpuSpecs {
            is_software_emulated: adapter_info.device_type == wgpu::DeviceType::Cpu,
            device_name: adapter_info.name.clone(),
            driver_name: adapter_info.driver.clone(),
            driver_info: adapter_info.driver_info.clone(),
        })
    }

    pub fn max_texture_size(&self) -> u32 {
        self.max_texture_size
    }

    /// Make `mesh` ready to draw, with its normals when `smooth`
    /// (`PlatformWindow::prepare_mesh`).
    pub fn prepare_mesh(&mut self, mesh: &Arc<gpui::Mesh>, smooth: bool) -> gpui::MeshPreparation {
        match self.core_mut() {
            Some(core) => core.resources.meshes.prepare_mesh(mesh, smooth),
            // Drawn again once the device is found again.
            None => gpui::MeshPreparation::Pending,
        }
    }

    pub fn draw(&mut self, scene: &Scene) -> bool {
        #[cfg(target_family = "wasm")]
        if self.device_lost() {
            if matches!(self.state, RendererState::Ready { .. }) {
                log::error!(
                    "Browser graphics context was lost; rendering has stopped. Reload the page to recover."
                );
                self.unconfigure_surface();
            }
            return false;
        }

        // Bail out early if the surface has been unconfigured (e.g. during
        // Android background/rotation transitions).  Attempting to acquire
        // a texture from an unconfigured surface can block indefinitely on
        // some drivers (Adreno).
        let RendererState::Ready { surface, core } = &mut self.state else {
            return false;
        };

        if let Some(error) = self.last_surface_error.take().or_else(|| {
            self.device_errors
                .observe_error(&mut self.observed_error_generation)
        }) {
            self.failed_frame_count += 1;
            log::error!(
                "GPU error during frame (failure {} of 10): {error}",
                self.failed_frame_count
            );

            // TBD. Does retrying more actually help?
            if self.failed_frame_count > 10 {
                panic!("Too many consecutive GPU errors. Last error: {error}");
            } else if self.failed_frame_count > 5 {
                core.resources.invalidate_intermediate_textures();
                self.atlas.clear();
                self.needs_redraw = true;
                self.failed_frame_count = 0;
                return false;
            }
        } else {
            self.failed_frame_count = 0;
        }

        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                // Textures must be destroyed before the surface can be reconfigured.
                drop(frame);
                surface.configure(&core.resources.device, &self.surface_config);
                return false;
            }
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                surface.configure(&core.resources.device, &self.surface_config);
                return false;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return false;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                self.last_surface_error = Some("Surface texture validation error".to_string());
                return false;
            }
        };

        // The acquired texture is the authority on frame dimensions; the surface
        // configuration is only a request.
        let size = Size {
            width: DevicePixels(frame.texture.width() as i32),
            height: DevicePixels(frame.texture.height() as i32),
        };
        let frame_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let premultiplied_alpha =
            self.surface_config.alpha_mode == wgpu::CompositeAlphaMode::PreMultiplied;
        if let Err(error) = core.render_frame(
            scene,
            &frame_view,
            size,
            premultiplied_alpha,
            wgpu::Color::TRANSPARENT,
        ) {
            log::error!("{error:#}");
            return false;
        }

        core.resources.queue.present(frame);
        true
    }
}

impl WgpuRendererCore {
    fn new(
        context: &WgpuContext,
        atlas: Arc<WgpuAtlas>,
        target_format: wgpu::TextureFormat,
        alpha_mode: wgpu::CompositeAlphaMode,
    ) -> Self {
        let device = Arc::clone(&context.device);
        let queue = Arc::clone(&context.queue);
        let rendering_params = RenderingParameters::new(&context.adapter, target_format);
        let uses_webgl_instance_data = context.uses_webgl_instance_data();
        let dual_source_blending =
            context.supports_dual_source_blending() && !uses_webgl_instance_data;
        let key = PipelineKey {
            target_format,
            alpha_mode,
            path_sample_count: rendering_params.path_sample_count,
            dual_source_blending,
            uses_webgl_instance_data,
        };
        let SharedPipelines {
            layouts: bind_group_layouts,
            pipelines,
            ..
        } = context.shared_pipelines(key, |layouts| {
            let layouts = layouts.unwrap_or_else(|| {
                Self::create_bind_group_layouts(&device, uses_webgl_instance_data)
            });
            let pipelines = Self::create_pipelines(
                &device,
                &layouts,
                target_format,
                alpha_mode,
                rendering_params.path_sample_count,
                dual_source_blending,
                uses_webgl_instance_data,
            );
            SharedPipelines {
                key,
                layouts,
                pipelines,
            }
        });
        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas_sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform_alignment = device.limits().min_uniform_buffer_offset_alignment as u64;
        let globals_size = std::mem::size_of::<GlobalParams>() as u64;
        let gamma_size = std::mem::size_of::<GammaParams>() as u64;
        let path_globals_offset = globals_size.next_multiple_of(uniform_alignment);
        let gamma_offset = (path_globals_offset + globals_size).next_multiple_of(uniform_alignment);
        let globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals_buffer"),
            size: gamma_offset + gamma_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (
            instance_data,
            instance_data_capacity,
            max_instance_data_size,
            instance_data_alignment,
        ) = if uses_webgl_instance_data {
            let max_texture_dimension = device.limits().max_texture_dimension_2d;
            let max_instance_data_size = (u64::from(max_texture_dimension).pow(2)
                * INSTANCE_TEXTURE_TEXEL_SIZE)
                .min(MAX_INSTANCE_BUFFER_SIZE);
            let initial_capacity = (2 * 1024 * 1024).min(max_instance_data_size);
            let (instance_data, capacity) =
                Self::create_instance_texture(&device, initial_capacity, max_texture_dimension);
            (
                instance_data,
                capacity,
                max_instance_data_size,
                INSTANCE_TEXTURE_TEXEL_SIZE,
            )
        } else {
            let max_buffer_size = device
                .limits()
                .max_buffer_size
                .min(device.limits().max_storage_buffer_binding_size)
                .min(MAX_INSTANCE_BUFFER_SIZE);
            let initial_capacity = (2 * 1024 * 1024).min(max_buffer_size);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instance_buffer"),
                size: initial_capacity,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            (
                InstanceData::Storage(buffer),
                initial_capacity,
                max_buffer_size,
                device.limits().min_storage_buffer_offset_alignment as u64,
            )
        };
        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals_bind_group"),
            layout: &bind_group_layouts.globals,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &globals_buffer,
                        offset: 0,
                        size: NonZeroU64::new(globals_size),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &globals_buffer,
                        offset: gamma_offset,
                        size: NonZeroU64::new(gamma_size),
                    }),
                },
            ],
        });
        let path_globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("path_globals_bind_group"),
            layout: &bind_group_layouts.globals,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &globals_buffer,
                        offset: path_globals_offset,
                        size: NonZeroU64::new(globals_size),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &globals_buffer,
                        offset: gamma_offset,
                        size: NonZeroU64::new(gamma_size),
                    }),
                },
            ],
        });
        let max_texture_size = device.limits().max_texture_dimension_2d;

        Self {
            resources: WgpuResources {
                device,
                queue,
                pipelines,
                bind_group_layouts,
                atlas_sampler,
                atlas_texture_bind_groups: FxHashMap::default(),
                globals_buffer,
                globals_bind_group,
                path_globals_bind_group,
                instance_data,
                path_intermediate_texture: None,
                path_intermediate_view: None,
                path_msaa_texture: None,
                path_msaa_view: None,
                meshes: MeshPass::new(
                    Arc::clone(&context.device),
                    target_format,
                    rendering_params.mesh_sample_count,
                ),
                planars: PlanarPass::default(),
            },
            atlas,
            path_globals_offset,
            gamma_offset,
            instance_data_capacity,
            max_instance_data_size,
            instance_data_alignment,
            uses_webgl_instance_data,
            rendering_params,
            is_bgr: false,
            dual_source_blending,
            adapter_info: context.adapter.get_info(),
            target_format,
            max_texture_size,
        }
    }

    fn resources(&self) -> &WgpuResources {
        &self.resources
    }

    fn resources_mut(&mut self) -> &mut WgpuResources {
        &mut self.resources
    }

    /// SKWIR: paths are drawn into an intermediate texture (through a
    /// multisampled one where `path_sample_count` asks), then from it into
    /// the frame. Zed's gpui made both at the frame's size for every window,
    /// 20 bytes a device pixel where most draw no path. They are made for a
    /// frame that draws paths, as large as the box they draw in
    /// ([`path_texture_size`]), and let go of at the first frame without
    /// any: a window draws a frame only when what it shows changes, so none
    /// waits to be let go of (from Mandara's gpui, Apache-2.0).
    fn prepare_path_textures(
        &mut self,
        scene: &Scene,
        size: Size<DevicePixels>,
    ) -> PathTextureRect {
        let Some((origin, needed)) =
            paths_box(scene.paths.iter().map(|path| path.clipped_bounds()), size)
        else {
            // Let go of, never destroyed: the frame before may still be
            // drawing from them, and wgpu frees them once it is done.
            self.resources.invalidate_intermediate_textures();
            return PathTextureRect::UNUSED;
        };
        let current = self
            .resources
            .path_intermediate_texture
            .as_ref()
            .map(|texture| (texture.width(), texture.height()));
        if let Some((width, height)) = path_texture_size(needed, size, current) {
            let format = self.target_format;
            let path_sample_count = self.rendering_params.path_sample_count;
            let resources = &mut self.resources;
            resources.invalidate_intermediate_textures();
            let (texture, view) =
                Self::create_path_intermediate(&resources.device, format, width, height);
            resources.path_intermediate_texture = Some(texture);
            resources.path_intermediate_view = Some(view);
            let (path_msaa_texture, path_msaa_view) = Self::create_msaa_if_needed(
                &resources.device,
                format,
                width,
                height,
                path_sample_count,
            )
            .map(|(texture, view)| (Some(texture), Some(view)))
            .unwrap_or((None, None));
            resources.path_msaa_texture = path_msaa_texture;
            resources.path_msaa_view = path_msaa_view;
        }
        let (width, height) = self
            .resources
            .path_intermediate_texture
            .as_ref()
            .map_or(needed, |texture| (texture.width(), texture.height()));
        PathTextureRect {
            origin: [origin.0 as f32, origin.1 as f32],
            size: [width as f32, height as f32],
        }
    }

    fn render_frame(
        &mut self,
        scene: &Scene,
        target_view: &wgpu::TextureView,
        size: Size<DevicePixels>,
        premultiplied_alpha: bool,
        clear_color: wgpu::Color,
    ) -> Result<wgpu::SubmissionIndex> {
        anyhow::ensure!(
            size.width.0 > 0 && size.height.0 > 0,
            "invalid render target size: {size:?}"
        );
        anyhow::ensure!(
            size.width.0 as u32 <= self.max_texture_size
                && size.height.0 as u32 <= self.max_texture_size,
            "render target size {size:?} exceeds maximum texture dimension {}",
            self.max_texture_size
        );

        self.atlas.before_frame();
        let path_texture = self.prepare_path_textures(scene, size);

        let gamma_params = GammaParams {
            gamma_ratios: self.rendering_params.gamma_ratios,
            grayscale_enhanced_contrast: self.rendering_params.grayscale_enhanced_contrast,
            subpixel_enhanced_contrast: self.rendering_params.subpixel_enhanced_contrast,
            is_bgr: self.is_bgr as u32,
            _pad: 0,
        };
        let globals = GlobalParams {
            viewport_size: [size.width.0 as f32, size.height.0 as f32],
            premultiplied_alpha: premultiplied_alpha as u32,
            pad: 0,
            path_texture_origin: path_texture.origin,
            path_texture_size: path_texture.size,
        };
        // SKWIR: paths are drawn into their texture, their viewport.
        let path_globals = GlobalParams {
            viewport_size: path_texture.size,
            premultiplied_alpha: 0,
            ..globals
        };
        self.resources.queue.write_buffer(
            &self.resources.globals_buffer,
            0,
            bytemuck::bytes_of(&globals),
        );
        self.resources.queue.write_buffer(
            &self.resources.globals_buffer,
            self.path_globals_offset,
            bytemuck::bytes_of(&path_globals),
        );
        self.resources.queue.write_buffer(
            &self.resources.globals_buffer,
            self.gamma_offset,
            bytemuck::bytes_of(&gamma_params),
        );

        self.record_frame(scene, target_view, size, clear_color)
            .inspect_err(|_| {
                // Queue writes are staged before encoding; flush them even if the frame fails.
                self.resources.queue.submit(std::iter::empty());
            })
    }

    fn record_frame(
        &mut self,
        scene: &Scene,
        frame_view: &wgpu::TextureView,
        size: Size<DevicePixels>,
        clear_color: wgpu::Color,
    ) -> Result<wgpu::SubmissionIndex> {
        let mut instance_offset = 0;
        let instance_bindings = self
            .write_instances(scene, &mut instance_offset)
            .with_context(|| {
                format!(
                    "scene too large: {} paths, {} shadows, {} quads, {} underlines, {} monochrome sprites, {} subpixel sprites, {} polychrome sprites",
                    scene.paths.len(),
                    scene.shadows.len(),
                    scene.quads.len(),
                    scene.underlines.len(),
                    scene.monochrome_sprites.len(),
                    scene.subpixel_sprites.len(),
                    scene.polychrome_sprites.len(),
                )
            })?;
        self.prepare_texture_bind_groups(scene);

        let mut encoder =
            self.resources()
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("main_encoder"),
                });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });

            for batch in scene.batches() {
                match batch {
                    PrimitiveBatch::Quads(range) => self.draw_instances(
                        &instance_bindings.quads,
                        &self.resources().pipelines.quads,
                        instance_range(range),
                        &mut pass,
                    ),
                    PrimitiveBatch::Shadows(range) => self.draw_instances(
                        &instance_bindings.shadows,
                        &self.resources().pipelines.shadows,
                        instance_range(range),
                        &mut pass,
                    ),
                    PrimitiveBatch::Paths(range) => {
                        let paths = &scene.paths[range];
                        if paths.is_empty() {
                            continue;
                        }

                        drop(pass);
                        let rasterized = self.draw_paths_to_intermediate(
                            &mut encoder,
                            paths,
                            &mut instance_offset,
                        )?;

                        pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("main_pass_continued"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: frame_view,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Load,
                                    store: wgpu::StoreOp::Store,
                                },
                                depth_slice: None,
                            })],
                            depth_stencil_attachment: None,
                            ..Default::default()
                        });

                        if rasterized {
                            self.draw_paths_from_intermediate(
                                paths,
                                &mut instance_offset,
                                &mut pass,
                            )?;
                        }
                    }
                    PrimitiveBatch::Underlines(range) => self.draw_instances(
                        &instance_bindings.underlines,
                        &self.resources().pipelines.underlines,
                        instance_range(range),
                        &mut pass,
                    ),
                    PrimitiveBatch::MonochromeSprites { texture_id, range } => {
                        self.draw_sprites(
                            &instance_bindings.monochrome_sprites,
                            texture_id,
                            &self.resources().pipelines.mono_sprites,
                            instance_range(range),
                            &mut pass,
                        )?;
                    }
                    PrimitiveBatch::SubpixelSprites { texture_id, range } => {
                        let resources = self.resources();
                        self.draw_sprites(
                            &instance_bindings.subpixel_sprites,
                            texture_id,
                            resources
                                .pipelines
                                .subpixel_sprites
                                .as_ref()
                                .unwrap_or(&resources.pipelines.mono_sprites),
                            instance_range(range),
                            &mut pass,
                        )?;
                    }
                    PrimitiveBatch::PolychromeSprites { texture_id, range } => {
                        self.draw_sprites(
                            &instance_bindings.polychrome_sprites,
                            texture_id,
                            &self.resources().pipelines.poly_sprites,
                            instance_range(range),
                            &mut pass,
                        )?;
                    }
                    // Surfaces are macOS-only for video playback and are not
                    // implemented by the WGPU renderer.
                    PrimitiveBatch::Surfaces(_surfaces) => {}
                    // Each mesh drawn offscreen, then composited where it is.
                    PrimitiveBatch::Meshes(range) => {
                        drop(pass);
                        for paint in &scene.meshes[range] {
                            let resources = &mut self.resources;
                            let Some(prepared) =
                                resources.meshes.prepare(&resources.device, paint, size)
                            else {
                                continue;
                            };
                            resources.meshes.draw(&mut encoder, &prepared);
                            let mut composite =
                                continue_frame(&mut encoder, frame_view, "mesh_composite_pass");
                            resources.meshes.composite(&mut composite, &prepared);
                        }
                        pass = continue_frame(&mut encoder, frame_view, "main_pass_continued");
                    }
                    // SKWIR: each converted to RGB where it is (0123).
                    PrimitiveBatch::Planars(range) => {
                        let resources = &mut self.resources;
                        for paint in &scene.planars[range] {
                            let Some(bind_group) = resources.planars.prepare(
                                &resources.device,
                                &resources.queue,
                                &resources.bind_group_layouts.planars,
                                paint,
                            ) else {
                                continue;
                            };
                            pass.set_pipeline(&resources.pipelines.planars);
                            pass.set_bind_group(0, &resources.globals_bind_group, &[]);
                            pass.set_bind_group(1, &bind_group, &[]);
                            pass.draw(0..4, 0..1);
                        }
                    }
                }
            }
        }
        self.resources.meshes.end_frame();
        self.resources.planars.end_frame();

        let submission = self
            .resources()
            .queue
            .submit(std::iter::once(encoder.finish()));
        Ok(submission)
    }

    fn write_instances(
        &mut self,
        scene: &Scene,
        instance_offset: &mut u64,
    ) -> Result<InstanceBindings> {
        Ok(InstanceBindings {
            quads: self.write_instance_binding(
                "quads_bind_group",
                instance_offset,
                &scene.quads,
            )?,
            shadows: self.write_instance_binding(
                "shadows_bind_group",
                instance_offset,
                &scene.shadows,
            )?,
            underlines: self.write_instance_binding(
                "underlines_bind_group",
                instance_offset,
                &scene.underlines,
            )?,
            monochrome_sprites: self.write_instance_binding(
                "monochrome_sprites_bind_group",
                instance_offset,
                &scene.monochrome_sprites,
            )?,
            subpixel_sprites: self.write_instance_binding(
                "subpixel_sprites_bind_group",
                instance_offset,
                &scene.subpixel_sprites,
            )?,
            polychrome_sprites: self.write_instance_binding(
                "polychrome_sprites_bind_group",
                instance_offset,
                &scene.polychrome_sprites,
            )?,
        })
    }

    fn create_texture_bind_group(
        &self,
        label: &str,
        texture_view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let resources = self.resources();
        resources
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &resources.bind_group_layouts.texture,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(texture_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&resources.atlas_sampler),
                    },
                ],
            })
    }

    fn prepare_texture_bind_groups(&mut self, scene: &Scene) {
        let mut texture_ids = SmallVec::<[AtlasTextureId; 8]>::new();
        for batch in scene.batches() {
            let texture_id = match batch {
                PrimitiveBatch::MonochromeSprites { texture_id, .. }
                | PrimitiveBatch::SubpixelSprites { texture_id, .. }
                | PrimitiveBatch::PolychromeSprites { texture_id, .. } => texture_id,
                _ => continue,
            };
            if !texture_ids.contains(&texture_id) {
                texture_ids.push(texture_id);
            }
        }

        self.resources_mut()
            .atlas_texture_bind_groups
            .retain(|texture_id, _| texture_ids.contains(texture_id));

        for texture_id in texture_ids {
            let Some(texture_info) = self.atlas.get_texture_info(texture_id) else {
                self.resources_mut()
                    .atlas_texture_bind_groups
                    .remove(&texture_id);
                continue;
            };
            let is_current = self
                .resources()
                .atlas_texture_bind_groups
                .get(&texture_id)
                .is_some_and(|cached| cached.texture_generation == texture_info.generation);
            if is_current {
                continue;
            }

            let bind_group =
                self.create_texture_bind_group("atlas_texture_bind_group", &texture_info.view);
            self.resources_mut().atlas_texture_bind_groups.insert(
                texture_id,
                CachedTextureBindGroup {
                    texture_generation: texture_info.generation,
                    bind_group,
                },
            );
        }
    }

    fn draw_instances(
        &self,
        instances: &InstanceBinding,
        pipeline: &wgpu::RenderPipeline,
        range: Range<u32>,
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        if range.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.resources().globals_bind_group, &[]);
        pass.set_bind_group(1, &instances.bind_group, &[]);
        pass.draw(
            0..4,
            instances.first_instance + range.start..instances.first_instance + range.end,
        );
    }

    fn draw_sprites(
        &self,
        sprite_instances: &InstanceBinding,
        texture_id: AtlasTextureId,
        pipeline: &wgpu::RenderPipeline,
        range: Range<u32>,
        pass: &mut wgpu::RenderPass<'_>,
    ) -> Result<()> {
        if range.is_empty() {
            return Ok(());
        }
        let resources = self.resources();
        // The atlas has released this texture; the batch belongs to a stale
        // paint that will be replaced once its view re-renders.
        let Some(texture) = resources.atlas_texture_bind_groups.get(&texture_id) else {
            return Ok(());
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &resources.globals_bind_group, &[]);
        pass.set_bind_group(1, &sprite_instances.bind_group, &[]);
        pass.set_bind_group(2, &texture.bind_group, &[]);
        pass.draw(
            0..4,
            sprite_instances.first_instance + range.start
                ..sprite_instances.first_instance + range.end,
        );
        Ok(())
    }

    unsafe fn instance_bytes<T>(instances: &[T]) -> &[u8] {
        unsafe {
            std::slice::from_raw_parts(
                instances.as_ptr() as *const u8,
                std::mem::size_of_val(instances),
            )
        }
    }

    fn draw_paths_from_intermediate(
        &mut self,
        paths: &[Path<ScaledPixels>],
        instance_offset: &mut u64,
        pass: &mut wgpu::RenderPass<'_>,
    ) -> Result<()> {
        let first_path = &paths[0];
        let sprites: Vec<PathSprite> = if paths.last().map(|p| &p.order) == Some(&first_path.order)
        {
            paths
                .iter()
                .map(|p| PathSprite {
                    bounds: p.clipped_bounds(),
                })
                .collect()
        } else {
            let mut bounds = first_path.clipped_bounds();
            for path in paths.iter().skip(1) {
                bounds = bounds.union(&path.clipped_bounds());
            }
            vec![PathSprite { bounds }]
        };

        let Some(path_intermediate_view) = self.resources().path_intermediate_view.clone() else {
            return Ok(());
        };
        let instances =
            self.write_instance_binding("path_sprites_bind_group", instance_offset, &sprites)?;
        let texture = self.create_texture_bind_group(
            "path_intermediate_texture_bind_group",
            &path_intermediate_view,
        );
        let resources = self.resources();
        pass.set_pipeline(&resources.pipelines.paths);
        pass.set_bind_group(0, &resources.globals_bind_group, &[]);
        pass.set_bind_group(1, &instances.bind_group, &[]);
        pass.set_bind_group(2, &texture, &[]);
        pass.draw(
            0..4,
            instances.first_instance..instances.first_instance + sprites.len() as u32,
        );
        Ok(())
    }

    fn draw_paths_to_intermediate(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        paths: &[Path<ScaledPixels>],
        instance_offset: &mut u64,
    ) -> Result<bool> {
        let mut vertices = Vec::new();
        for path in paths {
            let bounds = path.clipped_bounds();
            vertices.extend(path.vertices.iter().map(|v| PathRasterizationVertex {
                xy_position: v.xy_position,
                st_position: v.st_position,
                color: path.color,
                bounds,
                rounded_bounds: path.content_mask.rounded_bounds,
                corner_radii: path.content_mask.corner_radii,
            }));
        }

        if vertices.is_empty() {
            return Ok(false);
        }

        let vertex_binding = self.write_instance_binding(
            "path_rasterization_bind_group",
            instance_offset,
            &vertices,
        )?;

        let resources = self.resources();
        let Some(path_intermediate_view) = resources.path_intermediate_view.as_ref() else {
            return Ok(false);
        };

        let (target_view, resolve_target) = if let Some(ref msaa_view) = resources.path_msaa_view {
            (msaa_view, Some(path_intermediate_view))
        } else {
            (path_intermediate_view, None)
        };

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("path_rasterization_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });

            pass.set_pipeline(&resources.pipelines.path_rasterization);
            pass.set_bind_group(0, &resources.path_globals_bind_group, &[]);
            pass.set_bind_group(1, &vertex_binding.bind_group, &[]);
            // The path rasterization shader loads records by vertex index
            // rather than instance index, so the allocation's base shifts the
            // vertex range here.
            pass.draw(
                vertex_binding.first_instance
                    ..vertex_binding.first_instance + vertices.len() as u32,
                0..1,
            );
        }

        Ok(true)
    }

    fn write_instance_binding<T>(
        &mut self,
        label: &str,
        instance_offset: &mut u64,
        instances: &[T],
    ) -> Result<InstanceBinding> {
        let data = unsafe { Self::instance_bytes(instances) };
        // wgpu rejects zero-sized bindings, so empty primitive arrays still
        // reserve the 16-byte minimum.
        let size = (data.len() as u64).max(16);
        let stride = (std::mem::size_of::<T>() as u64).max(1);
        let (alignment, allocation_size) = if self.uses_webgl_instance_data {
            // The texture transport has no binding offset: the shader indexes
            // the instance texture absolutely, so each allocation must start on
            // a whole instance (a stride multiple) and a whole texel, and must
            // end on a texel boundary so the zero padding of its final partial
            // texel cannot overlap the next allocation.
            (
                least_common_multiple(self.instance_data_alignment, stride),
                size.next_multiple_of(INSTANCE_TEXTURE_TEXEL_SIZE),
            )
        } else {
            (self.instance_data_alignment.max(1), size)
        };
        let mut offset = (*instance_offset).next_multiple_of(alignment);
        if offset + allocation_size > self.instance_data_capacity {
            self.grow_instance_data(allocation_size)?;
            offset = 0;
        }
        *instance_offset = offset + allocation_size;

        let first_instance = if self.uses_webgl_instance_data {
            u32::try_from(offset / stride).context("instance index exceeds u32 range")?
        } else {
            0
        };

        let resources = self.resources();
        if !data.is_empty() {
            match &resources.instance_data {
                InstanceData::Storage(buffer) => resources.queue.write_buffer(buffer, offset, data),
                InstanceData::Texture { .. } => {
                    Self::write_instance_texture(resources, offset, data)
                }
            }
        }
        let bind_group = resources
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &resources.bind_group_layouts.instances,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: match &resources.instance_data {
                        InstanceData::Storage(buffer) => {
                            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer,
                                offset,
                                size: NonZeroU64::new(size),
                            })
                        }
                        InstanceData::Texture { view, .. } => {
                            wgpu::BindingResource::TextureView(view)
                        }
                    },
                }],
            });
        Ok(InstanceBinding {
            bind_group,
            first_instance,
        })
    }

    fn write_instance_texture(resources: &WgpuResources, offset: u64, data: &[u8]) {
        let InstanceData::Texture {
            texture,
            width,
            height,
            ..
        } = &resources.instance_data
        else {
            return;
        };
        let mut byte_offset = 0usize;
        let mut texel_offset = offset / INSTANCE_TEXTURE_TEXEL_SIZE;
        while byte_offset < data.len() {
            let x = (texel_offset % u64::from(*width)) as u32;
            let y = (texel_offset / u64::from(*width)) as u32;
            if y >= *height {
                // The capacity check in write_instance_binding should make this
                // unreachable. Truncating silently would leave stale bytes in the
                // texture and draw garbage for the remaining instances.
                debug_assert!(
                    false,
                    "instance texture write out of bounds: row {y} >= height {}",
                    *height
                );
                log::error!(
                    "instance texture write out of bounds; dropping {} bytes of instance data",
                    data.len() - byte_offset
                );
                return;
            }
            let available_texels = u64::from(*width - x);
            let remaining_bytes = data.len() - byte_offset;
            let complete_texels = remaining_bytes as u64 / INSTANCE_TEXTURE_TEXEL_SIZE;
            let texels = complete_texels.min(available_texels);
            if texels > 0 {
                let byte_count = (texels * INSTANCE_TEXTURE_TEXEL_SIZE) as usize;
                resources.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x, y, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &data[byte_offset..byte_offset + byte_count],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(byte_count as u32),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: texels as u32,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
                byte_offset += byte_count;
                texel_offset += texels;
                continue;
            }

            let mut final_texel = [0; INSTANCE_TEXTURE_TEXEL_SIZE as usize];
            final_texel[..remaining_bytes].copy_from_slice(&data[byte_offset..]);
            resources.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &final_texel,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(INSTANCE_TEXTURE_TEXEL_SIZE as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
            break;
        }
    }

    fn grow_instance_data(&mut self, required: u64) -> Result<()> {
        let capacity = (self.instance_data_capacity * 2)
            .max(required.next_power_of_two())
            .min(self.max_instance_data_size);
        anyhow::ensure!(
            capacity >= required,
            "instance data needs {required} bytes, above the maximum of {}",
            self.max_instance_data_size
        );
        anyhow::ensure!(
            capacity > self.instance_data_capacity,
            "frame instance data exceeds the {}-byte maximum",
            self.max_instance_data_size
        );
        log::debug!(
            "instance data grown from {} to {capacity}",
            self.instance_data_capacity
        );
        // Bind groups created earlier in the frame keep the previous buffer or
        // texture alive, so allocations written before the grow remain valid;
        // only subsequent writes land in the new allocation.
        let uses_webgl_instance_data = self.uses_webgl_instance_data;
        let resources = self.resources_mut();
        if uses_webgl_instance_data {
            let max_texture_dimension = resources.device.limits().max_texture_dimension_2d;
            let (instance_data, actual_capacity) =
                Self::create_instance_texture(&resources.device, capacity, max_texture_dimension);
            resources.instance_data = instance_data;
            self.instance_data_capacity = actual_capacity;
        } else {
            resources.instance_data =
                InstanceData::Storage(resources.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("instance_buffer"),
                    size: capacity,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            self.instance_data_capacity = capacity;
        }
        Ok(())
    }
}

impl WgpuRenderer {
    /// Mark the surface as unconfigured so rendering is skipped until a new
    /// surface is provided via [`replace_surface`](Self::replace_surface).
    ///
    /// This does **not** drop the renderer — the device, queue, atlas, and
    /// pipelines stay alive.  Use this when the native window is destroyed
    /// (e.g. Android `TerminateWindow`) but you intend to re-create the
    /// surface later without losing cached atlas textures.
    pub fn unconfigure_surface(&mut self) {
        self.state = match std::mem::replace(&mut self.state, RendererState::Released) {
            RendererState::Ready { core, surface } => {
                drop(surface);
                RendererState::Unconfigured { core }
            }
            state @ (RendererState::Unconfigured { .. } | RendererState::Released) => state,
        };
        // Drop intermediate textures since they reference the old surface size.
        if let Some(core) = self.core_mut() {
            core.resources.invalidate_intermediate_textures();
        }
    }

    /// Replace the wgpu surface with a new one (e.g. after Android destroys
    /// and recreates the native window).  Keeps the device, queue, atlas, and
    /// all pipelines intact so cached `AtlasTextureId`s remain valid.
    ///
    /// The `instance` **must** be the same [`wgpu::Instance`] that was used to
    /// create the adapter and device (i.e. from the [`WgpuContext`]).  Using a
    /// different instance will cause a "Device does not exist" panic because
    /// the wgpu device is bound to its originating instance.
    #[cfg(not(target_family = "wasm"))]
    pub fn replace_surface<W: HasWindowHandle + HasDisplayHandle>(
        &mut self,
        window: &W,
        config: WgpuSurfaceConfig,
        instance: &wgpu::Instance,
    ) -> anyhow::Result<()> {
        let surface = create_surface(instance, window)?;

        let width = (config.size.width.0 as u32).max(1);
        let height = (config.size.height.0 as u32).max(1);

        let alpha_mode = if config.transparent {
            self.transparent_alpha_mode
        } else {
            self.opaque_alpha_mode
        };

        self.surface_config.width = width;
        self.surface_config.height = height;
        self.surface_config.alpha_mode = alpha_mode;
        if let Some(mode) = config.preferred_present_mode {
            self.surface_config.present_mode = mode;
        }

        let mut core = match std::mem::replace(&mut self.state, RendererState::Released) {
            RendererState::Ready {
                core,
                surface: old_surface,
            } => {
                drop(old_surface);
                core
            }
            RendererState::Unconfigured { core } => core,
            RendererState::Released => {
                anyhow::bail!("Cannot replace the surface: GPU resources have been released")
            }
        };
        surface.configure(&core.resources.device, &self.surface_config);
        core.resources.invalidate_intermediate_textures();
        self.state = RendererState::Ready { surface, core };

        Ok(())
    }

    pub fn destroy(&mut self) {
        // Release surface-bound GPU resources eagerly so the underlying native
        // window can be destroyed before the renderer itself is dropped.
        self.state = RendererState::Released;
    }

    /// Returns true if the GPU device was lost and recovery is needed.
    pub fn device_lost(&self) -> bool {
        self.device_errors.device_lost()
    }

    /// Returns true if a redraw is needed because GPU state was cleared.
    /// Calling this method clears the flag.
    pub fn needs_redraw(&mut self) -> bool {
        std::mem::take(&mut self.needs_redraw)
    }

    /// Recovers from a lost GPU device by recreating the renderer with a new context.
    ///
    /// Call this after detecting `device_lost()` returns true.
    ///
    /// This method coordinates recovery across multiple windows:
    /// - The first window to call this will recreate the shared context
    /// - Subsequent windows will adopt the already-recovered context
    ///
    /// SKWIR: it never waits. Where a new context is needed, the first call
    /// gives the driver a while to settle and every failure a longer wait
    /// (`RecoveryPacing`): until a try is due, it returns at once with how
    /// long is left, for the caller to call again then (a timer, or the
    /// next frame where frames come anyway). It slept 350 ms on the
    /// window's thread at every try. A window adopting a context another
    /// already recovered is not delayed.
    #[cfg(not(target_family = "wasm"))]
    pub fn recover<W>(&mut self, window: &W) -> Recovery
    where
        W: HasWindowHandle + HasDisplayHandle + std::fmt::Debug + Send + Sync + Clone + 'static,
    {
        let gpu_context = self.context.as_ref().expect("recover requires gpu_context");

        // Check if another window already recovered the context
        let needs_new_context = gpu_context
            .borrow()
            .as_ref()
            .is_none_or(|ctx| ctx.device_lost());

        let now = std::time::Instant::now();
        if needs_new_context && let Some(wait) = self.recovery.wait(now) {
            return Recovery::RetryIn(wait);
        }
        match self.try_recover(window, needs_new_context) {
            Ok(()) => Recovery::Recovered,
            Err(err) => {
                let delay = self.recovery.failed(now);
                log::warn!("GPU recovery failed, trying again in {delay:?}: {err:#}");
                Recovery::RetryIn(delay)
            }
        }
    }

    #[cfg(not(target_family = "wasm"))]
    fn try_recover<W>(&mut self, window: &W, needs_new_context: bool) -> anyhow::Result<()>
    where
        W: HasWindowHandle + HasDisplayHandle + std::fmt::Debug + Send + Sync + Clone + 'static,
    {
        let gpu_context = self.context.as_ref().expect("recover requires gpu_context");

        let surface = if needs_new_context {
            log::warn!("GPU device lost, recreating context...");

            // SKWIR: a context that drew on the CPU, where no GPU could,
            // recovers on the CPU too: rejecting software renderers there
            // fails again at every frame, each try sleeping on the
            // window's thread.
            let drew_on_the_cpu = self.drew_on_the_cpu;

            // Drop old resources to release Arc<Device>/Arc<Queue> and GPU resources
            self.state = RendererState::Released;
            *gpu_context.borrow_mut() = None;

            // Recreate the context, without software renderers where a GPU
            // drew. If this fails the caller tries again after the pacing's
            // wait: the real GPU may need more time to come back (after a
            // resume); the driver already had its time to settle.
            let (new_context, surface) =
                first_context(window, self.compositor_gpu, !drew_on_the_cpu)?;
            *gpu_context.borrow_mut() = Some(new_context);
            surface
        } else {
            let ctx_ref = gpu_context.borrow();
            let instance = &ctx_ref.as_ref().unwrap().instance;
            create_surface(instance, window)?
        };

        let config = WgpuSurfaceConfig {
            size: gpui::Size {
                width: gpui::DevicePixels(self.surface_config.width as i32),
                height: gpui::DevicePixels(self.surface_config.height as i32),
            },
            transparent: self.surface_config.alpha_mode != wgpu::CompositeAlphaMode::Opaque,
            preferred_present_mode: Some(self.surface_config.present_mode),
        };
        let gpu_context = Rc::clone(gpu_context);
        let ctx_ref = gpu_context.borrow();
        let context = ctx_ref.as_ref().expect("context should exist");

        self.state = RendererState::Released;
        self.atlas.handle_device_lost(context);

        let is_bgr = self.is_bgr;
        *self = Self::new_internal(
            Some(gpu_context.clone()),
            context,
            surface,
            config,
            self.compositor_gpu,
            self.atlas.clone(),
        )?;
        self.set_subpixel_layout(is_bgr);

        log::info!("GPU recovery complete");
        Ok(())
    }
}

#[cfg(all(
    not(target_family = "wasm"),
    any(test, feature = "bench-support", feature = "test-support")
))]
struct HeadlessRenderTarget {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

#[cfg(all(
    not(target_family = "wasm"),
    any(test, feature = "bench-support", feature = "test-support")
))]
impl HeadlessRenderTarget {
    fn size(&self) -> Size<DevicePixels> {
        Size {
            width: DevicePixels(self.texture.width() as i32),
            height: DevicePixels(self.texture.height() as i32),
        }
    }
}

#[cfg(all(
    not(target_family = "wasm"),
    any(test, feature = "bench-support", feature = "test-support")
))]
pub struct WgpuHeadlessRenderer {
    context: WgpuContext,
    core: WgpuRendererCore,
    render_target: Option<HeadlessRenderTarget>,
    observed_error_generation: u64,
}

#[cfg(all(
    not(target_family = "wasm"),
    any(test, feature = "bench-support", feature = "test-support")
))]
impl WgpuHeadlessRenderer {
    pub fn new() -> anyhow::Result<Self> {
        let (context, target_format) = WgpuContext::new_headless()?;
        // The device may be shared with earlier renderers; observe only errors raised from
        // here on, including any while this renderer builds its pipelines.
        let observed_error_generation = context.errors().current_generation();
        let atlas = Arc::new(WgpuAtlas::from_context(&context));
        let core = WgpuRendererCore::new(
            &context,
            atlas,
            target_format,
            wgpu::CompositeAlphaMode::Opaque,
        );

        Ok(Self {
            context,
            core,
            render_target: None,
            observed_error_generation,
        })
    }

    fn ensure_render_target(&mut self, size: Size<DevicePixels>) -> anyhow::Result<()> {
        anyhow::ensure!(
            size.width.0 > 0 && size.height.0 > 0,
            "invalid headless render target size: {size:?}"
        );
        anyhow::ensure!(
            size.width.0 as u32 <= self.core.max_texture_size
                && size.height.0 as u32 <= self.core.max_texture_size,
            "headless render target size {size:?} exceeds maximum texture dimension {}",
            self.core.max_texture_size
        );
        if self
            .render_target
            .as_ref()
            .is_some_and(|target| target.size() == size)
        {
            return Ok(());
        }

        let texture = self
            .core
            .resources
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("headless_render_target"),
                size: wgpu::Extent3d {
                    width: size.width.0 as u32,
                    height: size.height.0 as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.core.target_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.render_target = Some(HeadlessRenderTarget { texture, view });
        Ok(())
    }

    fn check_gpu_errors(&mut self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.context.device_lost(),
            "GPU device was lost during headless rendering"
        );
        if let Some(error) = self
            .context
            .errors()
            .observe_error(&mut self.observed_error_generation)
        {
            anyhow::bail!("GPU error during headless rendering: {error}");
        }
        Ok(())
    }

    fn render(&mut self, scene: &Scene, size: Size<DevicePixels>) -> anyhow::Result<()> {
        self.check_gpu_errors()?;
        self.ensure_render_target(size)?;
        let view = self
            .render_target
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Headless render target was not created"))?
            .view
            .clone();
        self.core
            .render_frame(scene, &view, size, false, wgpu::Color::BLACK)?;
        Ok(())
    }

    /// Copies the current render target back to the CPU. Dimensions come from the
    /// target texture itself, so the copy can never disagree with what was rendered.
    fn read_image(&mut self) -> anyhow::Result<image::RgbaImage> {
        let target = self
            .render_target
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Headless render target was not created"))?;
        let width = target.texture.width();
        let height = target.texture.height();
        let bytes_per_row = width
            .checked_mul(4)
            .ok_or_else(|| anyhow::anyhow!("Headless render target row size overflowed"))?;
        let padded_bytes_per_row = bytes_per_row
            .checked_next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            .ok_or_else(|| anyhow::anyhow!("Headless padded row size overflowed"))?;
        let buffer_size = u64::from(padded_bytes_per_row)
            .checked_mul(u64::from(height))
            .ok_or_else(|| anyhow::anyhow!("Headless readback buffer size overflowed"))?;
        anyhow::ensure!(
            buffer_size <= self.core.resources.device.limits().max_buffer_size,
            "Headless readback buffer size {buffer_size} exceeds maximum buffer size {}",
            self.core.resources.device.limits().max_buffer_size
        );
        let readback_buffer = self
            .core
            .resources
            .device
            .create_buffer(&wgpu::BufferDescriptor {
                label: Some("headless_readback_buffer"),
                size: buffer_size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
        let mut encoder =
            self.core
                .resources
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("headless_readback_encoder"),
                });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let submission = self
            .core
            .resources
            .queue
            .submit(std::iter::once(encoder.finish()));
        let (sender, receiver) = std::sync::mpsc::channel();
        readback_buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                if sender.send(result).is_err() {
                    log::error!("Headless readback receiver was dropped before mapping completed");
                }
            });
        self.core
            .resources
            .device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(std::time::Duration::from_secs(30)),
            })
            .map_err(|error| anyhow::anyhow!("Failed to wait for headless rendering: {error}"))?;
        receiver
            .recv_timeout(std::time::Duration::from_secs(30))
            .map_err(|error| anyhow::anyhow!("Failed to receive headless mapping result: {error}"))?
            .map_err(|error| anyhow::anyhow!("Failed to map headless readback buffer: {error}"))?;
        self.check_gpu_errors()?;

        let mapped_data = readback_buffer.slice(..).get_mapped_range()?;
        let pixel_capacity = usize::try_from(u64::from(bytes_per_row) * u64::from(height))
            .map_err(|_| anyhow::anyhow!("Headless image size exceeds addressable memory"))?;
        let mut pixels = Vec::with_capacity(pixel_capacity);
        for row in mapped_data
            .chunks_exact(padded_bytes_per_row as usize)
            .take(height as usize)
        {
            pixels.extend_from_slice(&row[..bytes_per_row as usize]);
        }
        drop(mapped_data);
        readback_buffer.unmap();

        if self.core.target_format == wgpu::TextureFormat::Bgra8Unorm {
            for pixel in pixels.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
        }

        image::RgbaImage::from_raw(width, height, pixels)
            .ok_or_else(|| anyhow::anyhow!("Failed to create image from headless pixel data"))
    }
}

#[cfg(all(
    not(target_family = "wasm"),
    any(test, feature = "bench-support", feature = "test-support")
))]
impl gpui::PlatformHeadlessRenderer for WgpuHeadlessRenderer {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        size: Size<DevicePixels>,
    ) -> anyhow::Result<image::RgbaImage> {
        self.render(scene, size)?;
        self.read_image()
    }

    fn render_scene(&mut self, scene: &Scene, size: Size<DevicePixels>) -> anyhow::Result<()> {
        self.render(scene, size)
    }

    fn sprite_atlas(&self) -> Arc<dyn gpui::PlatformAtlas> {
        self.core.atlas.clone()
    }
}

/// A pass that draws on over what the frame holds.
fn continue_frame<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    frame_view: &wgpu::TextureView,
    label: &str,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: frame_view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        ..Default::default()
    })
}

fn instance_range(range: Range<usize>) -> Range<u32> {
    range.start as u32..range.end as u32
}

#[cfg(not(target_family = "wasm"))]
/// SKWIR: the context for a window's first surface, and that surface: on
/// Vulkan alone where it offers a GPU ([`WgpuContext::vulkan_alone`]), else,
/// or where none of its GPUs can draw to the window, on GL too.
#[cfg(not(target_family = "wasm"))]
fn first_context<W>(
    window: &W,
    compositor_gpu: Option<CompositorGpuHint>,
    reject_software: bool,
) -> anyhow::Result<(WgpuContext, wgpu::Surface<'static>)>
where
    W: HasWindowHandle + HasDisplayHandle + std::fmt::Debug + Send + Sync + Clone + 'static,
{
    let new = |instance: wgpu::Instance, surface: &wgpu::Surface<'_>| {
        if reject_software {
            WgpuContext::new_rejecting_software(instance, surface, compositor_gpu)
        } else {
            WgpuContext::new(instance, surface, compositor_gpu)
        }
    };
    let (vulkan, has_a_gpu) = WgpuContext::vulkan_alone();
    if has_a_gpu {
        let surface = create_surface(&vulkan, window)
            .map_err(|e| anyhow::anyhow!("Failed to create surface: {e}"))?;
        match new(vulkan, &surface) {
            Ok(context) => return Ok((context, surface)),
            Err(error) => {
                log::info!("Vulkan alone cannot draw to the window ({error}); trying GL too")
            }
        }
    }
    let instance = WgpuContext::instance(Some(Box::new(window.clone())));
    let surface = create_surface(&instance, window)
        .map_err(|e| anyhow::anyhow!("Failed to create surface: {e}"))?;
    Ok((new(instance, &surface)?, surface))
}

/// SKWIR: with the window's display, which an instance of Vulkan alone does
/// not carry ([`WgpuContext::vulkan_alone`]).
fn create_surface(
    instance: &wgpu::Instance,
    window: &(impl HasWindowHandle + HasDisplayHandle),
) -> anyhow::Result<wgpu::Surface<'static>> {
    let raw_window_handle = window
        .window_handle()
        .map_err(|e| anyhow::anyhow!("Failed to get window handle: {e}"))?
        .as_raw();
    let raw_display_handle = window
        .display_handle()
        .map_err(|e| anyhow::anyhow!("Failed to get display handle: {e}"))?
        .as_raw();
    unsafe {
        instance
            .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(raw_display_handle),
                raw_window_handle,
            })
            .map_err(|e| anyhow::anyhow!("{e}"))
    }
}

struct RenderingParameters {
    path_sample_count: u32,
    mesh_sample_count: u32,
    gamma_ratios: [f32; 4],
    grayscale_enhanced_contrast: f32,
    subpixel_enhanced_contrast: f32,
}

impl RenderingParameters {
    fn new(adapter: &wgpu::Adapter, surface_format: wgpu::TextureFormat) -> Self {
        use std::env;

        let format_features = adapter.get_texture_format_features(surface_format);
        let path_sample_count = [4, 2, 1]
            .into_iter()
            .find(|&n| format_features.flags.sample_count_supported(n))
            .unwrap_or(1);

        let gamma = env::var("ZED_FONTS_GAMMA")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.8_f32)
            .clamp(1.0, 2.2);
        let gamma_ratios = get_gamma_correction_ratios(gamma);

        let grayscale_enhanced_contrast = env::var("ZED_FONTS_GRAYSCALE_ENHANCED_CONTRAST")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0_f32)
            .max(0.0);

        let subpixel_enhanced_contrast = env::var("ZED_FONTS_SUBPIXEL_ENHANCED_CONTRAST")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.5_f32)
            .max(0.0);

        Self {
            path_sample_count,
            mesh_sample_count: MeshPass::sample_count(adapter, surface_format),
            gamma_ratios,
            grayscale_enhanced_contrast,
            subpixel_enhanced_contrast,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        BorderStyle, ColorSpace, ContentMask, Corners, Edges, Hsla, MonochromeSprite,
        PolychromeSprite, Quad, Shadow, Size, SubpixelSprite, Underline, linear_color_stop,
        linear_gradient,
    };
    #[cfg(target_os = "linux")]
    use gpui::{DevicePixels, PlatformHeadlessRenderer, Scene};

    #[cfg(target_os = "linux")]
    fn device_size(width: i32, height: i32) -> Size<DevicePixels> {
        Size {
            width: DevicePixels(width),
            height: DevicePixels(height),
        }
    }

    #[cfg(target_os = "linux")]
    fn solid_quad(x: f32, y: f32, width: f32, height: f32, color: Hsla) -> Quad {
        let bounds = Bounds {
            origin: Point {
                x: x.into(),
                y: y.into(),
            },
            size: Size {
                width: width.into(),
                height: height.into(),
            },
        };
        Quad {
            order: 0,
            border_style: BorderStyle::Solid,
            bounds,
            content_mask: ContentMask::new(bounds),
            background: color.into(),
            border_color: color,
            corner_radii: Corners::default(),
            border_widths: Edges::default(),
        }
    }

    /// Channels are compared with a small tolerance so the assertions hold across
    /// drivers without pinning exact rasterizer output.
    #[cfg(target_os = "linux")]
    fn assert_pixel(image: &image::RgbaImage, x: u32, y: u32, expected: [u8; 4]) {
        let actual = image.get_pixel(x, y).0;
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(actual, expected)| actual.abs_diff(expected) <= 3),
            "pixel ({x}, {y}) was {actual:?}, expected {expected:?}"
        );
    }

    #[cfg(target_os = "linux")]
    const RED: [u8; 4] = [255, 0, 0, 255];
    #[cfg(target_os = "linux")]
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    #[cfg(target_os = "linux")]
    const BLACK: [u8; 4] = [0, 0, 0, 255];

    /// Renderers on one device drawing to the same kind of target share
    /// their pipelines and layouts; another alpha mode has its own
    /// pipelines, built against the same layouts.
    #[cfg(target_os = "linux")]
    #[test]
    fn renderers_on_a_device_share_their_pipelines() {
        let (context, format) = WgpuContext::new_headless().expect("a headless context");
        let atlas = Arc::new(WgpuAtlas::from_context(&context));
        let core = |alpha_mode| WgpuRendererCore::new(&context, atlas.clone(), format, alpha_mode);
        let first = core(wgpu::CompositeAlphaMode::Opaque);
        let second = core(wgpu::CompositeAlphaMode::Opaque);
        assert_eq!(
            first.resources.pipelines.quads,
            second.resources.pipelines.quads
        );
        assert_eq!(
            first.resources.pipelines.paths,
            second.resources.pipelines.paths
        );
        assert_eq!(
            first.resources.bind_group_layouts.globals,
            second.resources.bind_group_layouts.globals
        );
        let other = core(wgpu::CompositeAlphaMode::PreMultiplied);
        assert_ne!(
            first.resources.pipelines.quads,
            other.resources.pipelines.quads
        );
        // Built against the same layouts, so a window switching its
        // transparency takes the other set and keeps its bind groups.
        assert_eq!(
            first.resources.bind_group_layouts.globals,
            other.resources.bind_group_layouts.globals
        );
        assert_eq!(
            first.resources.bind_group_layouts.instances,
            other.resources.bind_group_layouts.instances
        );
    }

    /// A renderer switching its transparency takes the set its context
    /// keeps for the new mode, and adds it there when none is, only where
    /// the context is of its own device: given a context of another device
    /// (one that replaced its own after a lost device), it builds the set
    /// for itself alone and puts nothing in that context's cache.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_renderer_shares_pipelines_only_on_its_contexts_device() {
        // Two devices of the test's own: `new_headless` shares one with
        // every test of the process.
        let (own, format) = WgpuContext::create_headless().expect("a headless context");
        let (other, _) = WgpuContext::create_headless().expect("another headless context");
        let core = |context: &WgpuContext, alpha_mode| {
            let atlas = Arc::new(WgpuAtlas::from_context(context));
            WgpuRendererCore::new(context, atlas, format, alpha_mode)
        };
        let mut stale = core(&own, wgpu::CompositeAlphaMode::Opaque);
        assert!(other.shared_keys().is_empty());
        stale.take_pipelines(
            Some(&other),
            format,
            wgpu::CompositeAlphaMode::PreMultiplied,
        );
        assert!(
            other.shared_keys().is_empty(),
            "another device's pipelines were put in the context's cache"
        );
        let kept = own.shared_keys().len();
        let mut switched = core(&own, wgpu::CompositeAlphaMode::Opaque);
        switched.take_pipelines(Some(&own), format, wgpu::CompositeAlphaMode::PreMultiplied);
        assert_eq!(own.shared_keys().len(), kept + 1);
        let alike = core(&own, wgpu::CompositeAlphaMode::PreMultiplied);
        assert_eq!(
            switched.resources.pipelines.quads,
            alike.resources.pipelines.quads
        );
    }

    /// A recovery waits for the driver to settle, then each failure doubles
    /// the wait up to the cap, and no try is due before it.
    #[test]
    fn recovery_waits_for_the_driver_then_backs_off_to_a_cap() {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let mut pacing = RecoveryPacing::default();
        assert_eq!(pacing.wait(start), Some(RecoveryPacing::SETTLE));
        assert_eq!(
            pacing.wait(start + Duration::from_millis(100)),
            Some(Duration::from_millis(250))
        );
        assert_eq!(pacing.wait(start + RecoveryPacing::SETTLE), None);
        let mut now = start + RecoveryPacing::SETTLE;
        let mut previous = RecoveryPacing::SETTLE;
        for _ in 0..12 {
            let delay = pacing.failed(now);
            assert!(delay >= previous && delay <= RecoveryPacing::MAX_DELAY);
            assert_eq!(pacing.wait(now), Some(delay));
            assert_eq!(pacing.wait(now + delay), None);
            previous = delay;
            now += delay;
        }
        assert_eq!(previous, RecoveryPacing::MAX_DELAY);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_draws_quads_with_distinct_colors() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let mut scene = Scene::default();
        scene.insert_primitive(solid_quad(0.0, 0.0, 32.0, 32.0, gpui::red()));
        scene.insert_primitive(solid_quad(32.0, 0.0, 32.0, 32.0, gpui::blue()));
        scene.finish();

        let image = renderer.render_scene_to_image(&scene, device_size(64, 32))?;
        assert_eq!(image.dimensions(), (64, 32));
        assert_pixel(&image, 8, 16, RED);
        assert_pixel(&image, 24, 16, RED);
        assert_pixel(&image, 40, 16, BLUE);
        assert_pixel(&image, 56, 16, BLUE);
        Ok(())
    }

    /// A ground painted around a rounded quad (an inset shadow, blur 0, told the quad's
    /// opacity: `Shadow::under`) meets the quad drawn over it without a seam: along the arc,
    /// each pixel is as covered as the two make it. Told nothing, the two let what is behind
    /// through where their edges meet.
    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_paints_around_a_rounded_quad_without_a_seam() -> anyhow::Result<()> {
        let white = Hsla {
            h: 0.,
            s: 0.,
            l: 1.,
            a: 0.5,
        };
        let draw = |under: f32| -> anyhow::Result<image::RgbaImage> {
            let mut renderer = WgpuHeadlessRenderer::new()?;
            let mut scene = Scene::default();
            let mut quad = solid_quad(0.0, 0.0, 32.0, 32.0, white);
            quad.corner_radii = Corners::all(ScaledPixels(12.0));
            scene.insert_primitive(gpui::Shadow {
                order: 0,
                blur_radius: ScaledPixels(0.),
                bounds: quad.bounds,
                corner_radii: quad.corner_radii,
                content_mask: quad.content_mask,
                color: white,
                element_bounds: scaled_bounds(0.0, 0.0, 16.0, 16.0),
                element_corner_radii: Corners::default(),
                inset: 1,
                under,
            });
            scene.insert_primitive(quad);
            scene.finish();
            renderer.render_scene_to_image(&scene, device_size(16, 16))
        };
        let spread = |image: &image::RgbaImage| {
            let values = image.pixels().map(|pixel| i32::from(pixel.0[0]));
            values.clone().max().unwrap_or(0) - values.min().unwrap_or(0)
        };
        assert!(spread(&draw(0.5)?) <= 2, "one even tone along the arc");
        assert!(spread(&draw(0.)?) > 8, "a seam where nothing is told");
        Ok(())
    }

    /// A content mask with rounded corners keeps what is drawn within their arcs, and the rest of
    /// the mask whole; a mask whose radii are all zero changes nothing.
    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_clips_to_a_rounded_content_mask() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let mut scene = Scene::default();
        let mut quad = solid_quad(0.0, 0.0, 32.0, 32.0, gpui::red());
        quad.content_mask.rounded_bounds = quad.bounds;
        quad.content_mask.corner_radii = Corners::all(ScaledPixels(12.0));
        scene.insert_primitive(quad);
        let mut square = solid_quad(32.0, 0.0, 32.0, 32.0, gpui::blue());
        square.content_mask.rounded_bounds = square.bounds;
        scene.insert_primitive(square);
        scene.finish();

        let image = renderer.render_scene_to_image(&scene, device_size(64, 32))?;
        // Outside the arcs, at each corner.
        for (x, y) in [(1, 1), (30, 1), (30, 30), (1, 30)] {
            assert_pixel(&image, x, y, BLACK);
        }
        // Inside them, and along the straight edges between them.
        for (x, y) in [(16, 16), (16, 0), (31, 16), (16, 31), (0, 16), (5, 5)] {
            assert_pixel(&image, x, y, RED);
        }
        // Unrounded: every corner pixel drawn.
        for (x, y) in [(32, 0), (63, 0), (63, 31), (32, 31)] {
            assert_pixel(&image, x, y, BLUE);
        }
        Ok(())
    }

    /// SKWIR: a filled rectangle as a path, masked by the whole frame.
    #[cfg(target_os = "linux")]
    fn rectangle_path(
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: Background,
        frame: Size<DevicePixels>,
    ) -> Path<ScaledPixels> {
        let corner = |x: f32, y: f32| gpui::point(gpui::px(x), gpui::px(y));
        let mut path = Path::new(corner(x, y));
        path.line_to(corner(x + width, y));
        path.line_to(corner(x + width, y + height));
        path.line_to(corner(x, y + height));
        path.color = color;
        path.content_mask.bounds = Bounds {
            origin: corner(0.0, 0.0),
            size: Size {
                width: gpui::px(frame.width.0 as f32),
                height: gpui::px(frame.height.0 as f32),
            },
        };
        path.scale(1.0)
    }

    /// SKWIR: the path textures cover the box the frame's paths draw in, away
    /// from the frame's origin, where they are drawn, their gradients laid
    /// out and their masks rounded as in the frame; a frame without paths
    /// lets go of them.
    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_draws_paths_in_their_box_alone() -> anyhow::Result<()> {
        let size = device_size(400, 300);
        let texture_size = |renderer: &WgpuHeadlessRenderer| {
            renderer
                .core
                .resources
                .path_intermediate_texture
                .as_ref()
                .map(|texture| (texture.width(), texture.height()))
        };
        let mut renderer = WgpuHeadlessRenderer::new()?;

        let mut scene = Scene::default();
        let mut square = rectangle_path(200.0, 150.0, 40.0, 40.0, gpui::red().into(), size);
        square.content_mask.rounded_bounds = square.bounds;
        square.content_mask.corner_radii = Corners::all(ScaledPixels(12.0));
        scene.insert_primitive(square);
        let gradient = linear_gradient(
            90.,
            linear_color_stop(gpui::red(), 0.),
            linear_color_stop(gpui::blue(), 1.),
        );
        scene.insert_primitive(rectangle_path(260.0, 20.0, 100.0, 40.0, gradient, size));
        scene.finish();
        let image = renderer.render_scene_to_image(&scene, size)?;
        // The box from (200, 20) to (360, 190), its sides rounded up.
        assert_eq!(texture_size(&renderer), Some((256, 256)));
        assert_pixel(&image, 220, 170, RED);
        for (x, y) in [(198, 170), (242, 170), (220, 148), (220, 192)] {
            assert_pixel(&image, x, y, BLACK);
        }
        // Outside the mask's arc, at a corner; inside it along an edge.
        assert_pixel(&image, 201, 151, BLACK);
        assert_pixel(&image, 201, 170, RED);
        // The gradient runs across the path's own bounds in the frame.
        let [left_red, _, left_blue, _] = image.get_pixel(262, 40).0;
        let [right_red, _, right_blue, _] = image.get_pixel(357, 40).0;
        assert!(
            left_red > 200 && left_blue < 50,
            "left {left_red} {left_blue}"
        );
        assert!(
            right_blue > 200 && right_red < 50,
            "right {right_red} {right_blue}"
        );

        // A smaller box keeps them; a wider one widens them; one under a
        // quarter of their size makes them again at its size.
        let mut scene = Scene::default();
        scene.insert_primitive(rectangle_path(
            10.0,
            10.0,
            200.0,
            100.0,
            gpui::red().into(),
            size,
        ));
        scene.finish();
        renderer.render_scene(&scene, size)?;
        assert_eq!(texture_size(&renderer), Some((256, 256)));
        let mut scene = Scene::default();
        scene.insert_primitive(rectangle_path(
            10.0,
            10.0,
            300.0,
            40.0,
            gpui::red().into(),
            size,
        ));
        scene.finish();
        renderer.render_scene(&scene, size)?;
        assert_eq!(texture_size(&renderer), Some((384, 256)));
        let mut scene = Scene::default();
        scene.insert_primitive(rectangle_path(
            10.0,
            10.0,
            20.0,
            20.0,
            gpui::red().into(),
            size,
        ));
        scene.finish();
        let image = renderer.render_scene_to_image(&scene, size)?;
        assert_eq!(texture_size(&renderer), Some((128, 128)));
        assert_pixel(&image, 20, 20, RED);

        let mut scene = Scene::default();
        scene.insert_primitive(solid_quad(2.0, 2.0, 4.0, 3.0, gpui::red()));
        scene.finish();
        renderer.render_scene(&scene, size)?;
        assert_eq!(texture_size(&renderer), None);
        Ok(())
    }

    /// SKWIR: the size path textures are made at for a box.
    #[test]
    fn path_textures_fit_the_paths_box() {
        let frame = Size {
            width: DevicePixels(1000),
            height: DevicePixels(700),
        };
        let bounds = |x: f32, y: f32, width: f32, height: f32| Bounds {
            origin: gpui::point(ScaledPixels(x), ScaledPixels(y)),
            size: Size {
                width: ScaledPixels(width),
                height: ScaledPixels(height),
            },
        };
        assert_eq!(paths_box([], frame), None);
        assert_eq!(
            paths_box(
                [
                    bounds(10.5, 20.2, 30.0, 40.0),
                    bounds(100.0, 5.0, 10.0, 10.0)
                ],
                frame
            ),
            Some(((10, 5), (100, 56)))
        );
        // Within the frame, and nothing where they draw outside it.
        assert_eq!(
            paths_box([bounds(-50.0, 650.0, 100.0, 100.0)], frame),
            Some(((0, 650), (50, 50)))
        );
        assert_eq!(paths_box([bounds(1200.0, 10.0, 50.0, 50.0)], frame), None);

        assert_eq!(path_texture_size((100, 56), frame, None), Some((128, 128)));
        // The frame is all they ever cover.
        assert_eq!(
            path_texture_size((990, 690), frame, None),
            Some((1000, 700))
        );
        // Held: kept.
        assert_eq!(path_texture_size((100, 56), frame, Some((256, 128))), None);
        // A side too short grows; the other stays as large as it was.
        assert_eq!(
            path_texture_size((300, 56), frame, Some((256, 512))),
            Some((384, 512))
        );
        // Over four times the box: made again at its size.
        assert_eq!(
            path_texture_size((100, 56), frame, Some((512, 256))),
            Some((128, 128))
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_captures_each_requested_size() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let mut scene = Scene::default();
        scene.insert_primitive(solid_quad(2.0, 2.0, 4.0, 3.0, gpui::red()));
        scene.finish();

        // 13 px rows are 52 bytes, forcing readback to strip copy-row padding.
        let image = renderer.render_scene_to_image(&scene, device_size(13, 7))?;
        assert_eq!(image.dimensions(), (13, 7));
        assert_pixel(&image, 0, 0, BLACK);
        assert_pixel(&image, 3, 3, RED);
        assert_pixel(&image, 12, 6, BLACK);

        let image = renderer.render_scene_to_image(&scene, device_size(17, 9))?;
        assert_eq!(image.dimensions(), (17, 9));
        assert_pixel(&image, 3, 3, RED);
        assert_pixel(&image, 16, 8, BLACK);

        let image = renderer.render_scene_to_image(&Scene::default(), device_size(13, 7))?;
        assert_eq!(image.dimensions(), (13, 7));
        assert!(image.pixels().all(|pixel| pixel.0 == BLACK));
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_reuses_target_for_same_size() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let target_texture = |renderer: &WgpuHeadlessRenderer| {
            renderer
                .render_target
                .as_ref()
                .map(|target| target.texture.clone())
        };

        renderer.render_scene(&Scene::default(), device_size(16, 16))?;
        let first = target_texture(&renderer);
        assert!(first.is_some());

        renderer.render_scene(&Scene::default(), device_size(16, 16))?;
        assert_eq!(target_texture(&renderer), first);

        renderer.render_scene(&Scene::default(), device_size(16, 17))?;
        assert_ne!(target_texture(&renderer), first);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_rejects_invalid_sizes() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let too_large = renderer.core.max_texture_size as i32 + 1;

        for size in [
            device_size(0, 8),
            device_size(8, 0),
            device_size(-1, 8),
            device_size(too_large, 8),
        ] {
            assert!(
                renderer.render_scene(&Scene::default(), size).is_err(),
                "{size:?} should be rejected"
            );
            assert!(
                renderer
                    .render_scene_to_image(&Scene::default(), size)
                    .is_err(),
                "{size:?} should be rejected"
            );
        }

        // Rejection must leave the renderer usable.
        let image = renderer.render_scene_to_image(&Scene::default(), device_size(4, 4))?;
        assert_eq!(image.dimensions(), (4, 4));
        Ok(())
    }

    /// Two squares: one facing the camera at z = 0.5 on the left, the other
    /// turned 45° about y behind it on the right, overlapping in the middle;
    /// the turned one's triangles come last, so only depth keeps it behind.
    #[cfg(target_os = "linux")]
    fn overlapping_squares() -> std::sync::Arc<gpui::Mesh> {
        let facing = [
            [-0.9, -0.5, 0.5],
            [0.3, -0.5, 0.5],
            [0.3, 0.5, 0.5],
            [-0.9, 0.5, 0.5],
        ];
        let turned = [
            [-0.3, -0.5, 0.1],
            [0.6, -0.5, -0.8],
            [0.6, 0.5, -0.8],
            [-0.3, 0.5, 0.1],
        ];
        let positions = facing.into_iter().chain(turned).collect();
        let indices = vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7];
        std::sync::Arc::new(gpui::Mesh::new(positions, indices).unwrap())
    }

    /// Seen straight ahead without perspective: x and y as they are, z from
    /// 1 (near) to -1 (far). Lit from all around by 0.2 and by 0.6 from the
    /// camera, a grey of 0.5.
    #[cfg(target_os = "linux")]
    fn straight_ahead() -> gpui::MeshView {
        gpui::MeshView {
            model_view: [
                [1., 0., 0., 0.],
                [0., 1., 0., 0.],
                [0., 0., 1., 0.],
                [0., 0., 0., 1.],
            ],
            projection: [
                [1., 0., 0., 0.],
                [0., 1., 0., 0.],
                [0., 0., -0.5, 0.],
                [0., 0., 0.5, 1.],
            ],
            perspective: false,
            smooth: false,
            color: [0.5, 0.5, 0.5],
            ambient: 0.2,
            lights: [
                gpui::MeshLight {
                    direction: [0., 0., 1.],
                    strength: 0.6,
                },
                gpui::MeshLight {
                    direction: [1., 0., 0.],
                    strength: 0.,
                },
            ],
        }
    }

    /// `mesh` uploaded, as the window waits for it before painting it.
    #[cfg(target_os = "linux")]
    fn upload(renderer: &mut WgpuHeadlessRenderer, mesh: &std::sync::Arc<gpui::Mesh>) {
        loop {
            match renderer.core.resources.meshes.prepare_mesh(mesh, false) {
                gpui::MeshPreparation::Ready => return,
                gpui::MeshPreparation::Started(uploaded) => {
                    gpui::block_on(uploaded).expect("uploaded");
                }
                gpui::MeshPreparation::Pending | gpui::MeshPreparation::Flat(_) => {
                    std::thread::yield_now();
                }
                gpui::MeshPreparation::Never => panic!("never drawn"),
            }
        }
    }

    #[cfg(target_os = "linux")]
    fn paint_mesh(
        mesh: &std::sync::Arc<gpui::Mesh>,
        bounds: Bounds<ScaledPixels>,
        mask: Bounds<ScaledPixels>,
    ) -> gpui::PaintMesh {
        gpui::PaintMesh {
            order: 0,
            bounds,
            content_mask: ContentMask::new(mask),
            mesh: mesh.clone(),
            view: straight_ahead(),
        }
    }

    #[cfg(target_os = "linux")]
    fn scaled_bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<ScaledPixels> {
        Bounds {
            origin: Point {
                x: ScaledPixels(x),
                y: ScaledPixels(y),
            },
            size: Size {
                width: ScaledPixels(width),
                height: ScaledPixels(height),
            },
        }
    }

    /// The facing square's grey: 0.5 × 0.8 in linear light, as sRGB. The
    /// turned one's: 0.5 × (0.2 + 0.6 cos 45°).
    #[cfg(target_os = "linux")]
    const FACING: [u8; 4] = [170, 170, 170, 255];
    #[cfg(target_os = "linux")]
    const TURNED: [u8; 4] = [152, 152, 152, 255];

    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_draws_a_mesh_lit_and_in_depth() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let mesh = overlapping_squares();
        let all = scaled_bounds(0., 0., 100., 40.);
        // Not uploaded yet: nothing is drawn, and it is not waited for.
        let mut scene = Scene::default();
        scene.insert_primitive(paint_mesh(&mesh, all, all));
        scene.finish();
        let image = renderer.render_scene_to_image(&scene, device_size(100, 40))?;
        assert_pixel(&image, 20, 20, BLACK);
        upload(&mut renderer, &mesh);
        let mut scene = Scene::default();
        scene.insert_primitive(paint_mesh(&mesh, all, all));
        scene.finish();
        let image = renderer.render_scene_to_image(&scene, device_size(100, 40))?;
        // x = -0.6: the facing square alone; 0: both, the facing one nearer;
        // 0.45: the turned one alone; 0.8: neither, the black behind.
        assert_pixel(&image, 20, 20, FACING);
        assert_pixel(&image, 50, 20, FACING);
        assert_pixel(&image, 72, 20, TURNED);
        assert_pixel(&image, 90, 20, BLACK);
        assert_pixel(&image, 50, 3, BLACK);
        assert_eq!(renderer.core.resources.meshes.held(), (1, true));
        // A frame without it lets go of its buffers and the target.
        renderer.render_scene_to_image(&Scene::default(), device_size(100, 40))?;
        assert_eq!(renderer.core.resources.meshes.held(), (0, false));
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_clips_a_mesh_and_keeps_its_order() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let mesh = overlapping_squares();
        upload(&mut renderer, &mesh);
        let bounds = scaled_bounds(10., 0., 100., 40.);
        let whole = {
            let mut scene = Scene::default();
            scene.insert_primitive(paint_mesh(&mesh, bounds, bounds));
            scene.finish();
            renderer.render_scene_to_image(&scene, device_size(120, 40))?
        };
        // Shown only from x = 45 on, and under a quad painted after it.
        let mut scene = Scene::default();
        scene.insert_primitive(paint_mesh(&mesh, bounds, scaled_bounds(45., 0., 75., 40.)));
        scene.insert_primitive(solid_quad(70.0, 0.0, 10.0, 40.0, gpui::red()));
        scene.finish();
        let clipped = renderer.render_scene_to_image(&scene, device_size(120, 40))?;
        assert_pixel(&whole, 30, 20, FACING);
        assert_pixel(&clipped, 30, 20, BLACK);
        assert_pixel(&clipped, 44, 20, BLACK);
        // What is shown is where it is drawn whole, pixel for pixel.
        for x in 45..70 {
            assert_eq!(clipped.get_pixel(x, 20), whole.get_pixel(x, 20), "x = {x}");
        }
        assert_pixel(&clipped, 75, 20, RED);
        assert_pixel(&clipped, 85, 20, TURNED);
        Ok(())
    }

    /// Two interlocked tori, each `2 × major × minor` triangles between
    /// shared positions, within a unit sphere.
    #[cfg(target_os = "linux")]
    fn tori(major: u32, minor: u32) -> std::sync::Arc<gpui::Mesh> {
        let mut positions = Vec::new();
        let mut indices = Vec::new();
        for upright in [false, true] {
            let base = positions.len() as u32;
            for i in 0..major {
                let u = std::f32::consts::TAU * i as f32 / major as f32;
                for j in 0..minor {
                    let v = std::f32::consts::TAU * j as f32 / minor as f32;
                    let r = 0.5 + 0.13 * v.cos();
                    let (x, y, z) = (r * u.cos(), r * u.sin(), 0.13 * v.sin());
                    positions.push(if upright { [x + 0.5, z, y] } else { [x, y, z] });
                }
            }
            for i in 0..major {
                for j in 0..minor {
                    let at = |i: u32, j: u32| base + (i % major) * minor + j % minor;
                    indices.extend([at(i, j), at(i + 1, j), at(i + 1, j + 1)]);
                    indices.extend([at(i, j), at(i + 1, j + 1), at(i, j + 1)]);
                }
            }
        }
        std::sync::Arc::new(gpui::Mesh::new(positions, indices).unwrap())
    }

    /// Not a check: how long the mesh pass takes a frame on the adapter the
    /// headless renderer takes, for tori of 225 600, a million and four
    /// million triangles at 1000 × 800, turning a little each frame, and how
    /// long their upload takes (on the pass's thread).
    ///
    ///     python3 tools/gpui/check.py gpui_wgpu -- -- --ignored mesh_frame_times --nocapture
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore]
    fn mesh_frame_times() -> anyhow::Result<()> {
        use std::time::Instant;
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let info = &renderer.core.adapter_info;
        eprintln!(
            "{} ({:?}), {} samples a pixel",
            info.name, info.backend, renderer.core.rendering_params.mesh_sample_count
        );
        let size = device_size(1000, 800);
        let bounds = scaled_bounds(0., 0., 1000., 800.);
        for (major, minor) in [(300, 188), (625, 400), (1250, 800)] {
            let mesh = tori(major, minor);
            let start = Instant::now();
            upload(&mut renderer, &mesh);
            let uploaded = start.elapsed().as_secs_f64() * 1000.;
            let mut frame = |angle: f32| -> anyhow::Result<f64> {
                let (sin, cos) = angle.sin_cos();
                let mut view = straight_ahead();
                // Turned about the vertical, a little smaller than the view.
                view.model_view = [
                    [cos * 0.8, 0., -sin * 0.8, 0.],
                    [0., 0.8, 0., 0.],
                    [sin * 0.8, 0., cos * 0.8, 0.],
                    [-0.2, 0., 0., 1.],
                ];
                let mut scene = Scene::default();
                scene.insert_primitive(gpui::PaintMesh {
                    view,
                    ..paint_mesh(&mesh, bounds, bounds)
                });
                scene.finish();
                let start = Instant::now();
                renderer.render_scene(&scene, size)?;
                renderer
                    .core
                    .resources
                    .device
                    .poll(wgpu::PollType::wait_indefinitely())?;
                Ok(start.elapsed().as_secs_f64() * 1000.)
            };
            let first = frame(0.)?;
            let mut times: Vec<f64> = (1..=40)
                .map(|i| frame(i as f32 * 0.05))
                .collect::<anyhow::Result<_>>()?;
            times.sort_by(f64::total_cmp);
            eprintln!(
                "{:>9} triangles: uploaded in {uploaded:.0} ms, first frame {first:.1} ms, then median {:.2} ms, slowest {:.2} ms",
                mesh.triangles(),
                times[times.len() / 2],
                times[times.len() - 1]
            );
        }
        Ok(())
    }

    /// Smooth shading: flat while the normals are made, then lit across a
    /// roof's slopes as their ridge's normal says. Lit from the camera and
    /// from the right, the left slope is darker than the right; smoothly,
    /// the ridge is as bright as a face turned to the camera.
    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_shades_smoothly_once_normals_are_made() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let positions = vec![
            [-0.8, -0.6, 0.],
            [0., -0.6, 0.5],
            [0.8, -0.6, 0.],
            [-0.8, 0.6, 0.],
            [0., 0.6, 0.5],
            [0.8, 0.6, 0.],
        ];
        let indices = vec![0, 1, 4, 0, 4, 3, 1, 2, 5, 1, 5, 4];
        let roof = std::sync::Arc::new(gpui::Mesh::new(positions, indices).unwrap());
        upload(&mut renderer, &roof);
        let all = scaled_bounds(0., 0., 100., 40.);
        let mut view = straight_ahead();
        view.lights[1].strength = 0.5;
        view.smooth = true;
        let draw = |renderer: &mut WgpuHeadlessRenderer| {
            let mut scene = Scene::default();
            scene.insert_primitive(gpui::PaintMesh {
                view,
                ..paint_mesh(&roof, all, all)
            });
            scene.finish();
            renderer.render_scene_to_image(&scene, device_size(100, 40))
        };
        // x = -0.75 and -0.05 on the left slope, 0.05 on the right.
        let (outer, ridge, right) = ((12, 20), (47, 20), (53, 20));
        // Asked for smooth, drawn flat while its normals are made.
        let gpui::MeshPreparation::Flat(Some(made)) =
            renderer.core.resources.meshes.prepare_mesh(&roof, true)
        else {
            panic!("drawn flat while the normals are made");
        };
        let flat = draw(&mut renderer)?;
        assert_eq!(
            flat.get_pixel(outer.0, outer.1),
            flat.get_pixel(ridge.0, ridge.1)
        );
        assert!(flat.get_pixel(ridge.0, ridge.1)[0] < flat.get_pixel(right.0, right.1)[0]);
        gpui::block_on(made).expect("normals made");
        assert!(matches!(
            renderer.core.resources.meshes.prepare_mesh(&roof, true),
            gpui::MeshPreparation::Ready
        ));
        let smooth = draw(&mut renderer)?;
        // The outer edge's normal is its slope's; the ridge's points at the
        // camera, lit 0.2 + 0.6: as bright as a face turned to it.
        let lit = |image: &image::RgbaImage, (x, y): (u32, u32)| image.get_pixel(x, y)[0];
        assert!(lit(&smooth, outer).abs_diff(lit(&flat, outer)) <= 6);
        assert!(lit(&smooth, ridge) > lit(&flat, ridge) + 8);
        assert!(lit(&smooth, ridge).abs_diff(lit(&smooth, right)) <= 6);
        Ok(())
    }

    /// A mesh's own colors take the view's: a red square facing the camera,
    /// lit 0.2 + 0.6, is 0.8 of red in linear light.
    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_draws_a_mesh_in_its_colors() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let square = vec![
            [-0.5, -0.5, 0.],
            [0.5, -0.5, 0.],
            [0.5, 0.5, 0.],
            [-0.5, 0.5, 0.],
        ];
        let red = std::sync::Arc::new(
            gpui::Mesh::new(square, vec![0, 1, 2, 0, 2, 3])
                .unwrap()
                .with_colors(vec![[255, 0, 0, 255]; 4])
                .unwrap(),
        );
        upload(&mut renderer, &red);
        let all = scaled_bounds(0., 0., 40., 40.);
        let mut scene = Scene::default();
        scene.insert_primitive(paint_mesh(&red, all, all));
        scene.finish();
        let image = renderer.render_scene_to_image(&scene, device_size(40, 40))?;
        assert_pixel(&image, 20, 20, [231, 0, 0, 255]);
        assert_pixel(&image, 2, 2, BLACK);
        Ok(())
    }

    #[test]
    fn webgl_shader_is_valid_wgsl_without_storage_buffers() {
        assert!(!WEBGL_SHADERS.contains("var<storage"));
        validate_wgsl(WEBGL_SHADERS, naga::valid::Capabilities::empty());
    }

    #[test]
    fn storage_buffer_shader_is_valid_wgsl() {
        validate_wgsl(STORAGE_BUFFER_SHADERS, naga::valid::Capabilities::empty());
    }

    #[test]
    fn subpixel_shader_is_valid_wgsl() {
        validate_wgsl(
            SUBPIXEL_SHADERS,
            naga::valid::Capabilities::DUAL_SOURCE_BLENDING,
        );
    }

    fn validate_wgsl(source: &str, capabilities: naga::valid::Capabilities) {
        let module = naga::front::wgsl::parse_str(source).expect("shader should parse");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), capabilities)
            .validate(&module)
            .expect("shader should validate");
    }

    #[test]
    fn webgl_record_sizes_match_shader_word_strides() {
        assert_eq!(std::mem::size_of::<Quad>(), 48 * 4);
        assert_eq!(std::mem::size_of::<Shadow>(), 36 * 4);
        assert_eq!(std::mem::size_of::<PathRasterizationVertex>(), 34 * 4);
        assert_eq!(std::mem::size_of::<PathSprite>(), 4 * 4);
        assert_eq!(std::mem::size_of::<Underline>(), 24 * 4);
        assert_eq!(std::mem::size_of::<MonochromeSprite>(), 36 * 4);
        assert_eq!(std::mem::size_of::<SubpixelSprite>(), 36 * 4);
        assert_eq!(std::mem::size_of::<PolychromeSprite>(), 32 * 4);
    }

    #[test]
    fn webgl_quad_layout_matches_fixed_decoder() {
        let quad = Quad {
            order: 41,
            border_style: BorderStyle::Dashed,
            bounds: Bounds {
                origin: Point {
                    x: 1.0.into(),
                    y: 2.0.into(),
                },
                size: Size {
                    width: 3.0.into(),
                    height: 4.0.into(),
                },
            },
            content_mask: ContentMask {
                bounds: Bounds {
                    origin: Point {
                        x: 5.0.into(),
                        y: 6.0.into(),
                    },
                    size: Size {
                        width: 7.0.into(),
                        height: 8.0.into(),
                    },
                },
                rounded_bounds: Bounds {
                    origin: Point {
                        x: 34.0.into(),
                        y: 35.0.into(),
                    },
                    size: Size {
                        width: 36.0.into(),
                        height: 37.0.into(),
                    },
                },
                corner_radii: Corners {
                    top_left: 38.0.into(),
                    top_right: 39.0.into(),
                    bottom_right: 40.0.into(),
                    bottom_left: 41.0.into(),
                },
            },
            background: linear_gradient(
                11.0,
                linear_color_stop(
                    Hsla {
                        h: 12.0,
                        s: 13.0,
                        l: 14.0,
                        a: 15.0,
                    },
                    16.0,
                ),
                linear_color_stop(
                    Hsla {
                        h: 17.0,
                        s: 18.0,
                        l: 19.0,
                        a: 20.0,
                    },
                    21.0,
                ),
            )
            .color_space(ColorSpace::Oklab),
            border_color: Hsla {
                h: 22.0,
                s: 23.0,
                l: 24.0,
                a: 25.0,
            },
            corner_radii: Corners {
                top_left: 26.0.into(),
                top_right: 27.0.into(),
                bottom_right: 28.0.into(),
                bottom_left: 29.0.into(),
            },
            border_widths: Edges {
                top: 30.0.into(),
                right: 31.0.into(),
                bottom: 32.0.into(),
                left: 33.0.into(),
            },
        };

        let bytes = unsafe { WgpuRendererCore::instance_bytes(std::slice::from_ref(&quad)) };
        let words: &[u32] = bytemuck::cast_slice(bytes);
        assert_eq!(
            words,
            &[
                41,
                1,
                1.0_f32.to_bits(),
                2.0_f32.to_bits(),
                3.0_f32.to_bits(),
                4.0_f32.to_bits(),
                5.0_f32.to_bits(),
                6.0_f32.to_bits(),
                7.0_f32.to_bits(),
                8.0_f32.to_bits(),
                34.0_f32.to_bits(),
                35.0_f32.to_bits(),
                36.0_f32.to_bits(),
                37.0_f32.to_bits(),
                38.0_f32.to_bits(),
                39.0_f32.to_bits(),
                40.0_f32.to_bits(),
                41.0_f32.to_bits(),
                1,
                1,
                0,
                0,
                0,
                0,
                11.0_f32.to_bits(),
                12.0_f32.to_bits(),
                13.0_f32.to_bits(),
                14.0_f32.to_bits(),
                15.0_f32.to_bits(),
                16.0_f32.to_bits(),
                17.0_f32.to_bits(),
                18.0_f32.to_bits(),
                19.0_f32.to_bits(),
                20.0_f32.to_bits(),
                21.0_f32.to_bits(),
                0,
                22.0_f32.to_bits(),
                23.0_f32.to_bits(),
                24.0_f32.to_bits(),
                25.0_f32.to_bits(),
                26.0_f32.to_bits(),
                27.0_f32.to_bits(),
                28.0_f32.to_bits(),
                29.0_f32.to_bits(),
                30.0_f32.to_bits(),
                31.0_f32.to_bits(),
                32.0_f32.to_bits(),
                33.0_f32.to_bits(),
            ]
        );
    }

    /// SKWIR (0123): a planar image `width` × `height`, its left half red
    /// and its right half blue, as BT.709 says them in limited range.
    #[cfg(target_os = "linux")]
    fn red_then_blue(width: u32, height: u32) -> gpui::PlanarImage {
        let (chroma_width, chroma_height) = (width.div_ceil(2), height.div_ceil(2));
        let luma =
            (0..height).flat_map(|_| (0..width).map(|x| if x < width / 2 { 63 } else { 32 }));
        let chroma = (0..chroma_height).flat_map(|_| {
            (0..chroma_width).flat_map(|x| {
                if x < chroma_width / 2 {
                    [102, 240]
                } else {
                    [240, 118]
                }
            })
        });
        gpui::PlanarImage {
            width,
            height,
            bytes: luma.chain(chroma).collect(),
            matrix: gpui::YuvMatrix::Bt709,
            full_range: false,
        }
    }

    #[cfg(target_os = "linux")]
    fn paint_planar(
        image: &Arc<gpui::RenderImage>,
        bounds: Bounds<ScaledPixels>,
        corner_radius: f32,
    ) -> gpui::PaintPlanar {
        gpui::PaintPlanar {
            order: 0,
            bounds,
            content_mask: ContentMask::new(bounds),
            corner_radii: Corners::all(ScaledPixels(corner_radius)),
            image: Arc::clone(image),
        }
    }

    /// SKWIR (0123): an image in planes is converted to RGB as drawn, by its
    /// matrix and range, scaled to its bounds and rounded at its corners.
    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_draws_an_image_in_planes() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let image = Arc::new(gpui::RenderImage::planar(red_then_blue(32, 16)));
        let mut scene = Scene::default();
        scene.insert_primitive(paint_planar(&image, scaled_bounds(0., 0., 64., 32.), 8.));
        scene.finish();
        let drawn = renderer.render_scene_to_image(&scene, device_size(64, 32))?;
        assert_pixel(&drawn, 12, 16, RED);
        assert_pixel(&drawn, 52, 16, BLUE);
        // Its corners rounded: the black behind shows there.
        assert_pixel(&drawn, 0, 0, BLACK);
        assert_pixel(&drawn, 63, 31, BLACK);

        // Full range, BT.601: the middle of every plane is a middle grey.
        let grey = gpui::PlanarImage {
            width: 2,
            height: 2,
            bytes: vec![128; 6],
            matrix: gpui::YuvMatrix::Bt601,
            full_range: true,
        };
        let image = Arc::new(gpui::RenderImage::planar(grey));
        let mut scene = Scene::default();
        scene.insert_primitive(paint_planar(&image, scaled_bounds(0., 0., 8., 8.), 0.));
        scene.finish();
        let drawn = renderer.render_scene_to_image(&scene, device_size(8, 8))?;
        assert_pixel(&drawn, 4, 4, [128, 128, 128, 255]);
        Ok(())
    }

    /// SKWIR (0123): an image's planes are kept while it is drawn, then a
    /// while for the next image of their size: a film's next frame takes
    /// them. A frame that draws no image in planes lets go of all.
    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_keeps_planes_while_drawn_and_reuses_them() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let size = device_size(16, 16);
        let bounds = scaled_bounds(0., 0., 16., 16.);
        let draw = |renderer: &mut WgpuHeadlessRenderer, images: &[&Arc<gpui::RenderImage>]| {
            let mut scene = Scene::default();
            for image in images {
                scene.insert_primitive(paint_planar(image, bounds, 0.));
            }
            scene.finish();
            renderer.render_scene_to_image(&scene, size).map(|_| ())
        };
        let first = Arc::new(gpui::RenderImage::planar(red_then_blue(16, 16)));
        let second = Arc::new(gpui::RenderImage::planar(red_then_blue(16, 16)));
        let planars = |renderer: &WgpuHeadlessRenderer| {
            let pass = &renderer.core.resources.planars;
            (pass.held(), pass.made())
        };
        draw(&mut renderer, &[&first])?;
        draw(&mut renderer, &[&first])?;
        assert_eq!(planars(&renderer), ((1, 0), 1));
        // The next frame of a film: the first's planes kept free.
        draw(&mut renderer, &[&second])?;
        assert_eq!(planars(&renderer), ((1, 1), 2));
        // A frame drawn between two of the film's (the pointer moved) keeps
        // them free all the same.
        draw(&mut renderer, &[&second])?;
        assert_eq!(planars(&renderer), ((1, 1), 2));
        // The one after takes them: none made.
        let third = Arc::new(gpui::RenderImage::planar(red_then_blue(16, 16)));
        draw(&mut renderer, &[&third])?;
        assert_eq!(planars(&renderer), ((1, 1), 2));
        // The third drawn on: the planes free are let go of after a while.
        renderer
            .core
            .resources
            .planars
            .end_frame_as_at(std::time::Instant::now() + std::time::Duration::from_secs(2));
        assert_eq!(planars(&renderer), ((1, 0), 2));
        // The film gone, the first frame without it lets go of all, those
        // free as well: no later frame may come.
        let fourth = Arc::new(gpui::RenderImage::planar(red_then_blue(16, 16)));
        draw(&mut renderer, &[&fourth])?;
        assert_eq!(planars(&renderer), ((1, 1), 3));
        draw(&mut renderer, &[])?;
        assert_eq!(planars(&renderer), ((0, 0), 3));
        // Planes not whole are not drawn, and nothing is kept for them.
        let mut broken = red_then_blue(16, 16);
        broken.bytes.pop();
        draw(
            &mut renderer,
            &[&Arc::new(gpui::RenderImage::planar(broken))],
        )?;
        assert_eq!(renderer.core.resources.planars.held(), (0, 0));
        Ok(())
    }
}
