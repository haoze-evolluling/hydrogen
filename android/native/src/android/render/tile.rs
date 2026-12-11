use super::{
    anim::Spring,
    batch::{Batch, Color, alpha_stops, sample},
    gl, shader,
    text::TextPainter,
};
use crate::android::theme::{
    color,
    effects::tile as spec,
    layout::{CONTINUOUS_CORNER, TILE_RADIUS_RATIO, top_bar as top},
    motion, typography,
};
use crate::geometry::{Point, Rect, Size, smooth_rect};
use std::{f32::consts::SQRT_2, ptr};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TileKind {
    Library,
    Settings,
    #[default]
    App,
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
        shader::delete_textures(&[self.back, self.fore, self.face]);
        self.forget_context();
    }

    pub fn forget_context(&mut self) {
        self.back = 0;
        self.fore = 0;
        self.face = 0;
        self.baked_size = Size::default();
        self.baked_lift = -1.0;
    }

    pub fn reset_animation(&mut self) {
        self.lift = Spring::default();
        self.ring = Spring::default();
        self.push = Spring::default();
        self.lean = Spring::default();
        self.scale = Spring::at(1.0);
    }
}

#[derive(Clone, Copy, Default)]
pub struct TileProgram {
    id: u32,
    kind: i32,
    size: i32,
    motion: i32,
    density: i32,
    has_back: i32,
    has_fore: i32,
    fore_at: i32,
}

#[derive(Default)]
pub struct TilePainter {
    program: TileProgram,
    framebuffer: u32,
    shadow: u32,
    shadow_size: Size,
    shadow_density: f32,
    shadow_pad: i32,
}

fn tile_defines() -> String {
    let mut defines = shader::style_defines(
        &[
            ("GLYPH_SIZE_RATIO", spec::GLYPH_SIZE_RATIO),
            ("SLIDER_KNOB_ALPHA", spec::SLIDER_KNOB_ALPHA),
            ("LIBRARY_CELL_ALPHA", spec::LIBRARY_CELL_ALPHA),
            ("LIBRARY_CELL_SIZE", spec::LIBRARY_CELL_SIZE),
            ("LIBRARY_CELL_STRIDE", spec::LIBRARY_CELL_STRIDE),
            ("LIBRARY_CELL_RADIUS", spec::LIBRARY_CELL_RADIUS),
            ("GLOW_ALPHA", spec::GLOW_ALPHA),
            ("GLOW_LIFT", spec::GLOW_LIFT),
            ("TOP_LIGHT_ALPHA", spec::TOP_LIGHT_ALPHA),
            ("TOP_LIGHT_STOP", spec::TOP_LIGHT_STOP),
            ("SHADE_ALPHA", spec::SHADE_ALPHA),
            ("GLINT_ALPHA", spec::GLINT_ALPHA),
            ("GLINT_RADIUS", spec::GLINT_RADIUS),
            ("GLINT_ORIGIN_X", spec::GLINT_ORIGIN_X),
            ("GLINT_ORIGIN_Y", spec::GLINT_ORIGIN_Y),
            ("GLINT_LEAN", spec::GLINT_LEAN),
            ("SWEEP_ALPHA", spec::SWEEP_ALPHA),
            ("SWEEP_SPAN", spec::SWEEP_SPAN),
            ("SWEEP_TRAVEL", spec::SWEEP_TRAVEL),
            ("TILE_LEAN_REFERENCE", motion::TILE_LEAN_REFERENCE),
            ("TILE_BACKGROUND_ZOOM", motion::TILE_BACKGROUND_ZOOM),
            ("TILE_GLYPH_SHIFT_DP", motion::TILE_GLYPH_SHIFT_DP),
            ("TILE_GLYPH_ZOOM", motion::TILE_GLYPH_ZOOM),
            ("TILE_LOGO_LEAN", motion::TILE_LOGO_LEAN),
            ("TILE_LOGO_SHIFT", motion::TILE_LOGO_SHIFT),
            ("TILE_LOGO_ZOOM", motion::TILE_LOGO_ZOOM),
            ("SLIDER_RAIL_RADIUS", top::SLIDER_RAIL_RADIUS),
            ("SLIDER_KNOB_RADIUS", top::SLIDER_KNOB_RADIUS),
            ("SLIDER_RAIL_ALPHA", color::SLIDER_RAIL_ALPHA),
            ("SLIDER_RAIL_CENTER_INSET", top::SLIDER_RAIL_CENTER_INSET),
        ],
        &[
            ("LIBRARY_START", color::LIBRARY_TILE[0]),
            ("LIBRARY_END", color::LIBRARY_TILE[1]),
            ("SETTINGS_START", color::SETTINGS_TILE[0]),
            ("SETTINGS_END", color::SETTINGS_TILE[1]),
            ("FALLBACK_START", color::FALLBACK_TILE[0]),
            ("FALLBACK_END", color::FALLBACK_TILE[1]),
            ("TILE_ACCENT", color::ACCENT),
            ("TILE_HIGHLIGHT", color::WHITE),
        ],
    );
    let [(x0, y0), (x1, y1), (x2, y2)] = top::SETTINGS_SLIDERS;
    defines.push_str(&format!("#define SLIDER_X vec3({x0:?}, {x1:?}, {x2:?})\n#define SLIDER_Y vec3({y0:?}, {y1:?}, {y2:?})\n"));
    defines
}

