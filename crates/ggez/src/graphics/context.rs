use super::{
    canvas_core::UniformStaging,
    gpu::{
        bind_group::{BindGroupCache, BindGroupEntryKey},
        growing::GrowingBufferArena,
        pipeline::PipelineCache,
        text::TextRenderer,
    },
    image::{Image, ImageFormat},
    mesh::{Mesh, Vertex},
    sampler::{Sampler, SamplerCache},
    surface_host::{safe_area_rect, SurfaceHost},
    text::FontData,
    MeshData, Rect, ScreenImage,
};
use crate::{
    conf::{self, Backend, Conf, FullscreenType, WindowMode},
    context::Has,
    error::GameResult,
    filesystem::Filesystem,
    graphics::gpu::{bind_group::BindGroupLayoutBuilder, pipeline::RenderPipelineInfo},
    GameError,
};
use glyph_brush::FontId;
use std::{collections::HashMap, path::Path, sync::Arc};
use winit::{
    dpi::{self, PhysicalPosition},
    event_loop::ActiveEventLoop,
    icon::{Icon, RgbaIcon},
    monitor::Fullscreen,
    window::{Window, WindowAttributes},
};

pub(crate) struct FrameContext {
    /// Records the commands since the last finished canvas (see `finish_recorded_commands`).
    pub cmd: wgpu::CommandEncoder,
    /// The frame's commands finished so far, submitted in order by `end_frame`.
    pub finished_commands: Vec<wgpu::CommandBuffer>,
    pub present: Image,
    pub frame: wgpu::SurfaceTexture,
    pub frame_view: wgpu::TextureView,
}

/// WGPU graphics context objects.
#[derive(Debug)]
#[allow(missing_docs)]
pub struct WgpuContext {
    pub instance: wgpu::Instance,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// A concrete graphics context for WGPU rendering.
#[allow(missing_debug_implementations)]
pub struct GraphicsContext {
    pub(crate) wgpu: Arc<WgpuContext>,

    // Declared before `surface`: fields drop in declaration order, and a frame still in
    // progress (the game stopped by an error in `draw`) holds a texture from the surface;
    // wgpu panics if the surface goes first.
    pub(crate) fcx: Option<FrameContext>,
    /// `None` between `destroy_surface` and `create_surface` (Android drops the native window
    /// while the app is in the background); frames are skipped then.
    pub(crate) surface: Option<wgpu::Surface<'static>>,
    /// The winit window or the host app's view this context draws into.
    pub(crate) host: SurfaceHost,
    pub(crate) surface_config: wgpu::SurfaceConfiguration,

    pub(crate) bind_group_cache: BindGroupCache,
    pub(crate) pipeline_cache: PipelineCache,
    pub(crate) sampler_cache: SamplerCache,

    pub(crate) window_mode: WindowMode,
    pub(crate) frame: Option<ScreenImage>,
    pub(crate) frame_msaa: Option<ScreenImage>,
    pub(crate) frame_image: Option<Image>,
    pub(crate) frame_msaa_image: Option<Image>,

    pub(crate) text: TextRenderer,
    pub(crate) fonts: HashMap<String, FontId>,
    pub(crate) uniform_arena: GrowingBufferArena,
    /// Per-draw uniforms of plain (not instanced, not text) draws, one array per canvas that
    /// the default shaders index with the draw's instance index (see `RenderPassCore`).
    pub(crate) draw_storage_arena: GrowingBufferArena,
    /// Scratch memory for canvases' uniform uploads, reused every frame.
    pub(crate) uniform_staging: UniformStaging,

    pub(crate) draw_shader: wgpu::ShaderModule,

    #[cfg(feature = "3d")]
    pub(crate) draw_shader_3d: wgpu::ShaderModule,
    #[cfg(feature = "3d")]
    pub(crate) instance_shader_3d: wgpu::ShaderModule,
    #[cfg(feature = "3d")]
    pub(crate) instance_unordered_shader_3d: wgpu::ShaderModule,

    pub(crate) instance_shader: wgpu::ShaderModule,
    pub(crate) instance_unordered_shader: wgpu::ShaderModule,
    pub(crate) text_shader: wgpu::ShaderModule,
    pub(crate) copy_shader: wgpu::ShaderModule,
    pub(crate) rect_mesh: Mesh,
    pub(crate) white_image: Image,
    pub(crate) instance_bind_layout: wgpu::BindGroupLayout,

    pub(crate) fs: Filesystem,

    bind_group: Option<([BindGroupEntryKey; 2], wgpu::BindGroup)>,

    /// Set when a host app reports a new size during a frame; applied by the next `begin_frame`,
    /// because the surface can't be reconfigured while a frame holds one of its textures.
    external_resize_pending: bool,

    /// Counts `begin_frame` calls. Instance arrays use it to tell whether their GPU buffers may
    /// already be used by a draw recorded earlier in the same frame.
    pub(crate) frame_number: u64,

