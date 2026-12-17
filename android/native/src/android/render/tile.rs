use super::{
    anim::Spring,
    batch::{Batch, Color, alpha_stops, sample},
    gpu::{self, TileBakeDraw, TileUniform},
    icons::Icon,
    text::TextPainter,
};
use crate::android::data::cache;
use crate::android::theme::{
    color,
    effects::tile as spec,
    layout::{CONTINUOUS_CORNER, TILE_RADIUS_RATIO},
    motion, typography,
};
use crate::geometry::{Point, Rect, Size, smooth_rect};
use jni::JNIEnv;
use std::f32::consts::SQRT_2;
use std::path::Path;

unsafe extern "C" {
    fn erff(x: f32) -> f32;
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TileKind {
    Library,
    Settings,
    #[default]
    App,
}

/// Outcome of loading a tile's cached artwork on demand.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Attached {
    /// The artwork textures are uploaded.
    Yes,
    /// No cached artwork is available; the tile keeps its letter plate.
    Missing,
    /// The upload failed; the caller retries on the next frame.
    Retry,
}

pub struct Tile {
    pub kind: TileKind,
    pub label: String,
    pub initials: String,
    pub back: u32,
    pub fore: u32,
    pub fore_at: Rect,
    face: u32,
    baked_size: Size,
    pub baked_lift: f32,
    baked_lean: f32,
    lift: Spring,
    scale: Spring,
    ring: Spring,
    push: Spring,
    lean: Spring,
}

impl Tile {
    pub fn new(
        kind: TileKind,
        label: String,
        initials: String,
        back: u32,
        fore: u32,
        fore_at: Rect,
    ) -> Self {
        Self {
            kind,
            label,
            initials,
            back,
            fore,
            fore_at,
            face: 0,
            baked_size: Size::default(),
            baked_lift: -1.0,
            baked_lean: 0.0,
            lift: Spring::default(),
            scale: Spring::at(1.0),
            ring: Spring::default(),
            push: Spring::default(),
            lean: Spring::default(),
        }
    }

    pub fn animate(&mut self, focus: bool, nudge: i32, dt: f32) -> bool {
        let focused = if focus { 1.0 } else { 0.0 };
        self.lift.step(focused, dt, motion::TILE_LIFT)
            | self.scale.step(
                if focus { motion::TILE_FOCUS_SCALE } else { 1.0 },
                dt,
                motion::TILE_SCALE,
            )
            | self.ring.step(
                focused,
                dt,
                if focus {
                    motion::TILE_RING_IN
                } else {
                    motion::TILE_RING_OUT
                },
            )
            | self.push.step(
                nudge as f32 * motion::TILE_NUDGE_DISTANCE,
                dt,
                motion::TILE_NUDGE,
            )
            | self.lean.step(
                nudge as f32 * motion::TILE_LEAN_DEGREES,
                dt,
                motion::TILE_LEAN,
            )
    }

    pub fn release(&mut self) {
        gpu::delete_textures(&[self.back, self.fore, self.face]);
        self.forget_context();
    }

    pub fn forget_context(&mut self) {
        self.back = 0;
        self.fore = 0;
        self.face = 0;
        self.baked_size = Size::default();
        self.baked_lift = -1.0;
    }

    /// Decode the cached artwork at `path` and upload its textures. The
    /// bitmaps stay owned by the shared 64-entry memory LRU, so a tile never
    /// keeps Java heap alive on its own.
    pub fn attach_art(&mut self, env: &mut JNIEnv<'_>, path: &str) -> Attached {
        if path.is_empty() {
            return Attached::Missing;
        }
        let Some(art) = cache::load(env, Path::new(path)) else {
            return Attached::Missing;
        };
        let back = gpu::upload_bitmap(env, art.back.as_obj());
        let fore = art
            .fore
            .as_ref()
            .map_or(0, |fore| gpu::upload_bitmap(env, fore.as_obj()));
        if back == 0 || (art.fore.is_some() && fore == 0) {
            gpu::delete_textures(&[back, fore]);
            return Attached::Retry;
        }
        let [l, t, r, b] = art.placement;
        self.back = back;
        self.fore = fore;
        self.fore_at = Rect::new(l, t, r - l, b - t);
        self.baked_size = Size::default();
        self.baked_lift = -1.0;
        Attached::Yes
    }

    pub fn reset_animation(&mut self) {
        self.lift = Spring::default();
        self.ring = Spring::default();
        self.push = Spring::default();
        self.lean = Spring::default();
        self.scale = Spring::at(1.0);
    }
}

#[derive(Default)]
pub struct TilePainter {
    shadow: u32,
    shadow_size: Size,
    shadow_unit: f32,
    shadow_pad: i32,
}

