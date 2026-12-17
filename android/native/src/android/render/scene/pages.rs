use super::{Node, Scene, UNIT_UV, on};
use crate::android::render::{
    batch::{Batch, Color, alpha_stops},
    chrome::{ClockText, Layout, top_bar},
    glass::GlassParams,
    gpu,
    grid::Grid,
    home::{Millis, Page},
    panels::{EDITOR_LABELS, QuickSettings, SETTINGS_COUNT, draw_panel},
    text::{TextMode, TextPainter},
};
use crate::android::theme::{
    color,
    effects::{self, glass},
    layout::{library, panel, picker},
    motion, typography,
};
use crate::desktop::BlurMode;
use crate::geometry::{Point, Rect, Size, smooth_rect, wallpaper_region_uv};

const EMPTY_LIBRARY: &str = "应用库为空";
const PICKER_HINT: &str = "按方向键选择 · OK 放入 Dock · 返回键取消";

fn header(
    b: &mut Batch,
    t: &mut TextPainter<'_, '_>,
    l: &Layout,
    g: &Grid,
    title: &str,
    clock: &ClockText,
    glass: [u32; 2],
) {
    let img = t.get(
        title,
        if g.picker {
            typography::PICKER_TITLE
        } else {
            typography::LIBRARY_TITLE
        },
    );
    let x = l.px(if g.picker {
        picker::TITLE_START
    } else {
        library::TITLE_START
    });
    let y = l.px(if g.picker {
        picker::TITLE_TOP
    } else {
        library::TITLE_TOP
    });
    let align = |w| {
        if l.rtl {
            l.viewport.width as f32 - x - w
        } else {
            x
        }
    };
    img.draw(b, align(img.w), y, 1.0, 1.0);
    let counted;
    let label = if g.picker {
        PICKER_HINT
    } else if g.loaded {
        counted = format!("{} 个应用 · 长按 OK 管理 · 返回键回到桌面", g.items.len());
        &counted
    } else {
        "正在加载应用"
    };
    let subtitle = t.get(
        label,
        if g.picker {
            typography::PICKER_HINT
        } else {
            typography::LIBRARY_HINT
        },
    );
    subtitle.draw(
        b,
        align(subtitle.w),
        y + img.h
            + l.px(if g.picker {
                picker::SUBTITLE_GAP
            } else {
                library::SUBTITLE_GAP
            }),
        1.0,
        1.0,
    );
    if !g.picker {
        top_bar(b, t, &mut { *l }, clock, [1.0; 2], [0.0; 2], glass);
    }
}

fn grid_scissor(g: &Grid, l: &Layout, viewport: Size, shift: f32) -> Option<[u32; 4]> {
    let c = g.clip(l);
    let top = ((c.y + shift) as i32).clamp(0, viewport.height);
    let bottom = ((c.bottom() + shift) as i32).clamp(0, viewport.height);
    let height = (bottom - top).max(0);
    if height == 0 || viewport.width <= 0 {
        return None;
    }
    // GL's scissor origin is bottom-left; wgpu's is top-left. The GL rect
    // (0, H-bottom, w, bottom-top) is exactly (0, top, w, bottom-top) here.
    Some([0, top as u32, viewport.width as u32, height as u32])
}

fn draw_grid(b: &Batch, g: &Grid, l: &Layout, viewport: Size, shift: f32, alpha: f32) {
    let Some(scissor) = grid_scissor(g, l, viewport, shift) else {
        return;
    };
    gpu::record_batch_scissored_current(b, viewport, 0, UNIT_UV, shift, alpha, scissor);
}

pub(super) fn overlay_shadow(b: &mut Batch, bounds: Rect, radius: f32, density: f32, alpha: f32) {
    let path = smooth_rect(bounds, radius, 0.0);
    let shadow = effects::PANEL_SHADOW;
    b.shape(
        bounds,
        &path,
        Color::rgb(color::BLACK, effects::PANEL_CONTACT_SHADOW_ALPHA * alpha),
        0,
    );
    b.band(
        &path,
        Point::new(0.0, shadow.offset_y_dp * density),
        [0.0, shadow.spread_dp * density],
        |_| Color::rgb(color::BLACK, shadow.alpha * alpha),
        [1.0, 0.0],
    );
}

