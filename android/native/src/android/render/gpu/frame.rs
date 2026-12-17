//! Recorded frame command list: nothing here touches the GPU until `submit`.
//!
//! A frame is encoded into exactly one `CommandEncoder` and submitted with a
//! single `queue.submit`. Consecutive 2D batch draws live in one render pass
//! (`LoadOp::Clear` for the first, `LoadOp::Load` for later passes) so prior
//! output is never discarded. Off-screen tile/glass passes are recorded in the
//! same list and encoded before the main draws that sample their output.
//!
//! Vertex data is staged on the CPU while recording and written to one buffer
//! per submit, so several `upload()` calls in the same frame accumulate
//! instead of overwriting each other.

use super::context::GpuContext;
use super::error::{GpuError, GpuErrorKind};
use super::pipeline::{BatchPipeline, BatchVertex, GlassPipelines, TilePipeline};
use super::texture::{TextureHandle, TextureStore};
use super::uniform::{
    BatchUniform, GlassBlurUniform, GlassCropUniform, GlassSurfaceUniform, TileUniform,
    UniformArena,
};

#[derive(Clone, Debug)]
pub struct BatchRun {
    pub texture: TextureHandle,
    pub first: u32,
    pub count: u32,
    /// Per-run texture coordinate crop (xy origin, zw scale); the legacy
    /// draw_inner set the crop uniform per run.
    pub crop: [f32; 4],
}

/// One recorded 2D batch draw (all runs share one uniform slot and one
/// vertex array). `scissor` is a wgpu-style `[x, y, width, height]` rectangle
/// in top-left framebuffer coordinates; None means the whole target.
#[derive(Clone)]
pub struct BatchDraw {
    pub vertices: Vec<BatchVertex>,
    pub uniform: BatchUniform,
    pub runs: Vec<BatchRun>,
    pub scissor: Option<[u32; 4]>,
    /// Range of this draw's vertices inside the frame-wide vertex list.
    pub vertex_start: u32,
    pub vertex_count: u32,
}

#[derive(Clone)]
pub struct TileBakeDraw {
    pub target: TextureHandle,
    pub uniform: TileUniform,
    pub back: TextureHandle,
    pub fore: TextureHandle,
}

#[derive(Clone)]
pub struct GlassCropDraw {
    pub target: TextureHandle,
    pub uniform: GlassCropUniform,
    pub wallpaper: TextureHandle,
    pub previous: TextureHandle,
}

#[derive(Clone)]
pub struct GlassBlurDraw {
    pub target: TextureHandle,
    pub uniform: GlassBlurUniform,
    pub input: TextureHandle,
}

#[derive(Clone)]
pub struct GlassSurfaceDraw {
    pub target: TextureHandle,
    pub uniform: GlassSurfaceUniform,
    pub input: TextureHandle,
    pub lens: bool,
}

pub enum FrameCommand {
    /// Start a new pass with this clear colour on the frame's main target.
    Clear([f64; 4]),
    Batch(BatchDraw),
    TileBake(TileBakeDraw),
    GlassCrop(GlassCropDraw),
    GlassBlur(GlassBlurDraw),
    GlassSurface(GlassSurfaceDraw),
}

/// Borrowed per-frame device objects used while encoding a `Frame`.
pub struct FrameDevices<'a> {
    pub context: &'a GpuContext,
    pub textures: &'a TextureStore,
    pub batch: &'a BatchPipeline,
    pub tile: &'a TilePipeline,
    pub glass: &'a GlassPipelines,
    /// Reused across frames: created on the first submit and grown when needed.
    pub vertex_buffer: &'a mut Option<wgpu::Buffer>,
    /// One buffer backs all five dynamic-uniform arenas.
    pub uniform_buffer: &'a wgpu::Buffer,
    pub batch_arena: &'a mut UniformArena,
    pub tile_arena: &'a mut UniformArena,
    pub crop_arena: &'a mut UniformArena,
    pub blur_arena: &'a mut UniformArena,
    pub surface_arena: &'a mut UniformArena,
}

#[derive(Default)]
pub struct Frame {
    commands: Vec<FrameCommand>,
    /// Frame-wide, stable-order vertex list shared by every `BatchDraw`.
    vertices: Vec<BatchVertex>,
}

fn uniform_error(operation: &str, message: impl Into<String>) -> GpuError {
    GpuError::new(GpuErrorKind::OutOfMemory, operation, message)
}

impl Frame {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drop the recorded command list but keep its allocations for reuse.
    pub fn reset(&mut self) {
        self.commands.clear();
        self.vertices.clear();
    }