impl TilePainter {
    pub fn new() -> Self {
        Self::default()
    }

    fn bake_face(
        &self,
        text: &mut TextPainter<'_, '_>,
        tile: &mut Tile,
        size: Size,
        unit: f32,
    ) -> bool {
        if tile.baked_size == size
            && tile.baked_lift == tile.lift.value
            && tile.baked_lean == tile.lean.value
        {
            return true;
        }
        let (mut fore, mut at) = (tile.fore, tile.fore_at);
        let (w, h) = (size.width as f32, size.height as f32);
        if tile.back == 0 && tile.kind == TileKind::App {
            let letters = text.get(&tile.initials, typography::TILE_INITIALS);
            fore = letters.texture;
            at.w = (letters.w + 2.0 * letters.pad) / w;
            at.h = (letters.h + 2.0 * letters.pad) / h;
            at.x = 0.5 - at.w / 2.0;
            at.y = 0.5 - at.h / 2.0;
        }
        if tile.kind != TileKind::App {
            let icon = match tile.kind {
                TileKind::Library => Icon::Grid,
                TileKind::Settings => Icon::Sliders,
                TileKind::App => unreachable!(),
            };
            let px = (w * spec::GLYPH_SIZE_RATIO * motion::TILE_FOCUS_SCALE)
                .ceil()
                .max(1.0);
            fore = text.icon(icon, px).texture;
        }
        let (ww, hh) = (
            (w * motion::TILE_FOCUS_SCALE).ceil() as i32,
            (h * motion::TILE_FOCUS_SCALE).ceil() as i32,
        );
        if tile.face == 0 || tile.baked_size != size {
            let created = gpu::with_runtime(|runtime| {
                let result = runtime.textures.create_target(Size {
                    width: ww,
                    height: hh,
                });
                if result.is_ok() && tile.face != 0 {
                    runtime.textures.delete(&[tile.face]);
                }
                result
            });
            match created {
                Some(Ok(handle)) => tile.face = handle,
                _ => return false,
            }
        }
        let has_back = u32::from(tile.back != 0);
        let has_fore = u32::from(fore != 0);
        let uniform = TileUniform {
            size: [w, h],
            motion: [tile.lift.value, tile.lean.value],
            unit,
            kind: tile.kind as i32,
            has_back,
            has_fore,
            fore_at: [at.x, at.y, at.w, at.h],
            _pad: [0.0; 4],
        };
        let white = gpu::white_texture();
        let (back, fore) = (
            if tile.back != 0 { tile.back } else { white },
            if fore != 0 { fore } else { white },
        );
        gpu::with_runtime(|runtime| {
            runtime.frame.push_tile_bake(TileBakeDraw {
                target: tile.face,
                uniform,
                back,
                fore,
            });
        });
        tile.baked_size = size;
        tile.baked_lift = tile.lift.value;
        tile.baked_lean = tile.lean.value;
        true
    }

    fn bake_shadow(&mut self, size: Size, unit: f32) {
        if size == self.shadow_size && unit == self.shadow_unit {
            return;
        }
        self.shadow_size = size;
        self.shadow_unit = unit;
        let blur = spec::SHADOW_BLUR_DP * unit;
        let sigma = 0.57735 * blur + 0.5;
        let pad = (blur * 1.5).ceil() as i32;
        self.shadow_pad = pad;
        let (w, h) = (size.width + 2 * pad, size.height + 2 * pad);
        let rect = Rect::new(
            pad as f32,
            pad as f32,
            size.width as f32,
            size.height as f32,
        );
        let outline = smooth_rect(rect, rect.h * TILE_RADIUS_RATIO, CONTINUOUS_CORNER);
        // Integrate a Gaussian across each row of the continuous outline.
        let cdf: Vec<_> = (-w..=w)
            .map(|i| 0.5 * (1.0 + unsafe { erff(i as f32 / (sigma * SQRT_2)) }))
            .collect();
        let mut horizontal = vec![0.0; (w * h) as usize];
        for y in pad..h - pad {
            let (mut left, mut right, scan) = (w as f32, 0.0f32, y as f32 + 0.5);
            for (i, edge) in outline.iter().enumerate() {
                let a = edge.point;
                let b = outline[(i + 1) % outline.len()].point;
                if (a.y > scan) == (b.y > scan) {
                    continue;
                }
                let x = a.x + (b.x - a.x) * (scan - a.y) / (b.y - a.y);
                left = left.min(x);
                right = right.max(x);
            }
            for x in 0..w {
                horizontal[(y * w + x) as usize] =
                    cdf[(w + x - left as i32) as usize] - cdf[(w + x - right as i32) as usize];
            }
        }
        let radius = (3.0 * sigma).ceil() as i32;
        let weights: Vec<_> = (-radius..=radius)
            .map(|i| {
                let i = i as f32;
                (-0.5 * i * i / (sigma * sigma)).exp()
            })
            .collect();
        let total: f32 = weights.iter().sum();
        let mut mask = vec![0.0; (w * h) as usize];
        for (y, row) in mask.chunks_exact_mut(w as usize).enumerate() {
            let y = y as i32;
            for sy in (y - radius).max(0)..=(y + radius).min(h - 1) {
                let k = weights[(sy - y + radius) as usize] / total;
                for (x, value) in row.iter_mut().enumerate() {
                    *value += k * horizontal[(sy * w) as usize + x];
                }
            }
        }
        // Rgba8Unorm: (0, 0, 0, mask). The 2D batch multiplies colour by its
        // alpha exactly like the old R8 + swizzle texture.
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for (index, value) in mask.into_iter().enumerate() {
            let alpha = (value * (spec::SHADOW_ALPHA * 255.0)).round() as u8;
            rgba[index * 4 + 3] = alpha;
        }
        if self.shadow != 0 {
            gpu::delete_textures(&[self.shadow]);
        }
        self.shadow = gpu::texture_rgba(
            Size {
                width: w,
                height: h,
            },
            (w * 4) as usize,
            &rgba,
        );
    }

