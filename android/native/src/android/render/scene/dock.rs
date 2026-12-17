use super::{Scene, UNIT_UV, on, pages::overlay_shadow, rim, shadow};
use crate::android::render::{
    anim::{ContainerTransition, container_bounds, fast_out_slow_in, lerp},
    batch::{Batch, Color},
    chrome::Layout,
    glass::GlassParams,
    home::{Millis, Page},
    panels::panel_rim,
    text::TextPainter,
};
use crate::android::theme::{
    color,
    effects::{self, glass},
    layout::{CONTINUOUS_CORNER, TILE_RADIUS_RATIO, dock as spec, panel},
    motion, typography,
};
use crate::desktop::BlurMode;
use crate::geometry::{Point, Rect, Size, smooth_rect, wallpaper_region_uv};

pub(super) struct DockTransition {
    clock: ContainerTransition,
    from: f32,
    opening: bool,
    press: f32,
    frame: Option<DockFrame>,
}

#[derive(Clone, Copy)]
pub(super) struct DockFrame {
    pub bounds: Rect,
    pub offset: Point,
    radius: f32,
    pub(super) expansion: f32,
    press: f32,
    dock_offset: Point,
}

fn scale(press: f32) -> Point {
    Point::new(
        1.0 + motion::DOCK_PRESS_SCALE_X * press,
        1.0 + motion::DOCK_PRESS_SCALE_Y * press,
    )
}

fn center(r: Rect) -> Point {
    Point::new(r.x + r.w / 2.0, r.y + r.h / 2.0)
}

fn radius(l: &Layout) -> f32 {
    spec::TILE_HEIGHT * TILE_RADIUS_RATIO * l.unit
}

fn dock_shadows(b: &mut Batch, p: Rect, radius: f32, density: f32, opacity: f32) {
    for layer in effects::DOCK_SHADOWS {
        shadow(
            b,
            p,
            radius,
            layer.offset_y_dp * density,
            layer.spread_dp * density,
            layer.alpha * opacity,
        );
    }
}

fn dock_shell(b: &mut Batch, l: &Layout, texture: u32, press: f32, opacity: f32) {
    let p = l.panel;
    let radius = radius(l);
    let outline = smooth_rect(p, radius, CONTINUOUS_CORNER);
    dock_shadows(b, p, radius, l.density, opacity);
    let start = b.mark();
    b.shape(p, &outline, Color::texture(opacity), texture);
    rim(b, p, &outline, l.density, press, opacity);
    let s = scale(press);
    b.scale(start, center(p), s.x, s.y);
}

impl Scene {
    pub(super) fn dock_press(&self) -> f32 {
        self.press.value.clamp(0.0, 1.0)
    }

    fn dock_glass_params(&self, press: f32, blur_mode: BlurMode) -> GlassParams {
        let l = &self.layout;
        let p = l.panel;
        let position = Rect {
            y: p.y - self.library * l.viewport.height as f32,
            ..p
        };
        GlassParams {
            source: wallpaper_region_uv(self.image, l.viewport, position, self.wallpaper_zoom),
            previous: self.previous_wallpaper(position),
            size: Point::new(p.w, p.h),
            buffer: Size {
                width: p.w as i32,
                height: p.h as i32,
            },
            density: l.density,
            radius: radius(l),
            focus_x: (spec::FOCUS_START + spec::FOCUS_STRIDE * self.focus_position.value) * l.unit,
            focus_alpha: self.focus_light.value,
            press,
            blur_mode,
            dim: glass::CHROME_DIM,
            focus_y: 0.0,
        }
    }

    pub(super) fn prepare_dock_glass(&mut self, press: f32, blur_mode: BlurMode) -> bool {
        let params = self.dock_glass_params(press, blur_mode);
        self.glass.update(self.wallpaper, params)
    }

    pub(super) fn dock_opacity(&self) -> f32 {
        if self.dock_transition.is_some() {
            0.0
        } else {
            1.0 - self.settings_opacity()
        }
    }