impl TileProgram {
    pub fn create() -> Option<Self> {
        let id = shader::program(
            "Dock tile",
            shader::PANEL_VERTEX,
            include_str!("shaders/tile.frag"),
            &tile_defines(),
        )?;
        unsafe {
            gl::UseProgram(id);
            gl::Uniform1i(shader::uniform(id, c"fore"), 1);
        }
        Some(Self {
            id,
            kind: shader::uniform(id, c"kind"),
            size: shader::uniform(id, c"size"),
            motion: shader::uniform(id, c"motion"),
            density: shader::uniform(id, c"density"),
            has_back: shader::uniform(id, c"hasBack"),
            has_fore: shader::uniform(id, c"hasFore"),
            fore_at: shader::uniform(id, c"foreAt"),
        })
    }
}

impl TilePainter {
    pub fn new(program: TileProgram) -> Self {
        let mut painter = Self {
            program,
            ..Self::default()
        };
        unsafe { gl::GenFramebuffers(1, &mut painter.framebuffer) };
        painter
    }

    fn bake_face(
        &self,
        text: &mut TextPainter<'_, '_>,
        tile: &mut Tile,
        size: Size,
        density: f32,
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
        if tile.face == 0 {
            tile.face = shader::new_texture();
        }
        let (ww, hh) = (
            (w * motion::TILE_FOCUS_SCALE).ceil() as i32,
            (h * motion::TILE_FOCUS_SCALE).ceil() as i32,
        );
        unsafe {
            gl::BindTexture(gl::TEXTURE_2D, tile.face);
            if tile.baked_size != size {
                gl::TexImage2D(
                    gl::TEXTURE_2D,
                    0,
                    gl::RGBA8 as i32,
                    ww,
                    hh,
                    0,
                    gl::RGBA,
                    gl::UNSIGNED_BYTE,
                    ptr::null(),
                );
            }
            gl::BindFramebuffer(gl::FRAMEBUFFER, self.framebuffer);
            gl::FramebufferTexture2D(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_2D,
                tile.face,
                0,
            );
            if gl::CheckFramebufferStatus(gl::FRAMEBUFFER) != gl::FRAMEBUFFER_COMPLETE {
                gl::BindFramebuffer(gl::FRAMEBUFFER, 0);
                return false;
            }
            gl::Viewport(0, 0, ww, hh);
            gl::Disable(gl::BLEND);
            gl::UseProgram(self.program.id);
            gl::Uniform1i(self.program.kind, tile.kind as i32);
            gl::Uniform2f(self.program.size, w, h);
            gl::Uniform2f(self.program.motion, tile.lift.value, tile.lean.value);
            gl::Uniform1f(self.program.density, density);
            gl::Uniform1i(self.program.has_back, (tile.back != 0).into());
            gl::Uniform1i(self.program.has_fore, (fore != 0).into());
            gl::Uniform4f(self.program.fore_at, at.x, at.y, at.w, at.h);
            gl::BindTexture(gl::TEXTURE_2D, tile.back);
            gl::ActiveTexture(gl::TEXTURE1);
            gl::BindTexture(gl::TEXTURE_2D, fore);
            gl::DrawArrays(gl::TRIANGLES, 0, 3);
            gl::ActiveTexture(gl::TEXTURE0);
            gl::BindFramebuffer(gl::FRAMEBUFFER, 0);
        }
        tile.baked_size = size;
        tile.baked_lift = tile.lift.value;
        tile.baked_lean = tile.lean.value;
        shader::check("bake Dock tile")
    }

