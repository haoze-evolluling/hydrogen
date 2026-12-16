//! Recorded frame command list: nothing here touches the GPU until `submit`.
//!
//! A frame is encoded into exactly one `CommandEncoder` and submitted with a
//! single `queue.submit`. Consecutive draw commands live in one render pass
//! (`LoadOp::Clear` for the first, `LoadOp::Load` for later passes) so prior
//! output is never discarded. Vertex data is staged on the CPU while
//! recording and written to one buffer per submit, so several `upload()`
//! calls in the same frame accumulate instead of overwriting each other.

use super::context::GpuContext;
use super::error::{GpuError, GpuErrorKind};
use super::pipeline::{BatchPipeline, BatchVertex};
use super::texture::{TextureHandle, TextureStore};
use super::uniform::{BatchUniform, UniformArena};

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
/// vertex array).
#[derive(Clone)]
pub struct BatchDraw {
    pub vertices: Vec<BatchVertex>,
    pub uniform: BatchUniform,
    pub runs: Vec<BatchRun>,
}

pub enum FrameCommand {
    /// Start a new pass with this clear colour.
    Clear([f64; 4]),
    Batch(BatchDraw),
}

#[derive(Default)]
pub struct Frame {
    target: Option<TextureHandle>,
    commands: Vec<FrameCommand>,
}

impl Frame {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_target(&mut self, target: TextureHandle) {
        self.target = Some(target);
    }

    pub fn clear(&mut self, color: [f64; 4]) {
        self.commands.push(FrameCommand::Clear(color));
    }

    pub fn push_batch(&mut self, draw: BatchDraw) {
        if draw.runs.is_empty() || draw.vertices.is_empty() {
            return;
        }
        self.commands.push(FrameCommand::Batch(draw));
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

    /// Encode and submit this command list. Returns a typed error (never
    /// panics) when a handle is invalid or wgpu reports a validation error.
    pub fn submit(
        &self,
        context: &GpuContext,
        textures: &TextureStore,
        pipeline: &BatchPipeline,
        arena: &mut UniformArena,
    ) -> Result<(), GpuError> {
        let target = self.target.ok_or_else(|| {
            GpuError::new(
                GpuErrorKind::Unsupported,
                "submit frame",
                "frame has no target",
            )
        })?;
        let target_entry = textures.entry(target).ok_or_else(|| {
            GpuError::new(
                GpuErrorKind::InvalidHandle,
                "submit frame",
                format!("unknown target handle {target}"),
            )
        })?;
        if self.commands.is_empty() {
            return Ok(());
        }

        // Concatenate every uploaded vertex array into one buffer for this submit.
        let mut vertex_data: Vec<BatchVertex> = Vec::new();
        let mut bases: Vec<u32> = Vec::with_capacity(self.commands.len());
        for command in &self.commands {
            match command {
                FrameCommand::Clear(_) => bases.push(0),
                FrameCommand::Batch(draw) => {
                    bases.push(vertex_data.len() as u32);
                    vertex_data.extend_from_slice(&draw.vertices);
                }
            }
        }
        let vertex_buffer = context.device().create_buffer(&wgpu::BufferDescriptor {
            label: Some("hydrogen-batch-vertices"),
            size: (vertex_data.len() * std::mem::size_of::<BatchVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        context
            .queue()
            .write_buffer(&vertex_buffer, 0, bytemuck::cast_slice(&vertex_data));

        // Pre-compute per-command dynamic uniform offsets and upload the arena.
        arena.clear();
        let mut offsets: Vec<Vec<u32>> = Vec::with_capacity(self.commands.len());
        for command in &self.commands {
            match command {
                FrameCommand::Clear(_) => offsets.push(Vec::new()),
                FrameCommand::Batch(draw) => {
                    let mut per_run = Vec::with_capacity(draw.runs.len());
                    for run in &draw.runs {
                        let mut uniform = draw.uniform;
                        uniform.crop = run.crop;
                        let offset = arena.push(&uniform).ok_or_else(|| {
                            GpuError::new(GpuErrorKind::OutOfMemory, "uniform arena", "arena full")
                        })?;
                        per_run.push(offset);
                    }
                    offsets.push(per_run);
                }
            }
        }
        arena.flush(context.queue());
        for command in &self.commands {
            if let FrameCommand::Batch(draw) = command {
                for run in &draw.runs {
                    if textures.entry(run.texture).is_none() {
                        return Err(GpuError::new(
                            GpuErrorKind::InvalidHandle,
                            "submit frame",
                            format!("unknown batch texture handle {}", run.texture),
                        ));
                    }
                }
            }
        }

        let encoded = context.with_error_scope("submit batch frame", || -> Result<(), GpuError> {
            let mut encoder =
                context
                    .device()
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("hydrogen-frame"),
                    });
            let mut start = 0usize;
            while start < self.commands.len() {
                let clear = match &self.commands[start] {
                    FrameCommand::Clear(color) => Some(*color),
                    FrameCommand::Batch(_) => None,
                };
                let first_op = usize::from(clear.is_some());
                let mut end = start + first_op;
                while end < self.commands.len()
                    && matches!(self.commands[end], FrameCommand::Batch(_))
                {
                    end += 1;
                }
                if end == start + first_op {
                    // A standalone clear still needs its own pass.
                    end = start + 1;
                }
                let load = match clear {
                    Some([r, g, b, a]) => wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                    None => wgpu::LoadOp::Load,
                };
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("hydrogen-batch-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &target_entry.view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                for i in (start + first_op)..end {
                    let FrameCommand::Batch(draw) = &self.commands[i] else {
                        continue;
                    };
                    pass.set_pipeline(pipeline.pipeline());
                    pass.set_vertex_buffer(0, vertex_buffer.slice(..));
                    for (run_index, run) in draw.runs.iter().enumerate() {
                        if let Some(entry) = textures.entry(run.texture) {
                            pass.set_bind_group(0, arena.bind_group(), &[offsets[i][run_index]]);
                            pass.set_bind_group(1, &entry.bind_group, &[]);
                            if run.count > 0 {
                                let first = bases[i] + run.first;
                                pass.draw(first..first + run.count, 0..1);
                            }
                        }
                    }
                }
                start = end;
            }
            context.queue().submit(std::iter::once(encoder.finish()));
            let _ = context.device().poll(wgpu::PollType::wait_indefinitely());
            Ok(())
        });
        match encoded {
            Some(result) => result,
            None => Err(GpuError::new(
                GpuErrorKind::Validation,
                "submit batch frame",
                "wgpu validation error (see HydrogenRender log)",
            )),
        }
    }
}