    pub(super) fn route_dock(&mut self, next: Page) {
        let opening = match (self.home.page, next) {
            (Page::Home, Page::Panel) => true,
            (Page::Panel, Page::Home) => false,
            (current, next) if current == next => return,
            _ => {
                self.dock_transition = None;
                return;
            }
        };
        if self.layout.panel.w <= 0.0 || self.library > 0.0 || self.tiles.is_empty() {
            self.dock_transition = None;
            return;
        }
        let prior = self.dock_transition.as_ref();
        let from = prior.map_or(on(!opening), |motion| {
            motion.frame.map_or(motion.from, |frame| frame.expansion)
        });
        let press = prior.map_or_else(
            || self.dock_press(),
            |motion| motion.frame.map_or(motion.press, |frame| frame.press),
        );
        self.dock_transition = Some(DockTransition {
            clock: ContainerTransition::default(),
            from,
            press,
            opening,
            frame: None,
        });
    }

    pub(super) fn dock_frame(&self) -> Option<DockFrame> {
        self.dock_transition
            .as_ref()
            .and_then(|motion| motion.frame)
    }

    pub(super) fn step_dock_transition(
        &mut self,
        text: &mut TextPainter<'_, '_>,
        dt: f32,
        now: Millis,
        blur_mode: BlurMode,
    ) -> bool {
        let Some(mut motion) = self.dock_transition.take() else {
            return true;
        };
        self.dirty = true;
        let target = on(motion.opening);
        let progress = motion.clock.progress(now);
        if progress == 1.0 || motion.from == target || self.layout.panel.w <= 0.0 {
            self.overlay_alpha = super::Tween::at(target);
            return true;
        }

        self.overlay_alpha = super::Tween::at(1.0);
        let l = &self.layout;
        let panel = self.quick.bounds(l, text, &self.clock);
        self.overlay_bounds = panel;
        self.quick.step(dt, l, panel);
        let expansion = lerp(motion.from, target, progress);
        let press = if motion.opening {
            motion.press
        } else {
            lerp(motion.press, self.dock_press(), progress)
        };
        let s = scale(press);
        let dock = l.panel;
        let w = dock.w * s.x;
        let h = dock.h * s.y;
        let dock_bounds = Rect::new(
            dock.x + (dock.w - w) * 0.5,
            dock.y + (dock.h - h) * 0.5,
            w,
            h,
        );
        let bounds = container_bounds(dock_bounds, panel, expansion);
        let radius = lerp(radius(l), l.px(panel::RADIUS), expansion);
        let frame = DockFrame {
            bounds,
            radius,
            expansion,
            press,
            offset: center(bounds) - center(panel),
            dock_offset: center(bounds) - center(dock),
        };

        let ok = if expansion == 0.0 {
            self.prepare_dock_glass(press, blur_mode)
        } else {
            let dock_glass = self.dock_glass_params(press, blur_mode);
            let mut panel_glass = self.overlay_glass_params(panel, true, blur_mode);
            panel_glass.source =
                wallpaper_region_uv(self.image, l.viewport, bounds, self.wallpaper_zoom);
            panel_glass.previous = self.previous_wallpaper(bounds);
            panel_glass.size = Point::new(bounds.w, bounds.h);
            panel_glass.radius = radius;
            panel_glass.dim = lerp(dock_glass.dim, panel_glass.dim, expansion);
            panel_glass.focus_x = lerp(
                dock_glass.focus_x / dock.w,
                panel_glass.focus_x / panel.w,
                expansion,
            ) * bounds.w;
            panel_glass.focus_y =
                lerp(glass::FOCUS_Y, panel_glass.focus_y / panel.h, expansion) * bounds.h;
            panel_glass.focus_alpha =
                lerp(dock_glass.focus_alpha, panel_glass.focus_alpha, expansion);
            panel_glass.press = press * (1.0 - expansion);
            self.overlay_glass.update(self.wallpaper, panel_glass)
        };
        motion.frame = Some(frame);
        self.dock_transition = Some(motion);
        ok
    }