    /// The depth image `Canvas3d`s draw with, reused while the target's size and sample count
    /// stay the same instead of creating one per canvas (every frame). Sharing it is safe: each
    /// 3D pass clears it when it begins, and passes run one after another. A `Mutex` because
    /// canvases are created through `&GraphicsContext`.
    #[cfg(feature = "3d")]
    depth_image: std::sync::Mutex<Option<Image>>,

    /// The first GPU validation error since it was last taken, recorded by the device's
    /// uncaptured-error handler instead of panicking (wgpu's default). Returned as an error by
    /// `Canvas::finish` and `Canvas3d::finish` (for their own commands), by `step_frame` before
    /// `draw` (errors from `setup` or `update`) and by `end_frame`. Natively the handler runs
    /// during the call that failed; in browsers errors arrive asynchronously, so they're
    /// returned by a later call. Shared with the handler, which wgpu requires to be
    /// `Send + Sync`.
    gpu_error: Arc<std::sync::Mutex<Option<String>>>,
}

impl GraphicsContext {
    /// Returns the GPU validation error recorded since the last call, if any, as a
    /// `RenderError` (see `gpu_error`).
    pub(crate) fn take_gpu_error(&self) -> GameResult {
        let recorded = self
            .gpu_error
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
        match recorded {
            Some(message) => Err(GameError::RenderError(message)),
            None => Ok(()),
        }
    }

    /// Finishes the commands recorded so far this frame (a canvas's render pass) into a
    /// command buffer and starts a new encoder. wgpu checks most draw commands only when an
    /// encoder is finished, so this makes errors show up at the canvas that caused them. A
    /// buffer with errors is dropped instead of submitted, so the rest of the frame still draws.
    ///
    /// # Errors
    ///
    /// `RenderError` with the GPU validation error, if any was recorded.
    pub(crate) fn finish_recorded_commands(&mut self) -> GameResult {
        let Some(fcx) = self.fcx.as_mut() else {
            return self.take_gpu_error();
        };
        let next_encoder = self
            .wgpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let commands = std::mem::replace(&mut fcx.cmd, next_encoder).finish();
        // Natively the handler has run by now; in browsers errors arrive later (see `gpu_error`).
        if let Err(error) = self.take_gpu_error() {
            // A failed pipeline would stay cached as an invalid handle, and later frames would
            // only report "pipeline is invalid" instead of the cause.
            self.pipeline_cache.clear_pipelines();
            return Err(error);
        }
        if let Some(fcx) = self.fcx.as_mut() {
            fcx.finished_commands.push(commands);
        }
        Ok(())
    }

    /// A depth image for a `width` by `height` target with `samples` samples (see `depth_image`).
    #[cfg(feature = "3d")]
    pub(crate) fn depth_image(&self, width: u32, height: u32, samples: u32) -> Image {
        // A panic while holding the lock can't leave the slot half-written, so a poisoned lock
        // is still safe to use.
        let mut cached = self
            .depth_image
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match &*cached {
            Some(image)
                if image.width() == width
                    && image.height() == height
                    && image.samples() == samples =>
            {
                image.clone()
            }
            _ => {
                let image = Image::new_depth_canvas_image(self, width, height, samples);
                *cached = Some(image.clone());
                image
            }
        }
    }

    /// Creates the graphics context for `host`: a window made with
    /// [`create_window`](Self::create_window) (an `Arc<dyn Window>` converts), or another app's
    /// view ([`ExternalSurface`](super::ExternalSurface)).
    ///
    /// It's async because browsers only hand out the GPU asynchronously. Natively the future
    /// finishes right away; `event::run` and `ContextBuilder::build` wait for it with
    /// `pollster::block_on`.
    pub async fn new(
        host: impl Into<SurfaceHost>,
        conf: &Conf,
        filesystem: &Filesystem,
    ) -> GameResult<Self> {
        let host = host.into();
        let new_instance = |backends| {
            wgpu::Instance::new(wgpu::InstanceDescriptor {
                backends,
                ..wgpu::InstanceDescriptor::new_without_display_handle()
            })
        };

        if conf.backend == Backend::All {
            match Self::new_from_instance(
                new_instance(wgpu::Backends::PRIMARY),
                host.clone(),
                conf,
                filesystem,
            )
            .await
            {
                Ok(o) => Ok(o),
                Err(GameError::GraphicsInitializationError) => {
                    println!(
                        "Failed to initialize graphics, trying secondary backends.. Please mention this if you encounter any bugs!"
                    );
                    warn!(
                        "Failed to initialize graphics, trying secondary backends.. Please mention this if you encounter any bugs!"
                    );

                    Self::new_from_instance(
                        new_instance(wgpu::Backends::SECONDARY),
                        host,
                        conf,
                        filesystem,
                    )
                    .await
                }
                Err(e) => Err(e),
            }
        } else {
            let instance = new_instance(match conf.backend {
                Backend::All => unreachable!(),
                Backend::OnlyPrimary => wgpu::Backends::PRIMARY,
                Backend::Vulkan => wgpu::Backends::VULKAN,
                Backend::Metal => wgpu::Backends::METAL,
                Backend::Dx12 => wgpu::Backends::DX12,
                Backend::Gl => wgpu::Backends::GL,
                Backend::BrowserWebGpu => wgpu::Backends::BROWSER_WEBGPU,
            });

            Self::new_from_instance(instance, host, conf, filesystem).await
        }
    }

