//! Bridge between the existing CPU geometry builder (`batch::Batch`) and the
//! new wgpu 2D batch command list.
//!
//! All vertex/colour/gradient/rounded-shape maths and draw ordering stay in
//! `batch.rs`; this module only copies the CPU vertex snapshot and its
//! texture-ordered runs into a `gpu::Frame` command.

use super::frame::{BatchDraw, BatchRun, Frame};
use super::pipeline::BatchVertex;
use super::uniform::BatchUniform;
use crate::android::render::batch::Batch;
use crate::geometry::{Rect, Size};

fn vertex_snapshot(batch: &Batch) -> Vec<BatchVertex> {
    batch
        .gpu_vertex_snapshot()
        .into_iter()
        .map(|(pos, uv, color)| BatchVertex { pos, uv, color })
        .collect()
}

fn run_snapshot(batch: &Batch, crop_texture: u32, crop_uv: Rect) -> Vec<BatchRun> {
    let unit = Rect::new(0.0, 0.0, 1.0, 1.0);
    batch
        .gpu_run_snapshot()
        .into_iter()
        .map(|(texture, first, count)| {
            let uv = if texture == crop_texture {
                crop_uv
            } else {
                unit
            };
            BatchRun {
                texture,
                first,
                count,
                crop: [uv.x, uv.y, uv.w, uv.h],
            }
        })
        .collect()
}

/// Record one `Batch::draw`-equivalent command into `frame`.
#[allow(clippy::too_many_arguments)]
pub fn record_batch(
    frame: &mut Frame,
    batch: &Batch,
    view: Size,
    white: u32,
    crop_texture: u32,
    crop_uv: Rect,
    shift_y: f32,
    opacity: f32,
    clip: Option<(Rect, f32)>,
) {
    if opacity <= 0.0 || batch.gpu_run_snapshot().is_empty() {
        return;
    }
    let (clip_rect, clip_radius) = clip.unwrap_or((Rect::default(), -1.0));
    let uniform = BatchUniform {
        viewport: [view.width as f32, view.height as f32],
        shift_y,
        opacity,
        crop: [0.0, 0.0, 1.0, 1.0],
        clip_rect: [clip_rect.x, clip_rect.y, clip_rect.w, clip_rect.h],
        clip_radius,
        _pad: [0.0; 3],
    };
    let mut runs = run_snapshot(batch, crop_texture, crop_uv);
    for run in &mut runs {
        if run.texture == 0 {
            run.texture = white;
        }
    }
    frame.push_batch(BatchDraw {
        vertices: vertex_snapshot(batch),
        uniform,
        runs,
    });
}