    pub(super) fn record_dock_transition(
        &mut self,
        text: &mut TextPainter<'_, '_>,
        frame: DockFrame,
    ) {
        let l = &self.layout;
        let b = &mut self.overlay_batch;
        let DockFrame {
            bounds,
            radius,
            expansion,
            press,
            offset,
            ..
        } = frame;
        if expansion == 0.0 {
            dock_shell(b, l, self.glass.texture(), press, 1.0);
            return;
        }

        b.fill(
            l.screen(),
            Color::rgb(color::SCRIM, glass::PANEL_SCRIM * expansion),
        );
        let remaining = 1.0 - expansion;
        dock_shadows(b, bounds, radius, l.density, remaining);
        overlay_shadow(b, bounds, radius, l.density, expansion);
        let outline = smooth_rect(bounds, radius, CONTINUOUS_CORNER * remaining);
        b.shape(
            bounds,
            &outline,
            Color::texture(1.0),
            self.overlay_glass.texture(),
        );
        rim(b, bounds, &outline, l.density, press * remaining, remaining);
        panel_rim(b, bounds, &outline, l.density, expansion);

        self.quick.draw(
            &mut self.settings_content,
            text,
            l,
            self.overlay_bounds,
            &self.clock,
            None,
        );
        self.settings_content.translate(0, offset);
    }

    pub(super) fn draw_dock_transition(&self, viewport: Size, frame: DockFrame) {
        let DockFrame {
            bounds,
            radius,
            expansion,
            ..
        } = frame;
        if expansion == 0.0 {
            self.dock_contents.draw(viewport, 0, UNIT_UV, 0.0, 1.0);
        } else {
            self.dock_contents
                .draw_clipped(viewport, bounds, radius, 1.0 - expansion);
            self.settings_content
                .draw_clipped(viewport, bounds, radius, expansion);
        }
    }

    pub(super) fn record_dock(&mut self, text: &mut TextPainter<'_, '_>, now: Millis) -> bool {
        let l = &self.layout;
        let p = l.panel;
        let motion = self.dock_frame();
        let press = motion.map_or_else(|| self.dock_press(), |frame| frame.press);
        let opacity = motion.map_or_else(|| self.dock_opacity(), |frame| 1.0 - frame.expansion);
        if opacity <= 0.0 {
            return true;
        }
        if motion.is_none() {
            dock_shell(&mut self.chrome, l, self.glass.texture(), press, opacity);
        }
        let b = &mut self.dock_contents;
        for i in (0..self.tiles.len())
            .filter(|&i| i as i32 != self.label_index)
            .chain(
                (self.label_index >= 0 && (self.label_index as usize) < self.tiles.len())
                    .then_some(self.label_index as usize),
            )
        {
            if !self.tile_painter.draw(
                b,
                text,
                &mut self.tiles[i],
                l.tile(i as i32),
                l.density,
                l.unit,
            ) {
                return false;
            }
        }
        let s = scale(press);
        b.scale(0, center(p), s.x, s.y);
        let offset = motion.map_or(Point::default(), |frame| frame.dock_offset);
        b.translate(0, offset);

        let shift = (self.focus_position.value - (self.tiles.len() - 1) as f32 / 2.0)
            * spec::FOCUS_STRIDE
            * l.unit;
        let cx = l.viewport.width as f32 / 2.0 + if l.rtl { -shift } else { shift };
        let age = (now - self.label_since) as f32;
        for (index, alpha) in [
            (
                self.old_label_index,
                1.0 - fast_out_slow_in(age / motion::DOCK_LABEL_OUT_MS),
            ),
            (
                self.label_index,
                fast_out_slow_in(age / motion::DOCK_LABEL_IN_MS as f32),
            ),
        ] {
            if let Some(tile) = self.tiles.get(index as usize)
                && alpha > 0.0
            {
                let img = text.get(&tile.label, typography::DOCK_LABEL);
                img.draw(
                    &mut self.chrome,
                    cx - img.w / 2.0 + offset.x,
                    p.y - l.px(spec::LABEL_BOTTOM_GAP) - (l.px(spec::LABEL_LINE_BOX) + img.h) / 2.0
                        + offset.y,
                    alpha * opacity,
                    1.0,
                );
            }
        }
        true
    }
}