    /// Creates the game's window from `conf`. winit only allows creating windows while its
    /// event loop runs, so this is called from `ApplicationHandler::can_create_surfaces`
    /// (`event::run` does that for you); [`new`](Self::new) then sets up the GPU for it.
    pub fn create_window(
        game_id: &str,
        event_loop: &dyn ActiveEventLoop,
        conf: &Conf,
        filesystem: &Filesystem,
    ) -> GameResult<Arc<dyn Window>> {
        let mut window_builder = WindowAttributes::default()
            .with_title(conf.window_setup.title.clone())
            .with_surface_size(conf.window_mode.actual_size()?)
            .with_resizable(conf.window_mode.resizable)
            .with_visible(conf.window_mode.visible)
            .with_transparent(conf.window_mode.transparent);

        #[cfg(any(
            target_os = "linux",
            target_os = "dragonfly",
            target_os = "freebsd",
            target_os = "netbsd",
            target_os = "openbsd"
        ))]
        {
            // winit 0.31 takes one platform attribute object, so pick the backend that's
            // actually running (a Linux build supports both).
            use winit::platform::{
                wayland::{ActiveEventLoopExtWayland, WindowAttributesWayland},
                x11::{ActiveEventLoopExtX11, WindowAttributesX11},
            };
            if event_loop.is_x11() {
                window_builder = window_builder.with_platform_attributes(Box::new(
                    WindowAttributesX11::default().with_name(game_id, game_id),
                ));
            } else if event_loop.is_wayland() {
                window_builder = window_builder.with_platform_attributes(Box::new(
                    WindowAttributesWayland::default().with_name(game_id, game_id),
                ));
            }
        }
        // Only the Linux window attributes above use the game id.
        let _ = game_id;

        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::WindowAttributesWindows;
            window_builder = window_builder.with_platform_attributes(Box::new(
                WindowAttributesWindows::default()
                    .with_drag_and_drop(false)
                    .with_clip_children(false),
            ));
        }

        window_builder = if !conf.window_setup.icon.is_empty() {
            let icon = load_icon(conf.window_setup.icon.as_ref(), filesystem)?;
            window_builder.with_window_icon(Some(icon))
        } else {
            window_builder
        };

        Ok(Arc::from(event_loop.create_window(window_builder)?))
    }

    fn bind_group(
        &mut self,
        view: wgpu::TextureView,
        sampler: wgpu::Sampler,
    ) -> (wgpu::BindGroup, wgpu::BindGroupLayout) {
        let key = [
            BindGroupEntryKey::Image(view.clone()),
            BindGroupEntryKey::Sampler(sampler.clone()),
        ];
        let layout = BindGroupLayoutBuilder::new()
            .image(wgpu::ShaderStages::FRAGMENT)
            .sampler(wgpu::ShaderStages::FRAGMENT)
            .create(&self.wgpu.device, &mut self.bind_group_cache);

        let bind_group = match &self.bind_group {
            Some((old_key, bind_group)) if old_key == &key => bind_group.clone(),
            _ => {
                let bind_group = self
                    .wgpu
                    .device
                    .create_bind_group(&wgpu::BindGroupDescriptor {
                        label: None,
                        layout: &layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(&view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::Sampler(&sampler),
                            },
                        ],
                    });
                self.bind_group = Some((key, bind_group.clone()));
                bind_group
            }
        };

        (bind_group, layout)
    }

    async fn new_from_instance(
        instance: wgpu::Instance,
        host: SurfaceHost,
        conf: &Conf,
        filesystem: &Filesystem,
    ) -> GameResult<Self> {
        let surface = host.create_wgpu_surface(&instance)?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
                apply_limit_buckets: false,
            })
            .await
            .or(Err(GameError::GraphicsInitializationError))?;

        // One instance is 96 bytes, and we allow 1 million of them, for a total of 96MB (default being 128MB).
        const MAX_INSTANCES: u64 = 1_000_000;
        const INSTANCE_BUFFER_SIZE: u64 = 96 * MAX_INSTANCES;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_limits: wgpu::Limits {
                    // 1st: DrawParams
                    // 2nd: Texture + Sampler
                    // 3rd: InstanceArray
                    // 4th: ShaderParams
                    max_bind_groups: 4,
                    // InstanceArray uses 2 storage buffers.
                    max_storage_buffers_per_shader_stage: 2,
                    max_storage_buffer_binding_size: INSTANCE_BUFFER_SIZE,
                    max_texture_dimension_1d: 8192,
                    max_texture_dimension_2d: 8192,
                    ..wgpu::Limits::downlevel_webgl2_defaults()
                },
                ..wgpu::DeviceDescriptor::default()
            })
            .await?;

        // Errors outside an error scope (a shader that doesn't fit its pipeline, shader params
        // that don't match the shader, ...) are recorded instead of panicking, so a game or
        // script gets them as a `GameError`.
        let gpu_error: Arc<std::sync::Mutex<Option<String>>> = Arc::default();
        let recorded_error = Arc::clone(&gpu_error);
        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            // Keep the first: later ones usually follow from it (an invalid pipeline makes the
            // frame's commands invalid too).
            let mut recorded = recorded_error
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if recorded.is_none() {
                *recorded = Some(error.to_string());
            }
        }));

        // In browsers wgpu's types aren't `Send`/`Sync` (WebGPU objects belong to the page's one
        // thread). The `Arc` is still correct there; it's only never shared across threads.
        #[cfg_attr(
            all(target_arch = "wasm32", target_os = "unknown"),
            allow(clippy::arc_with_non_send_sync)
        )]
        let wgpu = Arc::new(WgpuContext {
            instance,
            device,
            queue,
        });

        let capabilities = surface.get_capabilities(&adapter);

        let size = host.surface_size();
        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: capabilities.formats[0],
            // wgpu rejects a 0x0 surface; a host app's view often is one before its first layout.
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: if conf.window_setup.vsync {
                wgpu::PresentMode::AutoVsync
            } else {
                wgpu::PresentMode::AutoNoVsync
            },
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: vec![],
            color_space: wgpu::SurfaceColorSpace::Auto,
        };

        surface.configure(&wgpu.device, &surface_config);
        let surface = Some(surface);

        let mut bind_group_cache = BindGroupCache::new();
        let pipeline_cache = PipelineCache::new();
        let sampler_cache = SamplerCache::new();

        let image_bind_layout = BindGroupLayoutBuilder::new()
            .image(wgpu::ShaderStages::FRAGMENT)
            .create(&wgpu.device, &mut bind_group_cache);

        let text = TextRenderer::new(&wgpu.device, image_bind_layout);

        let uniform_arena = GrowingBufferArena::new(
            &wgpu.device,
            u64::from(wgpu.device.limits().min_uniform_buffer_offset_alignment),
            wgpu::BufferDescriptor {
                label: None,
                size: 4096 * wgpu.device.limits().min_uniform_buffer_offset_alignment as u64, // Set to min buffer alignment so we can upload all uniform data at once
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );

        let draw_storage_arena = GrowingBufferArena::new(
            &wgpu.device,
            u64::from(wgpu.device.limits().min_storage_buffer_offset_alignment),
            wgpu::BufferDescriptor {
                label: None,
                // About 10,000 2D draws; bigger canvases get a buffer of their own size.
                size: 1 << 20,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );

        let load_shader = |source: &str| {
            wgpu.device
                .create_shader_module(wgpu::ShaderModuleDescriptor {
                    label: None,
                    source: wgpu::ShaderSource::Wgsl(source.into()),
                })
        };

        let draw_shader = load_shader(include_str!("shader/draw.wgsl"));

        #[cfg(feature = "3d")]
        let draw_shader_3d = load_shader(include_str!("shader/draw3d.wgsl"));
        #[cfg(feature = "3d")]
        let instance_shader_3d = load_shader(include_str!("shader/instance3d.wgsl"));
        #[cfg(feature = "3d")]
        let instance_unordered_shader_3d =
            load_shader(include_str!("shader/instance_unordered3d.wgsl"));

        let instance_shader = load_shader(include_str!("shader/instance.wgsl"));
        let instance_unordered_shader = load_shader(include_str!("shader/instance_unordered.wgsl"));
        let text_shader = load_shader(include_str!("shader/text.wgsl"));
        let copy_shader = load_shader(include_str!("shader/copy.wgsl"));

        let rect_mesh = Mesh::from_data_wgpu(
            &wgpu,
            MeshData {
                vertices: &[
                    Vertex {
                        position: [0., 0.],
                        uv: [0., 0.],
                        color: [1.; 4],
                    },
                    Vertex {
                        position: [1., 0.],
                        uv: [1., 0.],
                        color: [1.; 4],
                    },
                    Vertex {
                        position: [0., 1.],
                        uv: [0., 1.],
                        color: [1.; 4],
                    },
                    Vertex {
                        position: [1., 1.],
                        uv: [1., 1.],
                        color: [1.; 4],
                    },
                ],
                indices: &[0, 2, 1, 2, 3, 1],
            },
        );

        let instance_bind_layout = BindGroupLayoutBuilder::new()
            .buffer(
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Storage { read_only: true },
                false,
            )
            .buffer(
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Storage { read_only: true },
                false,
            )
            .create(&wgpu.device, &mut bind_group_cache);

        let white_image =
            Image::from_pixels_wgpu(&wgpu, &[255, 255, 255, 255], ImageFormat::Rgba8Unorm, 1, 1);

        let mut this = GraphicsContext {
            wgpu,

            surface,
            host,
            surface_config,

            bind_group_cache,
            pipeline_cache,
            sampler_cache,

            window_mode: conf.window_mode,
            frame: None,
            frame_msaa: None,
            frame_image: None,
            frame_msaa_image: None,

            fcx: None,
            text,
            fonts: HashMap::new(),
            uniform_arena,
            draw_storage_arena,
            uniform_staging: UniformStaging::default(),
            draw_shader,

            #[cfg(feature = "3d")]
            draw_shader_3d,
            #[cfg(feature = "3d")]
            instance_shader_3d,
            #[cfg(feature = "3d")]
            instance_unordered_shader_3d,

            instance_shader,
            instance_unordered_shader,
            text_shader,
            copy_shader,
            rect_mesh,
            white_image,
            instance_bind_layout,

            fs: filesystem.clone(),

            bind_group: None,
            external_resize_pending: false,
            frame_number: 0,
            gpu_error,
            #[cfg(feature = "3d")]
            depth_image: std::sync::Mutex::new(None),
        };

        this.set_window_mode(&conf.window_mode)?;

        this.frame = Some(ScreenImage::new(&this, 1., 1., 1));
        this.frame_msaa = Some(ScreenImage::new(
            &this,
            1.,
            1.,
            u8::from(conf.window_setup.samples).into(),
        ));
        this.on_resize();

        this.add_font(
            "LiberationMono-Regular",
            FontData::from_slice(include_bytes!("../../resources/LiberationMono-Regular.ttf"))?,
        );

        Ok(this)
    }

    /// Returns a reference to the underlying WGPU context.
    #[inline]
    pub fn wgpu(&self) -> &WgpuContext {
        &self.wgpu
    }

    /// Sets the image that will be presented to the screen at the end of the frame.
    pub fn present(&mut self, image: &Image) -> GameResult {
        if let Some(fcx) = &mut self.fcx {
            fcx.present = image.clone();
            Ok(())
        } else {
            Err(GameError::RenderError(String::from(
                "cannot present outside of a frame",
            )))
        }
    }

    /// Adds a new `font` with a given `name`.
    #[allow(unused_results)]
    pub fn add_font(&mut self, name: &str, font: FontData) {
        let id = self.text.glyph_brush.borrow_mut().add_font(font.font);
        self.fonts.insert(name.to_string(), id);
    }

    /// Checks if the given font is loaded
    pub fn has_font(&self, font_name: impl Into<String>) -> bool {
        self.fonts.contains_key(&font_name.into())
    }

    /// Returns the size of the window’s underlying drawable in physical pixels as (width, height).
    pub fn drawable_size(&self) -> (f32, f32) {
        let size = self.host.surface_size();
        (size.width as f32, size.height as f32)
    }

    /// Sets the window size (in physical pixels) / resolution to the specified width and height.
    ///
    /// Note:   These dimensions are only interpreted as resolutions in true fullscreen mode.
    ///         If the selected resolution is not supported this function will return an Error.
    pub fn set_drawable_size(&mut self, width: f32, height: f32) -> GameResult {
        self.set_mode(self.window_mode.dimensions(width, height))
    }

    /// The part of the drawable that nothing covers, in physical pixels relative to its top-left
    /// corner: on phones and tablets, the area clear of the notch, rounded corners, the home
    /// indicator and system bars. Keep text and buttons inside it; backgrounds can still fill
    /// the whole drawable. On desktop it's the whole drawable.
    ///
    /// It can change when the device rotates, which also resizes the drawable, so read it again
    /// in `resize_event` (or every frame; it's cheap). With custom screen coordinates
    /// (`Canvas::set_screen_coordinates`), scale it from drawable pixels to those coordinates.
    pub fn safe_area(&self) -> Rect {
        safe_area_rect(self.host.surface_size(), self.host.safe_area_insets())
    }

    /// Tells the context which edges of the host app's view are covered (for example from
    /// `UIView.safeAreaInsets` times the scale factor on iOS), in physical pixels; used by
    /// [`safe_area`](Self::safe_area). Only for [`SurfaceHost::External`]; a winit window
    /// reports its own, so this does nothing there.
    pub fn set_external_safe_area(&mut self, top: u32, left: u32, bottom: u32, right: u32) {
        self.host
            .set_external_safe_area(dpi::PhysicalInsets::new(top, left, bottom, right));
    }

    /// The number of physical pixels per logical point (for example 2 on a Retina display).
    pub fn scale_factor(&self) -> f64 {
        self.host.scale_factor()
    }

    /// Sets the window title. Does nothing when drawing into another app's view
    /// ([`SurfaceHost::External`]).
    pub fn set_window_title(&self, title: &str) {
        if let Some(window) = self.host.window() {
            window.set_title(title);
        }
    }

    /// Returns the position of the system window, including the outer frame. `(0, 0)` when
    /// drawing into another app's view.
    pub fn window_position(&self) -> GameResult<PhysicalPosition<i32>> {
        match self.host.window() {
            Some(window) => window
                .outer_position()
                .map_err(|e| GameError::WindowError(e.to_string())),
            None => Ok(PhysicalPosition::new(0, 0)),
        }
    }

    /// Sets the window position. Does nothing when drawing into another app's view.
    pub fn set_window_position(&self, position: impl Into<winit::dpi::Position>) -> GameResult {
        if let Some(window) = self.host.window() {
            window.set_outer_position(position.into());
        }
        Ok(())
    }

    /// Returns the size of the window in pixels as (width, height),
    /// including borders, titlebar, etc. When drawing into another app's view, this is the
    /// view's size (the same as [`drawable_size`](Self::drawable_size)).
    pub fn size(&self) -> (f32, f32) {
        let size = match self.host.window() {
            Some(window) => window.outer_size(),
            None => self.host.surface_size(),
        };
        (size.width as f32, size.height as f32)
    }

    /// Returns an iterator providing all resolutions supported by the current monitor. Empty
    /// when drawing into another app's view.
    pub fn supported_resolutions(&self) -> impl Iterator<Item = winit::dpi::PhysicalSize<u32>> {
        self.host
            .window()
            .and_then(|window| window.current_monitor())
            .into_iter()
            .flat_map(|monitor| monitor.video_modes().map(|vm| vm.size()))
    }

    /// Returns the winit window, or `None` when drawing into another app's view
    /// ([`SurfaceHost::External`]).
    #[inline]
    pub fn window(&self) -> Option<&dyn Window> {
        self.host.window()
    }

    /// Tells the context the host app's view changed size (physical pixels) or scale factor.
    /// Only for [`SurfaceHost::External`]; a winit window's size comes from winit's events, so
    /// this does nothing there. Called during a frame, it takes effect at the next
    /// [`begin_frame`](Self::begin_frame).
    pub fn resize_external(&mut self, width: u32, height: u32, scale_factor: f64) {
        if self.host.window().is_some() {
            return;
        }
        self.host
            .set_external_size(dpi::PhysicalSize::new(width, height), scale_factor);
        if self.fcx.is_some() {
            self.external_resize_pending = true;
        } else {
            self.on_resize();
        }
    }

    /// Sets the window icon. `None` for path removes the icon. When drawing into another app's
    /// view, the icon is still loaded (so a wrong path is an error everywhere) but not used.
    pub fn set_window_icon<P: AsRef<Path>>(
        &self,
        filesystem: &impl Has<Filesystem>,
        path: impl Into<Option<P>>,
    ) -> GameResult {
        let filesystem = filesystem.retrieve();
        let icon = match path.into() {
            Some(p) => Some(load_icon(p.as_ref(), filesystem)?),
            None => None,
        };
        if let Some(window) = self.host.window() {
            window.set_window_icon(icon);
        }
        Ok(())
    }

    /// Returns the current window mode: the one from `Conf`, as changed by `set_mode` and the
    /// other window setters since. When drawing into another app's view, these settings are
    /// stored but never applied (the view's size belongs to that app), so use
    /// [`drawable_size`](Self::drawable_size) for the real size.
    pub fn window_mode(&self) -> &WindowMode {
        &self.window_mode
    }

    /// Sets the window to fullscreen or back.
    pub fn set_fullscreen(&mut self, fullscreen: conf::FullscreenType) -> GameResult {
        let window_mode = self.window_mode.fullscreen_type(fullscreen);
        self.set_mode(window_mode)
    }

    /// Sets whether or not the window is resizable.
    pub fn set_resizable(&mut self, resizable: bool) -> GameResult {
        let window_mode = self.window_mode.resizable(resizable);
        self.set_mode(window_mode)
    }

    /// Sets the window mode, such as the size and other properties.
    ///
    /// Setting the window mode may have side effects, such as clearing
    /// the screen or setting the screen coordinates viewport to some
    /// undefined value (for example, the window was resized).  It is
    /// recommended to call
    /// [`set_screen_coordinates()`](fn.set_screen_coordinates.html) after
    /// changing the window size to make sure everything is what you want
    /// it to be.
    pub fn set_mode(&mut self, mut mode: WindowMode) -> GameResult {
        let old_fullscreen = self.window_mode.fullscreen_type;
        let result = self.set_window_mode(&mode);
        if let Err(GameError::WindowError(_)) = result {
            mode.fullscreen_type = old_fullscreen;
        }
        self.window_mode = mode;
        result
    }

    /// Returns the default frame image.
    ///
    /// This is the image that is rendered to when `Canvas::from_frame` is used.
    #[inline]
    pub fn frame(&self) -> &Image {
        self.frame_image.as_ref().unwrap(/* invariant */)
    }

    /// Returns the image format of the window surface.
    #[inline]
    pub fn surface_format(&self) -> ImageFormat {
        self.surface_config.format
    }

    /// Returns the current [`wgpu::CommandEncoder`] if there is a frame in progress.
    pub fn commands(&mut self) -> Option<&mut wgpu::CommandEncoder> {
        self.fcx.as_mut().map(|fcx| &mut fcx.cmd)
    }

    /// Begins a new frame.
    ///
    /// The only situation you need to call this in is when you are rolling your own event loop.
    /// Returns `Ok(false)` when the surface is occluded or destroyed (see
    /// [`destroy_surface`](Self::destroy_surface)); callers should skip drawing that frame.
    /// `Ok(true)` means a frame was acquired.
    pub fn begin_frame(&mut self) -> GameResult<bool> {
        if self.fcx.is_some() {
            return Err(GameError::RenderError(String::from(
                "cannot begin a new frame while another frame is still in progress; call end_frame first",
            )));
        }
        self.frame_number += 1;
        if self.external_resize_pending {
            self.external_resize_pending = false;
            self.on_resize();
        }

        let frame = loop {
            let Some(surface) = &self.surface else {
                return Ok(false);
            };
            match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame) => break frame,
                wgpu::CurrentSurfaceTexture::Suboptimal(tex) => {
                    // Drop the SurfaceTexture before reconfiguring the surface, otherwise wgpu panics
                    // with "SurfaceOutput must be dropped before a new Surface is made"
                    drop(tex);
                    self.reconfigure_surface();
                }
                wgpu::CurrentSurfaceTexture::Outdated => self.reconfigure_surface(),
                wgpu::CurrentSurfaceTexture::Timeout => continue,
                wgpu::CurrentSurfaceTexture::Occluded => return Ok(false),
                wgpu::CurrentSurfaceTexture::Lost => {
                    self.destroy_surface();
                    self.create_surface()?;
                }

                wgpu::CurrentSurfaceTexture::Validation => {
                    return Err(GameError::RenderError(String::from("validation error")));
                }
            }
        };

        let frame_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        self.fcx = Some(FrameContext {
            cmd: self
                .wgpu
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default()),
            finished_commands: Vec::new(),
            present: self.frame().clone(),
            frame,
            frame_view,
        });

        self.uniform_arena.free();
        self.draw_storage_arena.free();

        self.text.verts.free();

        Ok(true)
    }

    /// Ends the current frame.
    ///
    /// The only situation you need to call this in is when you are rolling your own event loop.
    pub fn end_frame(&mut self) -> GameResult {
        if let Some(mut fcx) = self.fcx.take() {
            let mut present_pass = fcx.cmd.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &fcx.frame_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
                multiview_mask: None,
            });

            let sampler = self
                .sampler_cache
                .get(&self.wgpu.device, Sampler::default());

            let (bind, layout) = self.bind_group(fcx.present.view, sampler);

            let layout = self
                .pipeline_cache
                .layout(&self.wgpu.device, &[Some(&layout)]);
            let copy = self.pipeline_cache.render_pipeline(
                &self.wgpu.device,
                RenderPipelineInfo {
                    layout,
                    vs: self.copy_shader.clone(),
                    fs: self.copy_shader.clone(),
                    vs_entry: "vs_main",
                    fs_entry: "fs_main",
                    samples: 1,
                    format: self.surface_config.format,
                    blend: None,
                    depth: None,
                    vertices: false,
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    vertex_layout: Vertex::layout(),
                    cull_mode: None,
                },
            );

            present_pass.set_pipeline(&copy);
            present_pass.set_bind_group(0, &bind, &[]);
            present_pass.draw(0..3, 0..1);

            std::mem::drop(present_pass);

            let mut commands = fcx.finished_commands;
            commands.push(fcx.cmd.finish());
            let _ = self.wgpu.queue.submit(commands);
            self.host.pre_present_notify();
            self.wgpu.queue.present(fcx.frame);

            // Errors in commands recorded outside a canvas show up here.
            self.take_gpu_error()
        } else {
            Err(GameError::RenderError(String::from(
                "cannot end a frame as there was never one in progress; call begin_frame first",
            )))
        }
    }

    /// Drops the window's render surface. `event::run` calls this from winit's
    /// `destroy_surfaces` (Android, when the app goes to the background); a custom event loop
    /// should do the same. Until [`create_surface`](Self::create_surface) is called,
    /// [`begin_frame`](Self::begin_frame) returns `Ok(false)`. Images, meshes and other GPU
    /// resources are kept.
    pub fn destroy_surface(&mut self) {
        // An unfinished frame holds a texture from the surface; it's never presented.
        self.fcx = None;
        self.surface = None;
    }

    /// Re-creates the window's render surface after [`destroy_surface`](Self::destroy_surface).
    /// `event::run` calls this from winit's `can_create_surfaces`. Does nothing if the surface
    /// exists, since winit may send `can_create_surfaces` more than once.
    ///
    /// # Errors
    ///
    /// Returns `GraphicsInitializationError` if wgpu can't create a surface for the window.
    pub fn create_surface(&mut self) -> GameResult {
        if self.surface.is_some() {
            return Ok(());
        }
        let surface = self.host.create_wgpu_surface(&self.wgpu.instance)?;
        self.surface = Some(surface);
        self.reconfigure_surface();
        Ok(())
    }

    /// Whether the window currently has a render surface (see
    /// [`destroy_surface`](Self::destroy_surface)).
    pub fn has_surface(&self) -> bool {
        self.surface.is_some()
    }

    fn reconfigure_surface(&mut self) {
        let _ = self.wgpu.device.poll(wgpu::PollType::wait_indefinitely());

        let size = self.host.surface_size();
        self.surface_config.width = size.width.max(1);
        self.surface_config.height = size.height.max(1);
        if let Some(surface) = &self.surface {
            surface.configure(&self.wgpu.device, &self.surface_config);
        }
    }

    pub(crate) fn on_resize(&mut self) {
        self.reconfigure_surface();

        // Internally, GraphicsContext stores an intermediate image that is rendered to. Then, that frame image is rendered to the actual swapchain image.
        // Moreover, one frame image is non-MSAA, whilst the other is MSAA.
        // Since they're stored as ScreenImage, all this function does is store the corresponding Image returned by `ScreenImage::image()`.

        let mut frame = self.frame.take().unwrap(/* invariant */);
        self.frame_image = Some(frame.image(self));
        self.frame = Some(frame);

        let mut frame_msaa = self.frame_msaa.take().unwrap(/* invariant */);
        self.frame_msaa_image = Some(frame_msaa.image(self));
        self.frame_msaa = Some(frame_msaa);
    }

    /// Applies `mode` to the winit window. Does nothing when drawing into another app's view:
    /// its size and placement belong to that app.
    pub(crate) fn set_window_mode(&mut self, mode: &WindowMode) -> GameResult {
        // Checked for every host, so an invalid `Conf` fails the same way in a host app's view.
        // TODO LATER: find out if single-dimension constraints are possible?
        let min_dimensions = if mode.min_width >= 1.0 && mode.min_height >= 1.0 {
            Some(dpi::PhysicalSize {
                width: f64::from(mode.min_width),
                height: f64::from(mode.min_height),
            })
        } else {
            return Err(GameError::WindowError(format!(
                "window min_width and min_height need to be at least 1; actual values: {}, {}",
                mode.min_width, mode.min_height
            )));
        };

        let SurfaceHost::Winit(window) = &self.host else {
            return Ok(());
        };
        // A clone of the `Arc`, so `self` can be changed below while the window is used.
        let window = window.clone();
        window.set_min_surface_size(min_dimensions.map(Into::into));

        let max_dimensions = if mode.max_width > 0.0 && mode.max_height > 0.0 {
            Some(dpi::PhysicalSize {
                width: f64::from(mode.max_width),
                height: f64::from(mode.max_height),
            })
        } else {
            None
        };
        window.set_max_surface_size(max_dimensions.map(Into::into));
        window.set_visible(mode.visible);

        match mode.fullscreen_type {
            FullscreenType::Windowed => {
                window.set_fullscreen(None);
                window.set_decorations(!mode.borderless);
                let _ = window.request_surface_size(mode.actual_size()?);
                window.set_resizable(mode.resizable);
                window.set_maximized(mode.maximized);
            }
            FullscreenType::True => {
                if let Some(monitor) = window.current_monitor() {
                    let v_modes = monitor.video_modes();
                    // try to find a video mode with a matching resolution
                    let mut match_found = false;
                    for v_mode in v_modes {
                        let size = v_mode.size();
                        if (size.width, size.height) == (mode.width as u32, mode.height as u32) {
                            window.set_fullscreen(Some(Fullscreen::Exclusive(
                                monitor.clone(),
                                v_mode,
                            )));
                            match_found = true;
                            break;
                        }
                    }
                    if !match_found {
                        return Err(GameError::WindowError(format!(
                            "resolution {}x{} is not supported by this monitor",
                            mode.width, mode.height
                        )));
                    }
                }
            }
            FullscreenType::Desktop => {
                window.set_fullscreen(Some(Fullscreen::Borderless(None)));
            }
        }

        let size = window.surface_size();
        assert!(size.width > 0 && size.height > 0);
        self.surface_config.width = size.width.max(1);
        self.surface_config.height = size.height.max(1);

        if let Some(surface) = &self.surface {
            surface.configure(&self.wgpu.device, &self.surface_config);
        }

        Ok(())
    }
}

// This is kinda awful 'cause it copies a couple times,
// but still better than
// having `winit` try to do the image loading for us.
// see https://github.com/tomaka/winit/issues/661
pub(crate) fn load_icon(icon_file: &Path, filesystem: &Filesystem) -> GameResult<Icon> {
    let buf = filesystem.read(icon_file)?;
    let img = image::load_from_memory(&buf)?.into_rgba8();

    let rgba_icon = RgbaIcon::new(img.to_vec(), img.width(), img.height()).map_err(|e| {
        let msg = format!("Could not load icon: {e:?}");
        GameError::ResourceLoadError(msg)
    })?;
    Ok(Icon::from(rgba_icon))
}
