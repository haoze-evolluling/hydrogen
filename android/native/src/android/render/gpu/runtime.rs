//! Thread-local GPU runtime shared by the renderer (one per render thread).
//!
//! `GpuRuntime` owns the `GpuContext`, `TextureStore`, all pipelines and the
//! dynamic uniform arenas. It also owns the `Frame` command list that the
//! scene records into during one `Scene::frame` call, then submits once.

use super::context::GpuContext;
use super::error::{FrameOutcome, GpuError, GpuErrorKind};
use super::frame::{Frame, FrameDevices};
use super::pipeline::{BatchPipeline, GlassPipelines, TilePipeline};
use super::texture::{TextureHandle, TextureStore};
use super::uniform::{
    BatchUniform, GlassBlurUniform, GlassCropUniform, GlassSurfaceUniform, TileUniform,
    UniformArena,
};
use super::{log, log_error};
use jni::JNIEnv;
use jni::objects::JObject;
use std::cell::RefCell;

const UNIFORM_ARENA_CAPACITY: usize = 256 * 1024;
const UNIFORM_POOL_BYTES: usize = UNIFORM_ARENA_CAPACITY * 5;

pub struct GpuRuntime {
    pub context: GpuContext,
    pub textures: TextureStore,
    pub batch_pipeline: BatchPipeline,
    pub tile_pipeline: TilePipeline,
    pub glass_pipelines: GlassPipelines,
    /// One buffer backs all five dynamic-uniform arenas (one upload per frame).
    pub uniform_buffer: wgpu::Buffer,
    pub batch_arena: UniformArena,
    pub tile_arena: UniformArena,
    pub crop_arena: UniformArena,
    pub blur_arena: UniformArena,
    pub surface_arena: UniformArena,
    pub frame: Frame,
    /// Reused vertex staging buffer for the batch pipeline (grown on demand).
    pub vertex_buffer: Option<wgpu::Buffer>,
    /// 1x1 opaque white texture used whenever a draw has no texture (handle 0).
    pub white: TextureHandle,
    /// Set for off-screen test contexts: the texture `submit_frame` renders into.
    pub offscreen_target: Option<TextureHandle>,
    /// Last reason a frame was skipped, so repeated skips log once per change.
    skip_reason: Option<GpuErrorKind>,
}

impl GpuRuntime {
    fn new(context: GpuContext, sdk: i32) -> Option<Self> {
        let mut textures = TextureStore::new(&context);
        let white = textures
            .create_rgba(
                crate::geometry::Size {
                    width: 1,
                    height: 1,
                },
                4,
                &[255; 4],
            )
            .ok()?;
        let batch_pipeline = BatchPipeline::create(&context, textures.layout())?;
        let tile_pipeline = TilePipeline::create(&context, textures.layout())?;
        let glass_pipelines = GlassPipelines::create(&context, textures.layout(), sdk)?;
        let device = context.device().clone();
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hydrogen-uniform-pool"),
            size: UNIFORM_POOL_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let base = |index: usize| index * UNIFORM_ARENA_CAPACITY;
        let batch_arena = UniformArena::new_shared::<BatchUniform>(
            &device,
            &uniform_buffer,
            base(0),
            UNIFORM_ARENA_CAPACITY,
        );
        let tile_arena = UniformArena::new_shared::<TileUniform>(
            &device,
            &uniform_buffer,
            base(1),
            UNIFORM_ARENA_CAPACITY,
        );
        let crop_arena = UniformArena::new_shared::<GlassCropUniform>(
            &device,
            &uniform_buffer,
            base(2),
            UNIFORM_ARENA_CAPACITY,
        );
        let blur_arena = UniformArena::new_shared::<GlassBlurUniform>(
            &device,
            &uniform_buffer,
            base(3),
            UNIFORM_ARENA_CAPACITY,
        );
        let surface_arena = UniformArena::new_shared::<GlassSurfaceUniform>(
            &device,
            &uniform_buffer,
            base(4),
            UNIFORM_ARENA_CAPACITY,
        );
        Some(Self {
            context,
            textures,
            batch_pipeline,
            tile_pipeline,
            glass_pipelines,
            uniform_buffer,
            batch_arena,
            tile_arena,
            crop_arena,
            blur_arena,
            surface_arena,
            frame: Frame::new(),
            vertex_buffer: None,
            white,
            offscreen_target: None,
            skip_reason: None,
        })
    }

