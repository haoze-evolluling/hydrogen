
use super::frame::{BatchDraw, BatchRun, Frame};
use super::uniform::BatchUniform;
use crate::android::render::batch::Batch;
use crate::geometry::{Rect, Size};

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
    if opacity <= 0.0 || batch.gpu_run_count() == 0 {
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
        vertices: batch.gpu_vertex_snapshot(),
        uniform,
        runs,
        scissor: None,
        vertex_start: 0,
        vertex_count: 0,
    });
}

#[allow(clippy::too_many_arguments)]
pub fn record_batch_scissored(
    frame: &mut Frame,
    batch: &Batch,
    view: Size,
    white: u32,
    crop_texture: u32,
    crop_uv: Rect,
    shift_y: f32,
    opacity: f32,
    clip: Option<(Rect, f32)>,
    scissor: [u32; 4],
) {
    if opacity <= 0.0 || batch.gpu_run_count() == 0 {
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
    frame.push_batch_scissored(
        BatchDraw {
            vertices: batch.gpu_vertex_snapshot(),
            uniform,
            runs,
            scissor: Some(scissor),
            vertex_start: 0,
            vertex_count: 0,
        },
        scissor,
    );
}

#[allow(clippy::too_many_arguments)]
pub fn record_batch_current(
    batch: &Batch,
    view: Size,
    crop_texture: u32,
    crop_uv: Rect,
    shift_y: f32,
    opacity: f32,
    clip: Option<(Rect, f32)>,
) {
    let white = super::white_texture();
    super::runtime::with_runtime(|runtime| {
        record_batch(
            &mut runtime.frame,
            batch,
            view,
            white,
            crop_texture,
            crop_uv,
            shift_y,
            opacity,
            clip,
        );
    });
}

#[allow(clippy::too_many_arguments)]
pub fn record_batch_scissored_current(
    batch: &Batch,
    view: Size,
    crop_texture: u32,
    crop_uv: Rect,
    shift_y: f32,
    opacity: f32,
    scissor: [u32; 4],
) {
    let white = super::white_texture();
    super::runtime::with_runtime(|runtime| {
        record_batch_scissored(
            &mut runtime.frame,
            batch,
            view,
            white,
            crop_texture,
            crop_uv,
            shift_y,
            opacity,
            None,
            scissor,
        );
    });
}