impl Scene {
    pub(super) fn overlay_glass_params(
        &self,
        bounds: Rect,
        quick: bool,
        blur_mode: BlurMode,
    ) -> GlassParams {
        let l = &self.layout;
        GlassParams {
            source: wallpaper_region_uv(self.image, l.viewport, bounds, self.wallpaper_zoom),
            previous: self.previous_wallpaper(bounds),
            size: Point::new(bounds.w, bounds.h),
            buffer: Size {
                width: bounds.w as i32,
                height: bounds.h as i32,
            },
            density: l.density,
            radius: l.px(panel::RADIUS),
            focus_x: if quick { self.quick.light_x.value } else { 0.0 },
            focus_y: if quick { self.quick.light_y.value } else { 0.0 },
            focus_alpha: on(quick),
            press: 0.0,
            blur_mode,
            // Panels cover bright wallpapers, so they wash darker than the
            // dock to keep white labels readable.
            dim: glass::PANEL_DIM,
        }
    }

    fn picker_title(&self) -> &'static str {
        if self.editor.inserting {
            "添加到 Dock"
        } else {
            "替换 Dock 图标"
        }
    }

    pub(super) fn step_pages(
        &mut self,
        t: &mut TextPainter<'_, '_>,
        dt: f32,
        now: Millis,
        blur_mode: BlurMode,
    ) -> bool {
        let layout = self.layout;
        let l = &layout;
        let mut changed = false;
        t.mode = TextMode::Page;
        if self.library > 0.0 || self.library_visible() {
            self.library_grid.top = l.px(library::GRID_TOP);
            self.library_grid.row_extra =
                l.px(library::GRID_LABEL_SPACE) + t.get("应用", typography::GRID_LABEL).h;
            changed |= self.library_grid.step(dt, now, l);
        }
        let page = self.home.page;
        let overlay = matches!(page, Page::Panel | Page::Menu | Page::Options);
        if overlay {
            self.shown_overlay = page;
        }
        t.mode = TextMode::Panel;
        if !self.step_dock_transition(t, dt, now, blur_mode) {
            return false;
        }
        if self.dock_transition.is_none() {
            changed |= self.overlay_alpha.step(
                on(overlay),
                dt,
                if page == Page::Home {
                    motion::OVERLAY_FADE_OUT
                } else {
                    motion::OVERLAY_FADE_IN
                },
            );
        }
        changed |= self.picker_alpha.step(
            on(page == Page::Picker),
            dt,
            if page == Page::Home {
                motion::PICKER_FADE_OUT
            } else {
                motion::OVERLAY_FADE_IN
            },
        );
        if !self.step_card_transition(t, now, blur_mode) {
            return false;
        }
        if self.overlay_alpha.value > 0.0
            && self.dock_transition.is_none()
            && self.card_transition.is_none()
        {
            let settings = self.shown_overlay == Page::Panel;
            let p = match self.shown_overlay {
                Page::Panel => self.quick.bounds(l, t, &self.clock),
                Page::Options => self.options.bounds(l, t),
                _ => self.editor.bounds(l, t),
            };
            self.overlay_bounds = p;
            if settings {
                changed |= self.quick.step(dt, l, p);
            }
            let params = self.overlay_glass_params(p, settings, blur_mode);
            if !self.overlay_glass.update(self.wallpaper, params) {
                return false;
            }
        }
        if self.picker_alpha.value > 0.0 {
            t.mode = TextMode::Panel;
            self.picker_grid.top = l.px(picker::GRID_TOP)
                + t.get(self.picker_title(), typography::PICKER_TITLE).h
                + t.get(PICKER_HINT, typography::PICKER_HINT).h;
            t.mode = TextMode::Page;
            self.picker_grid.row_extra =
                l.px(picker::GRID_LABEL_SPACE) + t.get("应用", typography::GRID_LABEL).h;
            changed |= self.picker_grid.step(dt, now, l);
        }
        t.mode = TextMode::Default;
        self.dirty |= changed;
        !t.env.exception_check().unwrap_or(true)
    }

    pub(super) fn record_pages(&mut self, t: &mut TextPainter<'_, '_>, now: Millis) -> bool {
        t.mode = TextMode::Page;
        for b in [
            &mut self.page_chrome,
            &mut self.grid_batch,
            &mut self.overlay_batch,
            &mut self.settings_content,
            &mut self.picker_batch,
            &mut self.picker_header,
        ] {
            b.clear();
        }
        let top_glass = [self.top_glass[0].texture(), self.top_glass[1].texture()];
        let l = &self.layout;
        if self.library > 0.0 || self.library_visible() {
            header(
                &mut self.page_chrome,
                t,
                l,
                &self.library_grid,
                "应用",
                &self.clock,
                top_glass,
            );
            if self.library_grid.loaded && self.library_grid.items.is_empty() {
                t.mode = TextMode::Panel;
                let empty = t.get(EMPTY_LIBRARY, typography::LIBRARY_EMPTY);
                empty.draw(
                    &mut self.page_chrome,
                    (l.viewport.width as f32 - empty.w) / 2.0,
                    (l.viewport.height as f32 - empty.h) / 2.0,
                    1.0,
                    1.0,
                );
                t.mode = TextMode::Page;
            }
            if !self
                .library_grid
                .draw(&mut self.grid_batch, t, &mut self.grid_painter, l, now)
            {
                return false;
            }
        }
        t.mode = TextMode::Panel;
        if let Some(frame) = self.dock_frame() {
            self.record_dock_transition(t, frame);
        } else if self.card_transition.is_some() {
            self.record_card_transition(t);
        } else if self.overlay_alpha.value > 0.0 {
            let l = &self.layout;
            let b = &mut self.overlay_batch;
            if self.shown_overlay != Page::Options || !self.options.wallpaper_preview {
                b.fill(l.screen(), Color::rgb(color::SCRIM, glass::PANEL_SCRIM));
            }
            let p = self.overlay_bounds;
            let radius = l.px(panel::RADIUS);
            overlay_shadow(b, p, radius, l.density, 1.0);
            draw_panel(b, p, radius, l.density, self.overlay_glass.texture());
            match self.shown_overlay {
                Page::Panel => self.quick.draw(b, t, l, p, &self.clock, None),
                Page::Options => self.options.draw(b, t, l, p, None),
                _ => self.editor.draw(b, t, l, p),
            }
        }
        if self.picker_alpha.value > 0.0 {
            let l = &self.layout;
            let title = self.picker_title();
            t.mode = TextMode::Panel;
            self.picker_grid.picker = true;
            let b = &mut self.picker_header;
            b.fill(l.screen(), Color::rgb(color::SCRIM, color::PICKER_SCRIM));
            b.gradient(
                l.screen(),
                true,
                &alpha_stops(color::SCRIM, color::PICKER_GRADIENT, 1.0),
            );
            header(b, t, l, &self.picker_grid, title, &self.clock, top_glass);
            t.mode = TextMode::Page;
            if !self
                .picker_grid
                .draw(&mut self.picker_batch, t, &mut self.grid_painter, l, now)
            {
                return false;
            }
        }
        for b in [
            &mut self.page_chrome,
            &mut self.grid_batch,
            &mut self.overlay_batch,
            &mut self.settings_content,
            &mut self.picker_header,
            &mut self.picker_batch,
        ] {
            b.upload();
        }
        t.mode = TextMode::Default;
        !t.env.exception_check().unwrap_or(true)
    }

    pub(super) fn draw_pages(&self, viewport: Size) {
        if self.page_slide.value > 0.0 {
            let shift = (1.0 - self.page_slide.value) * viewport.height as f32;
            self.page_chrome.draw(viewport, 0, UNIT_UV, shift, 1.0);
            draw_grid(
                &self.grid_batch,
                &self.library_grid,
                &self.layout,
                viewport,
                shift,
                1.0,
            );
        }
        if self.overlay_alpha.value > 0.0 {
            self.overlay_batch
                .draw(viewport, 0, UNIT_UV, 0.0, self.overlay_alpha.value);
            if let Some(frame) = self.dock_frame() {
                self.draw_dock_transition(viewport, frame);
            } else {
                self.draw_card_transition(viewport);
            }
        }
        if self.picker_alpha.value > 0.0 {
            self.picker_header
                .draw(viewport, 0, UNIT_UV, 0.0, self.picker_alpha.value);
            draw_grid(
                &self.picker_batch,
                &self.picker_grid,
                &self.layout,
                viewport,
                0.0,
                self.picker_alpha.value,
            );
        }
    }

    pub(super) fn page_nodes(&self) -> Vec<Node> {
        let mut nodes = Vec::new();
        let l = &self.layout;
        match self.home.page {
            Page::Library | Page::Picker => {
                let library = self.home.page == Page::Library;
                let g = if library {
                    &self.library_grid
                } else {
                    &self.picker_grid
                };
                let clip = g.clip(l);
                nodes.push(Node::new(
                    100,
                    if library {
                        "应用"
                    } else {
                        self.picker_title()
                    },
                    Rect::new(0.0, 0.0, l.viewport.width as f32, clip.y),
                    false,
                    false,
                    false,
                ));
                if library && g.loaded && g.items.is_empty() {
                    let (w, h) = (l.px(library::EMPTY_WIDTH), l.px(library::EMPTY_HEIGHT));
                    nodes.push(Node::new(
                        99,
                        EMPTY_LIBRARY,
                        Rect::new(
                            (l.viewport.width as f32 - w) * 0.5,
                            (l.viewport.height as f32 - h) * 0.5,
                            w,
                            h,
                        ),
                        false,
                        false,
                        false,
                    ));
                }
                for i in g.visible_range(l) {
                    let r = g.hit_bounds(i, l);
                    if r.h > 0.0 {
                        nodes.push(Node::new(
                            101 + i,
                            &g.items[i as usize].tile.label,
                            r,
                            true,
                            library,
                            i == g.index,
                        ));
                    }
                }
            }
            Page::Panel => {
                let p = self.overlay_bounds;
                for i in 0..SETTINGS_COUNT {
                    let label = format!(
                        "{} {}",
                        QuickSettings::label(i),
                        self.quick.data.subtitles[i as usize]
                    );
                    nodes.push(Node::new(
                        100 + i,
                        label,
                        self.quick.tile(l, p, i),
                        true,
                        false,
                        i == self.quick.index,
                    ));
                }
                if self.quick.data.stage != 0 {
                    let strip = self.quick.status_rect(l, p);
                    nodes.push(Node::new(
                        110,
                        &self.quick.data.detail,
                        strip,
                        false,
                        false,
                        false,
                    ));
                }
            }
            Page::Menu => {
                for (i, label) in EDITOR_LABELS.into_iter().enumerate() {
                    nodes.push(Node::new(
                        100 + i as i32,
                        label,
                        self.editor.row(i),
                        self.editor.enabled[i],
                        false,
                        self.editor.enabled[i] && i as i32 == self.editor.index,
                    ));
                }
            }
            Page::Options => {
                let options = &self.options;
                nodes.push(Node::new(
                    90,
                    &options.title,
                    self.overlay_bounds,
                    false,
                    false,
                    false,
                ));
                for i in
                    options.first..(options.first + options.shown).min(options.rows.len() as i32)
                {
                    let entry = &options.rows[i as usize];
                    let title = if entry.detail.is_empty() {
                        entry.label.clone()
                    } else {
                        format!("{} {}", entry.label, entry.detail)
                    };
                    nodes.push(Node::new(
                        100 + i,
                        title,
                        options.row(i),
                        entry.enabled,
                        false,
                        entry.enabled && options.index == i,
                    ));
                }
            }
            Page::Home => {}
        }
        nodes
    }
}