    pub fn clear(&mut self, color: [f64; 4]) {
        self.commands.push(FrameCommand::Clear(color));
    }

    pub fn push_batch(&mut self, mut draw: BatchDraw) {
        if draw.runs.is_empty() || draw.vertices.is_empty() {
            return;
        }
        draw.scissor = None;
        draw.vertex_start = self.vertices.len() as u32;
        draw.vertex_count = draw.vertices.len() as u32;
        self.vertices.append(&mut draw.vertices);
        self.commands.push(FrameCommand::Batch(draw));
    }

    pub fn push_batch_scissored(&mut self, mut draw: BatchDraw, scissor: [u32; 4]) {
        if draw.runs.is_empty() || draw.vertices.is_empty() || scissor[2] == 0 || scissor[3] == 0 {
            return;
        }
        draw.scissor = Some(scissor);
        draw.vertex_start = self.vertices.len() as u32;
        draw.vertex_count = draw.vertices.len() as u32;
        self.vertices.append(&mut draw.vertices);
        self.commands.push(FrameCommand::Batch(draw));
    }

    pub fn push_tile_bake(&mut self, draw: TileBakeDraw) {
        self.commands.push(FrameCommand::TileBake(draw));
    }

    pub fn push_glass_crop(&mut self, draw: GlassCropDraw) {
        self.commands.push(FrameCommand::GlassCrop(draw));
    }

    pub fn push_glass_blur(&mut self, draw: GlassBlurDraw) {
        self.commands.push(FrameCommand::GlassBlur(draw));
    }

    pub fn push_glass_surface(&mut self, draw: GlassSurfaceDraw) {
        self.commands.push(FrameCommand::GlassSurface(draw));
    }

    pub fn command_count(&self) -> usize {
        self.commands.len()
    }