    pub fn draw(
        &mut self,
        batch: &mut Batch,
        text: &mut TextPainter<'_, '_>,
        tile: &mut Tile,
        rect: Rect,
        unit: f32,
    ) -> bool {
        let size = Size {
            width: rect.w as i32,
            height: rect.h as i32,
        };
        if !self.bake_face(text, tile, size, unit) {
            return false;
        }
        let start = batch.mark();
        let (lift, ring) = (
            tile.lift.value.clamp(0.0, 1.0),
            tile.ring.value.clamp(0.0, 1.0),
        );
        if lift > 0.02 {
            self.bake_shadow(size, unit);
            let p = self.shadow_pad as f32;
            batch.rect(
                Rect::new(
                    rect.x - p,
                    rect.y - p + spec::SHADOW_OFFSET_DP * unit * lift,
                    rect.w + 2.0 * p,
                    rect.h + 2.0 * p,
                ),
                Color::texture(lift),
                self.shadow,
            );
        }
        let corner = rect.h * TILE_RADIUS_RATIO;
        let smoothing = if tile.kind == TileKind::App && tile.back != 0 {
            CONTINUOUS_CORNER
        } else {
            0.0
        };
        let outline = smooth_rect(rect, corner, smoothing);
        batch.shape(rect, &outline, Color::texture(1.0), tile.face);
        if tile.back != 0 {
            batch.stroke(
                &outline,
                [-spec::RESTING_EDGE_WIDTH_DP * unit, 0.0],
                1.0,
                &|_| Color::rgb(color::WHITE, spec::RESTING_EDGE_ALPHA * (1.0 - lift)),
            );
        }
        if lift > 0.01 {
            batch.stroke(
                &outline,
                [-spec::LIFTED_EDGE_WIDTH_DP * unit, 0.0],
                1.0,
                &|_| Color::rgb(color::BLACK, spec::LIFTED_EDGE_ALPHA * lift),
            );
        }
        if ring > 0.02 {
            // Ring metrics are design dp so the ring keeps its ratio to the
            // tile on every density. The 1 px antialias feather is compensated
            // for the focus scale applied to the whole tile below.
            let width = spec::RING_WIDTH_DP * unit;
            let gap = spec::RING_GAP_DP * unit * (1.0 - spec::RING_GAP_EASE * (1.0 - ring));
            let pixel = 1.0 / tile.scale.value.max(0.5);
            let mid = gap + 0.5 * width;
            let path = smooth_rect(
                Rect::new(
                    rect.x - mid,
                    rect.y - mid,
                    rect.w + 2.0 * mid,
                    rect.h + 2.0 * mid,
                ),
                corner + mid,
                CONTINUOUS_CORNER,
            );
            let highlights = alpha_stops(color::WHITE, spec::RING_HIGHLIGHTS, 1.0);
            batch.stroke(&path, [-0.5 * width, 0.5 * width], pixel, &|p| {
                let t = ((p.x - rect.x) * rect.w + (p.y - rect.y) * rect.h)
                    / (rect.w * rect.w + rect.h * rect.h);
                sample(&highlights, t).coverage(ring)
            });
        }
        batch.transform(
            start,
            Point::new(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0),
            Point::new(tile.scale.value, tile.scale.value),
            Point::new(tile.push.value * unit, 0.0),
            tile.lean.value,
            motion::TILE_PERSPECTIVE_DISTANCE * unit,
        );
        true
    }
}