    fn bake_shadow(&mut self, size: Size, density: f32) {
        if size == self.shadow_size && density == self.shadow_density {
            return;
        }
        self.shadow_size = size;
        self.shadow_density = density;
        let blur = spec::SHADOW_BLUR_DP * density;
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
            .map(|i| 0.5 * (1.0 + unsafe { shader::erff(i as f32 / (sigma * SQRT_2)) }))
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
        let alpha: Vec<u8> = mask
            .into_iter()
            .map(|v| (v * (spec::SHADOW_ALPHA * 255.0)).round() as u8)
            .collect();
        if self.shadow == 0 {
            self.shadow = shader::new_texture();
        }
        unsafe {
            gl::BindTexture(gl::TEXTURE_2D, self.shadow);
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, 1);
            gl::TexImage2D(
                gl::TEXTURE_2D,
                0,
                gl::R8 as i32,
                w,
                h,
                0,
                gl::RED,
                gl::UNSIGNED_BYTE,
                alpha.as_ptr().cast(),
            );
            gl::PixelStorei(gl::UNPACK_ALIGNMENT, 4);
            for key in [
                gl::TEXTURE_SWIZZLE_R,
                gl::TEXTURE_SWIZZLE_G,
                gl::TEXTURE_SWIZZLE_B,
            ] {
                gl::TexParameteri(gl::TEXTURE_2D, key, gl::ZERO as i32);
            }
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_SWIZZLE_A, gl::RED as i32);
        }
    }

    pub fn draw(
        &mut self,
        batch: &mut Batch,
        text: &mut TextPainter<'_, '_>,
        tile: &mut Tile,
        rect: Rect,
        density: f32,
    ) -> bool {
        let size = Size {
            width: rect.w as i32,
            height: rect.h as i32,
        };
        if !self.bake_face(text, tile, size, density) {
            return false;
        }
        let start = batch.mark();
        let (lift, ring) = (
            tile.lift.value.clamp(0.0, 1.0),
            tile.ring.value.clamp(0.0, 1.0),
        );
        if lift > 0.02 {
            self.bake_shadow(size, density);
            let p = self.shadow_pad as f32;
            batch.rect(
                Rect::new(
                    rect.x - p,
                    rect.y - p + spec::SHADOW_OFFSET_DP * density * lift,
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
        let origin = Point::default();
        batch.shape(rect, &outline, Color::texture(1.0), tile.face);
        if tile.back != 0 {
            batch.band(
                &outline,
                origin,
                [-spec::RESTING_EDGE_WIDTH_DP * density, 0.0],
                |_| Color::rgb(color::WHITE, spec::RESTING_EDGE_ALPHA),
                [1.0 - lift; 2],
            );
        }
        if lift > 0.01 {
            batch.band(
                &outline,
                origin,
                [-spec::LIFTED_EDGE_WIDTH_DP * density, 0.0],
                |_| Color::rgb(color::BLACK, spec::LIFTED_EDGE_ALPHA * lift),
                [1.0; 2],
            );
        }
        if ring > 0.02 {
            let width = spec::RING_WIDTH_DP * density;
            let gap = spec::RING_GAP_DP * density * (1.0 - spec::RING_GAP_EASE * (1.0 - ring));
            fn stroke(
                batch: &mut Batch,
                rect: Rect,
                corner: f32,
                ring: f32,
                inside: f32,
                span: f32,
                paint: impl Fn(Point) -> Color,
            ) {
                let mid = inside + 0.5 * span;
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
                let aa = span.min(1.0);
                let (a, b) = (0.5 * (span + aa), 0.5 * (span - aa));
                let origin = Point::default();
                batch.band(&path, origin, [-a, -b], &paint, [0.0, ring]);
                batch.band(&path, origin, [-b, b], &paint, [ring; 2]);
                batch.band(&path, origin, [b, a], &paint, [ring, 0.0]);
            }
            stroke(
                batch,
                rect,
                corner,
                ring,
                gap + width,
                spec::RING_OUTLINE_DP * density,
                |_| Color::rgb(color::BLACK, spec::RING_OUTLINE_ALPHA),
            );
            let highlights = alpha_stops(color::WHITE, spec::RING_HIGHLIGHTS, 1.0);
            stroke(batch, rect, corner, ring, gap, width, |p| {
                let t = ((p.x - rect.x) * rect.w + (p.y - rect.y) * rect.h)
                    / (rect.w * rect.w + rect.h * rect.h);
                sample(&highlights, t)
            });
        }
        batch.transform(
            start,
            Point::new(rect.x + rect.w / 2.0, rect.y + rect.h / 2.0),
            Point::new(tile.scale.value, tile.scale.value),
            Point::new(tile.push.value, 0.0),
            tile.lean.value,
            motion::TILE_PERSPECTIVE_DISTANCE * density,
        );
        true
    }
}