    pub fn batch_draw_count(&self) -> usize {
        self.commands
            .iter()
            .filter(|command| matches!(command, FrameCommand::Batch(_)))
            .count()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    pub fn take_commands(&mut self) -> Vec<FrameCommand> {
        std::mem::take(&mut self.commands)
    }

    /// Encode and submit this command list into `view` (size `width` x
    /// `height`). Returns a typed error (never panics) when a handle is
    /// invalid or wgpu reports a validation error.
    pub fn submit(
        &self,
        dev: &mut FrameDevices<'_>,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) -> Result<(), GpuError> {
        if self.commands.is_empty() {
            return Ok(());
        }
        let context = dev.context;
        let textures = dev.textures;

        // The frame owns one contiguous vertex list; draw its range directly.
        let vertex_data = &self.vertices;
        let vertex_buffer = if vertex_data.is_empty() {
            None
        } else {
            let needed = (vertex_data.len() * std::mem::size_of::<BatchVertex>()) as u64;
            if dev
                .vertex_buffer
                .as_ref()
                .is_none_or(|buffer| buffer.size() < needed)
            {
                let capacity = needed.next_power_of_two().max(1 << 20);
                *dev.vertex_buffer =
                    Some(context.device().create_buffer(&wgpu::BufferDescriptor {
                        label: Some("hydrogen-batch-vertices"),
                        size: capacity,
                        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    }));
            }
            let buffer = dev
                .vertex_buffer
                .as_ref()
                .expect("vertex buffer was just ensured");
            context
                .queue()
                .write_buffer(buffer, 0, bytemuck::cast_slice(&vertex_data));
            Some(buffer)
        };

        // Pre-compute per-command dynamic uniform offsets and upload the arenas.
        dev.batch_arena.clear();
        dev.tile_arena.clear();
        dev.crop_arena.clear();
        dev.blur_arena.clear();
        dev.surface_arena.clear();
        let mut offsets: Vec<Vec<u32>> = Vec::with_capacity(self.commands.len());
        for command in &self.commands {
            match command {
                FrameCommand::Clear(_) => offsets.push(Vec::new()),
                FrameCommand::Batch(draw) => {
                    let mut per_run = Vec::with_capacity(draw.runs.len());
                    for run in &draw.runs {
                        let mut uniform = draw.uniform;
                        uniform.crop = run.crop;
                        let offset = dev
                            .batch_arena
                            .push(&uniform)
                            .ok_or_else(|| uniform_error("uniform arena", "batch arena full"))?;
                        per_run.push(offset);
                    }
                    offsets.push(per_run);
                }
                FrameCommand::TileBake(draw) => {
                    let offset = dev
                        .tile_arena
                        .push(&draw.uniform)
                        .ok_or_else(|| uniform_error("uniform arena", "tile arena full"))?;
                    offsets.push(vec![offset]);
                }
                FrameCommand::GlassCrop(draw) => {
                    let offset = dev
                        .crop_arena
                        .push(&draw.uniform)
                        .ok_or_else(|| uniform_error("uniform arena", "crop arena full"))?;
                    offsets.push(vec![offset]);
                }
                FrameCommand::GlassBlur(draw) => {
                    let offset = dev
                        .blur_arena
                        .push(&draw.uniform)
                        .ok_or_else(|| uniform_error("uniform arena", "blur arena full"))?;
                    offsets.push(vec![offset]);
                }
                FrameCommand::GlassSurface(draw) => {
                    let offset = dev
                        .surface_arena
                        .push(&draw.uniform)
                        .ok_or_else(|| uniform_error("uniform arena", "surface arena full"))?;
                    offsets.push(vec![offset]);
                }
            }
        }
        // All five arenas are slices of one buffer: copy them into one staging
        // vector and upload it with a single write_buffer call.
        let whole: [&UniformArena; 5] = [
            dev.batch_arena,
            dev.tile_arena,
            dev.crop_arena,
            dev.blur_arena,
            dev.surface_arena,
        ];
        let mut end = 0usize;
        for arena in whole {
            if !arena.staged().is_empty() {
                end = end.max(arena.base() + arena.staged().len());
            }
        }
        if end > 0 {
            let mut upload = vec![0u8; end];
            for arena in whole {
                let slice = arena.staged();
                if slice.is_empty() {
                    continue;
                }
                upload[arena.base()..arena.base() + slice.len()].copy_from_slice(slice);
            }
            context.queue().write_buffer(dev.uniform_buffer, 0, &upload);
        }

        // Validate every handle before encoding anything.
        let check = |handle: TextureHandle, what: &str| -> Result<(), GpuError> {
            if textures.entry(handle).is_some() {
                Ok(())
            } else {
                Err(GpuError::new(
                    GpuErrorKind::InvalidHandle,
                    "submit frame",
                    format!("unknown {what} handle {handle}"),
                ))
            }
        };
        for command in &self.commands {
            match command {
                FrameCommand::Clear(_) => {}
                FrameCommand::Batch(draw) => {
                    for run in &draw.runs {
                        check(run.texture, "batch texture")?;
                    }
                }
                FrameCommand::TileBake(draw) => {
                    check(draw.target, "tile target")?;
                    check(draw.back, "tile back")?;
                    check(draw.fore, "tile fore")?;
                }
                FrameCommand::GlassCrop(draw) => {
                    check(draw.target, "glass target")?;
                    check(draw.wallpaper, "glass wallpaper")?;
                    check(draw.previous, "glass previous wallpaper")?;
                }
                FrameCommand::GlassBlur(draw) => {
                    check(draw.target, "glass target")?;
                    check(draw.input, "glass blur input")?;
                }
                FrameCommand::GlassSurface(draw) => {
                    check(draw.target, "glass target")?;
                    check(draw.input, "glass surface input")?;
                }
            }
        }

        let encoded = (|| -> Result<(), GpuError> {
            let device = context.device();
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("hydrogen-frame"),
            });
            let mut i = 0usize;
            while i < self.commands.len() {
                match &self.commands[i] {
                    FrameCommand::Clear([r, g, b, a]) => {
                        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("hydrogen-frame-clear"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color {
                                        r: *r,
                                        g: *g,
                                        b: *b,
                                        a: *a,
                                    }),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            ..Default::default()
                        });
                        i += 1;
                    }
                    FrameCommand::Batch(_) => {
                        // Coalesce consecutive batch commands into one pass.
                        let mut end = i + 1;
                        while end < self.commands.len()
                            && matches!(self.commands[end], FrameCommand::Batch(_))
                        {
                            end += 1;
                        }
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("hydrogen-batch-pass"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Load,
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            ..Default::default()
                        });
                        pass.set_pipeline(dev.batch.pipeline());
                        let vertex_buffer = vertex_buffer.as_ref().ok_or_else(|| {
                            GpuError::new(
                                GpuErrorKind::Validation,
                                "submit frame",
                                "batch command without vertices",
                            )
                        })?;
                        pass.set_vertex_buffer(
                            0,
                            vertex_buffer.slice(
                                ..(vertex_data.len() * std::mem::size_of::<BatchVertex>()) as u64,
                            ),
                        );
                        let mut current_scissor: Option<[u32; 4]> = None;
                        for k in i..end {
                            let FrameCommand::Batch(draw) = &self.commands[k] else {
                                continue;
                            };
                            if draw.scissor != current_scissor {
                                let [x, y, w, h] = draw.scissor.unwrap_or([0, 0, width, height]);
                                pass.set_scissor_rect(x, y, w, h);
                                current_scissor = draw.scissor;
                            }
                            for (run_index, run) in draw.runs.iter().enumerate() {
                                if let Some(entry) = textures.entry(run.texture) {
                                    pass.set_bind_group(
                                        0,
                                        dev.batch_arena.bind_group(),
                                        &[offsets[k][run_index]],
                                    );
                                    pass.set_bind_group(1, &entry.bind_group, &[]);
                                    if run.count > 0 {
                                        let first = draw.vertex_start + run.first;
                                        pass.draw(first..first + run.count, 0..1);
                                    }
                                }
                            }
                        }
                        i = end;
                    }
                    FrameCommand::TileBake(draw) => {
                        let target = textures.entry(draw.target).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::InvalidHandle, "tile bake", "target")
                        })?;
                        let back = textures.entry(draw.back).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::InvalidHandle, "tile bake", "back")
                        })?;
                        let fore = textures.entry(draw.fore).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::InvalidHandle, "tile bake", "fore")
                        })?;
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("hydrogen-tile-bake"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &target.view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            ..Default::default()
                        });
                        pass.set_pipeline(dev.tile.pipeline());
                        pass.set_bind_group(0, dev.tile_arena.bind_group(), &[offsets[i][0]]);
                        pass.set_bind_group(1, &back.bind_group, &[]);
                        pass.set_bind_group(2, &fore.bind_group, &[]);
                        pass.draw(0..3, 0..1);
                        i += 1;
                    }
                    FrameCommand::GlassCrop(draw) => {
                        let target = textures.entry(draw.target).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::InvalidHandle, "glass crop", "target")
                        })?;
                        let wallpaper = textures.entry(draw.wallpaper).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::InvalidHandle, "glass crop", "wallpaper")
                        })?;
                        let previous = textures.entry(draw.previous).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::InvalidHandle, "glass crop", "previous")
                        })?;
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("hydrogen-glass-crop"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &target.view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            ..Default::default()
                        });
                        pass.set_pipeline(&dev.glass.crop);
                        pass.set_bind_group(0, dev.crop_arena.bind_group(), &[offsets[i][0]]);
                        pass.set_bind_group(1, &wallpaper.bind_group, &[]);
                        pass.set_bind_group(2, &previous.bind_group, &[]);
                        pass.draw(0..3, 0..1);
                        i += 1;
                    }
                    FrameCommand::GlassBlur(draw) => {
                        let target = textures.entry(draw.target).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::InvalidHandle, "glass blur", "target")
                        })?;
                        let input = textures.entry(draw.input).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::InvalidHandle, "glass blur", "input")
                        })?;
                        let pipeline = dev.glass.blur.as_ref().ok_or_else(|| {
                            GpuError::new(
                                GpuErrorKind::Unsupported,
                                "glass blur",
                                "blur pipeline unavailable on this sdk",
                            )
                        })?;
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("hydrogen-glass-blur"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &target.view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            ..Default::default()
                        });
                        pass.set_pipeline(pipeline);
                        pass.set_bind_group(0, dev.blur_arena.bind_group(), &[offsets[i][0]]);
                        pass.set_bind_group(1, &input.bind_group, &[]);
                        pass.draw(0..3, 0..1);
                        i += 1;
                    }
                    FrameCommand::GlassSurface(draw) => {
                        let target = textures.entry(draw.target).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::InvalidHandle, "glass surface", "target")
                        })?;
                        let input = textures.entry(draw.input).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::InvalidHandle, "glass surface", "input")
                        })?;
                        let pipeline = if draw.lens {
                            dev.glass.lens.as_ref().ok_or_else(|| {
                                GpuError::new(
                                    GpuErrorKind::Unsupported,
                                    "glass surface",
                                    "lens pipeline unavailable on this sdk",
                                )
                            })?
                        } else {
                            &dev.glass.surface
                        };
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("hydrogen-glass-surface"),
                            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                view: &target.view,
                                depth_slice: None,
                                resolve_target: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                                    store: wgpu::StoreOp::Store,
                                },
                            })],
                            ..Default::default()
                        });
                        pass.set_pipeline(pipeline);
                        pass.set_bind_group(0, dev.surface_arena.bind_group(), &[offsets[i][0]]);
                        pass.set_bind_group(1, &input.bind_group, &[]);
                        pass.draw(0..3, 0..1);
                        i += 1;
                    }
                }
            }
            context.queue().submit(std::iter::once(encoder.finish()));
            Ok(())
        })();
        encoded
    }
}