    pub fn has_blur(&self) -> bool {
        self.glass_pipelines.blur.is_some()
    }

    pub fn has_lens(&self) -> bool {
        self.glass_pipelines.lens.is_some()
    }

    fn submit_to_view(
        &mut self,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> Result<(), GpuError> {
        let mut devices = FrameDevices {
            context: &self.context,
            textures: &self.textures,
            batch: &self.batch_pipeline,
            tile: &self.tile_pipeline,
            glass: &self.glass_pipelines,
            vertex_buffer: &mut self.vertex_buffer,
            uniform_buffer: &self.uniform_buffer,
            batch_arena: &mut self.batch_arena,
            tile_arena: &mut self.tile_arena,
            crop_arena: &mut self.crop_arena,
            blur_arena: &mut self.blur_arena,
            surface_arena: &mut self.surface_arena,
        };
        let frame = std::mem::take(&mut self.frame);
        let result = frame.submit(&mut devices, view, width, height);
        self.frame = frame;
        result
    }

    /// Submit the recorded frame to the surface (production) or the
    /// off-screen target (tests). Never panics; a temporarily unavailable
    /// surface yields [`FrameOutcome::Skipped`] and is only logged when the
    /// skip reason changes, so continuous rendering does not flood logcat.
    pub fn submit_frame(&mut self) -> FrameOutcome {
        if self.frame.is_empty() {
            return FrameOutcome::Presented;
        }
        if let Some(target) = self.offscreen_target {
            let size = match self.textures.entry(target) {
                Some(entry) => entry.size,
                None => {
                    log_error("submit frame: offscreen target was deleted");
                    self.frame.reset();
                    return FrameOutcome::Failed;
                }
            };
            let result = {
                let view = match self.textures.entry(target) {
                    Some(entry) => entry.view.clone(),
                    None => {
                        self.frame.reset();
                        return FrameOutcome::Failed;
                    }
                };
                self.submit_to_view(&view, size.width as u32, size.height as u32)
            };
            self.frame.reset();
            return match result {
                Ok(()) => FrameOutcome::Presented,
                Err(error) => {
                    log_error(&format!("submit frame: {error}"));
                    FrameOutcome::Failed
                }
            };
        }
        let mut attempt = 0;
        let surface_texture = loop {
            match self.context.acquire_frame() {
                Ok(texture) => break texture,
                Err(error) if error.is_retryable() && attempt == 0 => {
                    attempt += 1;
                    continue;
                }
                Err(error) if error.is_surface_skip() => {
                    self.frame.reset();
                    self.log_skip(&error);
                    return FrameOutcome::Skipped;
                }
                Err(error) => {
                    log_error(&format!("submit frame acquire: {error}"));
                    self.frame.reset();
                    return FrameOutcome::Failed;
                }
            }
        };
        let view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let size = self.context.size();
        let result = self.submit_to_view(&view, size.width as u32, size.height as u32);
        self.frame.reset();
        match result {
            Ok(()) => {
                self.context.queue().present(surface_texture);
                self.clear_skip();
                FrameOutcome::Presented
            }
            Err(error) => {
                log_error(&format!("submit frame: {error}"));
                FrameOutcome::Failed
            }
        }
    }

    /// Record a skipped frame, logging only when the skip reason changes.
    fn log_skip(&mut self, error: &GpuError) {
        let reason = error.kind();
        if self.skip_reason != Some(reason) {
            self.skip_reason = Some(reason);
            log(&format!("submit frame skipped: {error}"));
        }
    }

    fn clear_skip(&mut self) {
        if self.skip_reason.take().is_some() {
            log("submit frame presented again");
        }
    }
}

thread_local! {
    static RUNTIME: RefCell<Option<GpuRuntime>> = const { RefCell::new(None) };
}

/// Access the current thread's GPU runtime. Returns None when no context is
/// installed (e.g. before surfaceCreated).
pub fn with_runtime<R>(work: impl FnOnce(&mut GpuRuntime) -> R) -> Option<R> {
    RUNTIME.with(|cell| cell.borrow_mut().as_mut().map(work))
}

pub fn is_available() -> bool {
    RUNTIME.with(|cell| cell.borrow().is_some())
}

pub fn is_offscreen() -> bool {
    RUNTIME.with(|cell| {
        cell.borrow()
            .as_ref()
            .is_some_and(|r| r.offscreen_target.is_some())
    })
}

/// Drop the current runtime (all GPU objects belong to the destroyed surface).
pub fn shutdown() {
    RUNTIME.with(|cell| {
        cell.borrow_mut().take();
    });
}

pub fn resize(width: i32, height: i32) -> bool {
    with_runtime(|runtime| match runtime.context.resize(width, height) {
        Ok(()) => true,
        Err(error) => {
            log_error(&format!("surface resize: {error}"));
            false
        }
    })
    .unwrap_or(false)
}

/// Install the production runtime for a Java Surface. Returns false after
/// logging when any wgpu creation step fails (the caller routes this to
/// renderFailed()).
pub fn install_surface(
    env: &JNIEnv<'_>,
    surface: &JObject<'_>,
    width: i32,
    height: i32,
    sdk: i32,
) -> bool {
    shutdown();
    match GpuContext::from_surface(env, surface, width, height) {
        Ok(context) => match GpuRuntime::new(context, sdk) {
            Some(runtime) => {
                RUNTIME.with(|cell| *cell.borrow_mut() = Some(runtime));
                log(&format!(
                    "GpuRuntime installed surface {width}x{height} sdk={sdk}"
                ));
                true
            }
            None => {
                log_error("GpuRuntime: pipeline creation failed");
                false
            }
        },
        Err(error) => {
            log_error(&format!("GpuRuntime: {error}"));
            false
        }
    }
}

/// Install an off-screen runtime for device tests (`createOffscreen`).
pub fn install_offscreen(width: i32, height: i32, sdk: i32) -> bool {
    shutdown();
    match GpuContext::offscreen(width, height) {
        Ok(context) => match GpuRuntime::new(context, sdk) {
            Some(mut runtime) => {
                match runtime
                    .textures
                    .create_target(crate::geometry::Size { width, height })
                {
                    Ok(target) => runtime.offscreen_target = Some(target),
                    Err(error) => {
                        log_error(&format!("GpuRuntime offscreen target: {error}"));
                        return false;
                    }
                }
                RUNTIME.with(|cell| *cell.borrow_mut() = Some(runtime));
                true
            }
            None => false,
        },
        Err(error) => {
            log_error(&format!("GpuRuntime offscreen: {error}"));
            false
        }
    }
}

/// Read back the off-screen target (top-down RGBA8), cropped to the given
/// top-left-origin rectangle. Used by the device test harness.
pub fn read_offscreen_pixels(x: i32, y: i32, width: i32, height: i32) -> Option<Vec<u8>> {
    with_runtime(|runtime| {
        let target = runtime.offscreen_target?;
        let entry = runtime.textures.entry(target)?;
        let size = entry.size;
        if x < 0
            || y < 0
            || width <= 0
            || height <= 0
            || x + width > size.width
            || y + height > size.height
        {
            return None;
        }
        let all = runtime.textures.read_pixels(target).ok()?;
        let row = size.width as usize * 4;
        let mut out = vec![0u8; width as usize * height as usize * 4];
        for row_index in 0..height as usize {
            let source = (y as usize + row_index) * row;
            let dest = row_index * width as usize * 4;
            out[dest..dest + width as usize * 4].copy_from_slice(
                &all[source + x as usize * 4..source + x as usize * 4 + width as usize * 4],
            );
        }
        Some(out)
    })
    .flatten()
}

/// Clear the pending frame command list at the start of a Scene::frame.
pub fn begin_frame() {
    with_runtime(|runtime| {
        runtime.frame.reset();
    });
}

/// Drop a partially recorded frame after a failed Scene::frame.
pub fn discard_frame() {
    with_runtime(|runtime| {
        runtime.frame.reset();
    });
}

/// Submit the frame recorded since `begin_frame`. Missing runtime context is
/// fatal; a temporarily unavailable surface yields [`FrameOutcome::Skipped`].
pub fn submit_frame() -> FrameOutcome {
    with_runtime(|runtime| runtime.submit_frame()).unwrap_or(FrameOutcome::Failed)
}
