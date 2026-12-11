mod dock;
mod input;
mod pages;
mod settings;
mod topbar;
mod wallpaper;

use super::{
    anim::{Spring, Tween},
    batch::{Batch, Color, alpha_stops, sample},
    chrome::{self, ClockText, DEFAULT_HINT, Greeting, Layout},
    gl,
    glass::{Glass, GlassPrograms},
    grid::Grid,
    home::{Action, Home, Millis, Page, Row, Target},
    panels::{DockEditor, OptionsPanel, QuickSettings},
    shader,
    text::TextPainter,
    tile::{Tile, TileKind, TilePainter, TileProgram},
};
use crate::android::theme::{color, effects, layout::CONTINUOUS_CORNER, motion};
use crate::desktop::BlurMode;
use crate::geometry::{Edge, Point, Rect, Size, smooth_rect, wallpaper_uv};
use dock::DockTransition;
use settings::{CardTransition, DeferredSettingsInput};
use std::ffi::CStr;
use wallpaper::WallpaperTransition;

const UNIT_UV: Rect = Rect::new(0.0, 0.0, 1.0, 1.0);

pub struct Node {
    pub id: i32,
    pub label: String,
    pub bounds: Rect,
    pub clickable: bool,
    pub editable: bool,
    pub selected: bool,
}

impl Node {
    pub fn new(
        id: i32,
        label: impl Into<String>,
        bounds: Rect,
        clickable: bool,
        editable: bool,
        selected: bool,
    ) -> Self {
        Self {
            id,
            label: label.into(),
            bounds,
            clickable,
            editable,
            selected,
        }
    }
}

pub struct Scene {
    pub home: Home,
    pub clock: ClockText,
    pub library_grid: Grid,
    pub picker_grid: Grid,
    pub quick: QuickSettings,
    pub options: OptionsPanel,
    pub layout_version: i32,
    pub dirty: bool,
    action_index: i32,
    editor: DockEditor,
    shown_overlay: Page,
    page_slide: Tween,
    overlay_alpha: Tween,
    picker_alpha: Tween,
    overlay_bounds: Rect,
    card_transition: Option<CardTransition>,
    dock_transition: Option<DockTransition>,
    settings_scroll: Vec<i32>,
    deferred_settings_input: Option<DeferredSettingsInput>,
    busy: bool,
    dragging: bool,
    dark_clock: bool,
    held_key: i32,
    touch_index: i32,
    touch_y: f32,
    held_at: Millis,
    previous: Millis,
    label_since: Millis,
    wallpaper_start: Millis,
    label_index: i32,
    old_label_index: i32,
    was_showing_home: bool,
    ambient_locked: bool,
    label_animating: bool,
    last_page: Page,
    library: f32,
    focus_position: Spring,
    press: Spring,
    top_scale: [Spring; 2],
    top_ring: [Spring; 2],
    focus_light: Tween,
    hint: Tween,
    row_dim: Tween,
    ambient_alpha: Tween,
    layout: Layout,
    greeting: Greeting,
    image: Size,
    wallpaper: u32,
    wallpaper_transition: Option<WallpaperTransition>,
    wallpaper_zoom: f32,
    background: Batch,
    chrome: Batch,
    dock_contents: Batch,
    ambient: Batch,
    page_chrome: Batch,
    grid_batch: Batch,
    overlay_batch: Batch,
    settings_content: Batch,
    picker_batch: Batch,
    picker_header: Batch,
    glass: Glass,
    overlay_glass: Glass,
    parent_glass: Glass,
    top_glass: [Glass; 2],
    tile_painter: TilePainter,
    grid_painter: TilePainter,
    tiles: Vec<Tile>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            home: Home::default(),
            clock: ClockText::default(),
            library_grid: Grid::new(false),
            picker_grid: Grid::new(true),
            quick: QuickSettings::default(),
            options: OptionsPanel::default(),
            layout_version: 0,
            dirty: true,
            action_index: 0,
            editor: DockEditor::default(),
            shown_overlay: Page::Home,
            page_slide: Tween::default(),
            overlay_alpha: Tween::default(),
            picker_alpha: Tween::default(),
            overlay_bounds: Rect::default(),
            card_transition: None,
            dock_transition: None,
            settings_scroll: Vec::new(),
            deferred_settings_input: None,
            busy: false,
            dragging: false,
            dark_clock: false,
            held_key: -1,
            touch_index: -2,
            touch_y: 0.0,
            held_at: 0,
            previous: -1,
            label_since: -1000,
            wallpaper_start: -1,
            label_index: -1,
            old_label_index: -1,
            was_showing_home: false,
            ambient_locked: false,
            label_animating: false,
            last_page: Page::Home,
            library: 0.0,
            focus_position: Spring::default(),
            press: Spring::default(),
            top_scale: [Spring::at(1.0); 2],
            top_ring: [Spring::default(); 2],
            focus_light: Tween::default(),
            hint: Tween::default(),
            row_dim: Tween::default(),
            ambient_alpha: Tween::default(),
            layout: Layout::default(),
            greeting: Greeting::default(),
            image: Size::default(),
            wallpaper: 0,
            wallpaper_transition: None,
            wallpaper_zoom: 1.02,
            background: Batch::default(),
            chrome: Batch::default(),
            dock_contents: Batch::default(),
            ambient: Batch::default(),
            page_chrome: Batch::default(),
            grid_batch: Batch::default(),
            overlay_batch: Batch::default(),
            settings_content: Batch::default(),
            picker_batch: Batch::default(),
            picker_header: Batch::default(),
            glass: Glass::default(),
            overlay_glass: Glass::default(),
            parent_glass: Glass::default(),
            top_glass: [Glass::default(), Glass::default()],
            tile_painter: TilePainter::default(),
            grid_painter: TilePainter::default(),
            tiles: Vec::new(),
        }
    }
}

fn screen_scrim(batch: &mut Batch, screen: Rect, opacity: f32) {
    batch.gradient(
        screen,
        true,
        &alpha_stops(color::SCRIM, color::HOME_VERTICAL_SCRIM, opacity),
    );
    batch.gradient(
        screen,
        false,
        &alpha_stops(color::SCRIM, color::HOME_HORIZONTAL_SCRIM, opacity),
    );
}

fn shadow(batch: &mut Batch, mut bounds: Rect, radius: f32, drop: f32, spread: f32, opacity: f32) {
    bounds.y += drop;
    let outline = smooth_rect(bounds, radius, CONTINUOUS_CORNER);
    let black = Color::rgb(color::BLACK, opacity);
    batch.shape(bounds, &outline, black, 0);
    let origin = Point::default();
    for pair in effects::SHADOW_FALLOFF.windows(2) {
        let [(inner, inner_alpha), (outer, outer_alpha)] = [pair[0], pair[1]];
        batch.band(
            &outline,
            origin,
            [inner * spread, outer * spread],
            |_| black,
            [inner_alpha, outer_alpha],
        );
    }
}

pub(super) fn rim(
    batch: &mut Batch,
    r: Rect,
    path: &[Edge],
    density: f32,
    press: f32,
    opacity: f32,
) {
    // Split vertical edges at the two internal gradient stops.
    let mut colors = effects::GLASS_RIM;
    colors[0].1 += effects::GLASS_RIM_PRESS * press;
    let stops = alpha_stops(color::WHITE, colors, opacity);
    let first = colors[1].0;
    let second = colors[2].0;
    let mut expanded = Vec::new();
    for (i, &a) in path.iter().enumerate() {
        let b = path[(i + 1) % path.len()];
        expanded.push(a);
        let stops = if b.point.y > a.point.y {
            [first, second]
        } else {
            [second, first]
        };
        for stop in stops {
            let y = r.y + stop * r.h;
            if y <= a.point.y.min(b.point.y) || y >= a.point.y.max(b.point.y) {
                continue;
            }
            let t = (y - a.point.y) / (b.point.y - a.point.y);
            expanded.push(Edge {
                point: a.point + (b.point - a.point) * t,
                normal: a.normal + (b.normal - a.normal) * t,
            });
        }
    }
    let paint = |p: Point| sample(&stops, (p.y - r.y) / r.h);
    let width = effects::GLASS_RIM_WIDTH_DP * density;
    let c = width.min(1.0);
    let (inner, outer) = (-width - 0.5, 0.5);
    let origin = Point::default();
    batch.band(&expanded, origin, [inner, inner + c], paint, [0.0, c]);
    batch.band(&expanded, origin, [inner + c, outer - c], paint, [c; 2]);
    batch.band(&expanded, origin, [outer - c, outer], paint, [c, 0.0]);
}

fn on(active: bool) -> f32 {
    if active { 1.0 } else { 0.0 }
}

impl Scene {
    pub fn init(&mut self, image: Size, stride: usize, rgba: &[u8], sdk: i32) -> bool {
        let mut major = 0;
        unsafe {
            let version = gl::GetString(gl::VERSION).cast::<std::ffi::c_char>();
            let version = if version.is_null() {
                "(none)".into()
            } else {
                CStr::from_ptr(version).to_string_lossy()
            };
            shader::log(false, &format!("GL_VERSION: {version}"));
            gl::GetIntegerv(gl::MAJOR_VERSION, &mut major);
        }
        if major < 3 || image.width <= 0 || image.height <= 0 {
            return false;
        }

        // EGL releases old names. Keep input state and rebuild textures in the new context.
        for batch in [
            &mut self.background,
            &mut self.chrome,
            &mut self.dock_contents,
            &mut self.ambient,
            &mut self.page_chrome,
            &mut self.grid_batch,
            &mut self.overlay_batch,
            &mut self.settings_content,
            &mut self.picker_batch,
            &mut self.picker_header,
        ] {
            *batch = Batch::default();
        }
        self.card_transition = None;
        self.dock_transition = None;
        self.deferred_settings_input = None;
        self.library_grid.context_lost();
        self.picker_grid.context_lost();
        self.tiles.clear();
        self.layout = Layout::default();
        self.previous = -1;
        self.dirty = true;
        self.wallpaper = 0;
        self.wallpaper_transition = None;
        self.options.cover = 0;
        if !self.wallpaper(image, stride, rgba, false) || !self.background.init(None) {
            return false;
        }
        for batch in [
            &mut self.chrome,
            &mut self.dock_contents,
            &mut self.ambient,
            &mut self.page_chrome,
            &mut self.grid_batch,
            &mut self.overlay_batch,
            &mut self.settings_content,
            &mut self.picker_batch,
            &mut self.picker_header,
        ] {
            if !batch.init(Some(&self.background)) {
                return false;
            }
        }
        let Some(glass) = GlassPrograms::create(sdk) else {
            return false;
        };
        let Some(tile) = TileProgram::create() else {
            return false;
        };
        self.glass = Glass::new(glass);
        self.overlay_glass = Glass::new(glass);
        self.parent_glass = Glass::new(glass);
        self.top_glass = [Glass::new(glass), Glass::new(glass)];
        self.tile_painter = TilePainter::new(tile);
        self.grid_painter = TilePainter::new(tile);
        true
    }

    pub fn wallpaper(&mut self, image: Size, stride: usize, rgba: &[u8], crossfade: bool) -> bool {
        let mut limit = 0;
        unsafe { gl::GetIntegerv(gl::MAX_TEXTURE_SIZE, &mut limit) };
        if image.width <= 0 || image.height <= 0 || image.width > limit || image.height > limit {
            return false;
        }
        let texture = shader::texture_rgba(image, stride, rgba);
        if !shader::check("upload wallpaper") || texture == 0 {
            shader::delete_textures(&[texture]);
            return false;
        }
        self.replace_wallpaper(texture, image, crossfade);
        true
    }

    pub fn ambient(&mut self, seconds: i32, dark: bool) {
        self.home.idle_delay = i64::from(seconds) * 1000;
        self.dark_clock = dark;
        self.dirty = true;
    }

    pub fn set_tiles(&mut self, tiles: Vec<Tile>) {
        for tile in &mut self.tiles {
            tile.release();
        }
        self.tiles = tiles;
        self.home.slots(self.tiles.len() as i32);
        if self.home.page == Page::Menu {
            self.editor.slot = self
                .editor
                .slot
                .clamp(0, (self.tiles.len() as i32 - 1).max(0));
            if let Some(tile) = self.tiles.get(self.editor.slot as usize) {
                self.editor.configure(
                    self.tiles.len() as i32,
                    tile.kind == TileKind::Library,
                    &tile.label,
                );
            }
        }
        self.dirty = true;
    }

    pub fn changed_text(&mut self, rtl: bool) {
        self.layout.rtl = rtl;
        self.library_grid.changed_text();
        self.picker_grid.changed_text();
        for tile in &mut self.tiles {
            tile.baked_lift = -1.0;
        }
        self.dirty = true;
    }

    fn step(&mut self, dt: f32, now: Millis, hint: bool) -> bool {
        let mut changed = self
            .greeting
            .update(self.clock.hour, now, self.previous < 0);
        let selected = if self.home.focus.row == Row::Dock {
            self.home.dock_index
        } else {
            -1
        };
        if selected != self.label_index {
            self.old_label_index = self.label_index;
            self.label_index = selected;
            self.label_since = now;
            changed = true;
        }
        if now - self.label_since <= motion::DOCK_LABEL_SETTLE_MS || self.label_animating {
            self.label_animating = now - self.label_since < motion::DOCK_LABEL_IN_MS;
            changed = true;
        }
        changed |= self
            .focus_position
            .step(selected.max(0) as f32, dt, motion::FOCUS_POSITION);
        changed |= self
            .focus_light
            .step(on(selected >= 0), dt, motion::FOCUS_LIGHT_FADE);
        changed |= self
            .press
            .step(on(self.home.pressed()), dt, motion::DOCK_PRESS);
        changed |= self.row_dim.step(
            if self.home.focus.row == Row::Canvas {
                0.0
            } else {
                color::HOME_FOCUS_SCRIM
            },
            dt,
            motion::HOME_SCRIM_FADE,
        );
        let hint = hint && !self.home.ambient;
        changed |= self.hint.step(
            on(hint),
            dt,
            if hint {
                motion::DEFAULT_HINT_FADE_IN
            } else {
                motion::DEFAULT_HINT_FADE_OUT
            },
        );
        changed |= self.ambient_alpha.step(
            on(self.home.ambient),
            dt,
            if self.home.ambient {
                motion::AMBIENT_FADE_IN
            } else {
                motion::AMBIENT_FADE_OUT
            },
        );
        if self.home.ambient {
            self.ambient_locked = self.home.locked;
        }
        for i in 0..2 {
            let focus = self.home.page == Page::Home
                && self.home.focus == Target::new(Row::TopBar, i as i32);
            changed |= self.top_scale[i].step(
                if focus { motion::TOP_FOCUS_SCALE } else { 1.0 },
                dt,
                motion::FOCUS_SCALE,
            );
            changed |= self.top_ring[i].step(
                if focus { color::STRONG_FOCUS_RING } else { 0.0 },
                dt,
                motion::FOCUS_RING,
            );
        }
        for (i, tile) in self.tiles.iter_mut().enumerate() {
            let focus = selected == i as i32;
            let nudge = if focus && now - self.home.nudge_at < motion::TILE_NUDGE_MS {
                self.home.nudge_direction
            } else {
                0
            };
            changed |= tile.animate(self.home.page == Page::Home && focus, nudge, dt);
        }
        changed
    }

    fn record_background(&mut self, screen: Rect, library: f32) {
        self.background.clear();
        self.background
            .rect(screen, Color::texture(1.0), self.wallpaper);
        self.record_previous_wallpaper(screen);
        let b = &mut self.background;
        screen_scrim(b, screen, 1.0 - library);
        b.fill(
            screen,
            Color::rgb(color::SCRIM, self.row_dim.value * (1.0 - library)),
        );
        if library > 0.0 {
            let [x, y] = effects::LIBRARY_GLOW_CENTER;
            let center = Point::new(screen.w * x, screen.h * y);
            let radius = screen.w * effects::LIBRARY_GLOW_RADIUS;
            let bloom = Rect::new(
                center.x - radius,
                center.y - radius,
                2.0 * radius,
                2.0 * radius,
            );
            b.paint_shape(
                bloom,
                &smooth_rect(bloom, radius, 0.0),
                |p| {
                    let distance = (p - center).length() / radius;
                    Color::rgb(
                        color::ACCENT,
                        color::LIBRARY_GLOW_ALPHA * library * (1.0 - distance).max(0.0),
                    )
                },
                0,
            );
            b.gradient(
                screen,
                true,
                &alpha_stops(color::SCRIM, color::LIBRARY_SCRIM, library),
            );
        }
        b.upload();
    }

    fn record_home(
        &mut self,
        text: &mut TextPainter<'_, '_>,
        now: Millis,
        show_home: bool,
    ) -> bool {
        let screen = self.layout.screen();
        self.record_background(screen, self.library);
        self.chrome.clear();
        self.dock_contents.clear();
        if show_home {
            self.greeting
                .draw(&mut self.chrome, text, &mut self.layout, now);
            chrome::top_bar(
                &mut self.chrome,
                text,
                &mut self.layout,
                &self.clock,
                self.top_scale.map(|s| s.value),
                self.top_ring.map(|s| s.value),
                [self.top_glass[0].texture(), self.top_glass[1].texture()],
            );
            chrome::default_hint(&mut self.chrome, text, &mut self.layout, self.hint.value);
            if !self.tiles.is_empty() && !self.record_dock(text, now) {
                return false;
            }
        }
        self.chrome.upload();
        self.dock_contents.upload();
        self.ambient.clear();
        if self.ambient_alpha.value > 0.0 {
            // The emulator's host GLES path drops the first run of this batch.
            // Reserve it with an invisible quad from another texture so the
            // ambient background keeps its own draw.
            let guard = if self.dark_clock { self.wallpaper } else { 0 };
            self.ambient.rect(
                Rect::new(0.0, 0.0, 0.0, 0.0),
                Color::rgb(color::WHITE, 0.0),
                guard,
            );
            if self.dark_clock {
                self.ambient.fill(screen, Color::rgb(color::BLACK, 1.0));
            } else {
                self.ambient
                    .rect(screen, Color::texture(1.0), self.wallpaper);
                self.ambient.gradient(
                    screen,
                    true,
                    &alpha_stops(color::BLACK, color::AMBIENT_SCRIM, 1.0),
                );
            }
            chrome::ambient_clock(
                &mut self.ambient,
                text,
                &self.layout,
                &self.clock,
                self.ambient_locked,
                if self.dark_clock {
                    color::DARK_CLOCK_ALPHA
                } else {
                    1.0
                },
            );
        }
        self.ambient.upload();
        !text.env.exception_check().unwrap_or(true) && shader::check("record home")
    }

    pub fn frame(
        &mut self,
        text: &mut TextPainter<'_, '_>,
        viewport: Size,
        density: f32,
        blur_mode: BlurMode,
        hint: bool,
        now: Millis,
    ) -> bool {
        if viewport.width <= 0 || viewport.height <= 0 || density <= 0.0 {
            return true;
        }
        self.step_wallpaper_transition(now);
        if self.wallpaper_start < 0 || now < self.wallpaper_start {
            self.wallpaper_start = now;
        }
        let phase = ((now - self.wallpaper_start) as f64 / motion::WALLPAPER_ZOOM_CYCLE_MS) % 2.0;
        self.wallpaper_zoom = (f64::from(motion::WALLPAPER_ZOOM)
            + f64::from(motion::WALLPAPER_ZOOM_RANGE) * (1.0 - (1.0 - phase).abs()))
            as f32;
        let dt = if self.previous < 0 {
            0.0
        } else {
            ((now - self.previous) as f32 / 1000.0).max(0.0)
        };
        let sliding = self
            .page_slide
            .step(on(self.library_visible()), dt, motion::PAGE_SLIDE);
        let library = self.page_slide.value;
        if self.home.page == Page::Home && matches!(self.last_page, Page::Picker | Page::Library) {
            self.greeting = Greeting::default();
        }
        let mut rebuild = self.step(dt, now, hint)
            || self.dirty
            || sliding
            || library != self.library
            || viewport != self.layout.viewport
            || density != self.layout.density;
        self.previous = now;
        self.library = library;
        if rebuild {
            self.layout
                .resize(viewport, density, self.tiles.len() as i32);
        }
        text.ui_scale = self.layout.ui_scale;
        if !self.step_pages(text, dt, now, blur_mode) {
            return false;
        }
        rebuild |= self.dirty;
        let desktop_visible = self.ambient_alpha.value < 1.0;
        let show_home = library < 1.0 && desktop_visible;
        let home_alpha = 1.0 - self.picker_alpha.value;
        let chrome_alpha = home_alpha * (1.0 - self.settings_opacity());
        if desktop_visible
            && (library > 0.0 || chrome_alpha > 0.0)
            && !self.prepare_top_glass(text, show_home, blur_mode)
        {
            return false;
        }
        let dock_opacity = self.dock_opacity();
        if show_home
            && !self.tiles.is_empty()
            && dock_opacity > 0.0
            && !self.prepare_dock_glass(self.dock_press(), blur_mode)
        {
            return false;
        }
        rebuild |= show_home != self.was_showing_home || self.home.page != self.last_page;
        self.was_showing_home = show_home;
        self.last_page = self.home.page;
        if rebuild {
            self.layout_version = self.layout_version.wrapping_add(1);
            self.dirty = false;
            text.cache.trim();
            if !self.record_pages(text, now) || !self.record_home(text, now, show_home) {
                return false;
            }
        }
        if desktop_visible {
            self.background.draw(
                viewport,
                self.wallpaper,
                wallpaper_uv(self.image, viewport, self.wallpaper_zoom),
                0.0,
                1.0,
            );
            if show_home {
                let shift = -library * viewport.height as f32;
                self.chrome.draw(viewport, 0, UNIT_UV, shift, chrome_alpha);
                self.dock_contents
                    .draw(viewport, 0, UNIT_UV, shift, dock_opacity * home_alpha);
            }
            self.draw_pages(viewport);
        }
        if self.ambient_alpha.value > 0.0 {
            let age = (now - self.home.ambient_since).max(0) as f64;
            let phase = ((age / motion::AMBIENT_ZOOM_CYCLE_MS) % 2.0) as f32;
            let zoom =
                motion::WALLPAPER_ZOOM + motion::AMBIENT_ZOOM_RANGE * (1.0 - (1.0 - phase).abs());
            self.ambient.draw(
                viewport,
                self.wallpaper,
                wallpaper_uv(self.image, viewport, zoom),
                0.0,
                self.ambient_alpha.value,
            );
        }
        true
    }

    pub fn nodes(&self) -> Vec<Node> {
        if self.home.page != Page::Home {
            return self.page_nodes();
        }
        let l = &self.layout;
        let h = &self.home;
        if h.ambient {
            let prompt = if h.locked {
                "已锁定 · 按任意键解锁"
            } else {
                "按任意键继续"
            };
            return vec![Node::new(
                0,
                format!("{} {} {prompt}", self.clock.top, self.clock.date),
                l.screen(),
                true,
                false,
                false,
            )];
        }
        let mut nodes = vec![
            Node::new(
                1,
                self.greeting.description(),
                l.greeting_bounds,
                false,
                false,
                false,
            ),
            Node::new(
                2,
                &self.clock.top,
                l.clock,
                true,
                false,
                h.focus == Target::new(Row::TopBar, 0),
            ),
            Node::new(
                3,
                "设置",
                l.badge,
                true,
                false,
                h.focus == Target::new(Row::TopBar, 1),
            ),
        ];
        if self.hint.target() > 0.0 {
            nodes.push(Node::new(
                4,
                DEFAULT_HINT,
                l.hint_bounds,
                false,
                false,
                false,
            ));
        }
        for (i, tile) in self.tiles.iter().enumerate() {
            let i = i as i32;
            nodes.push(Node::new(
                5 + i,
                &tile.label,
                l.tile(i),
                true,
                true,
                h.focus == Target::new(Row::Dock, i),
            ));
        }
        nodes
    }

    pub fn reply(&self, action: Action) -> i32 {
        let slot = if matches!(action, Action::Insert | Action::Replace) {
            (self.editor.slot & 7) << 25
        } else {
            0
        };
        action as i32 | (self.action_index << 8) | (i32::from(self.home.ambient) << 24) | slot
    }

    pub fn frame_reply(&mut self, action: Action) -> i32 {
        const STATIC_CLOCK: i32 = 1 << 28;
        let reply = self.reply(action);
        if self.home.page == Page::Home
            && self.home.ambient
            && self.dark_clock
            && self.ambient_alpha.value == 1.0
            && self.wallpaper_transition.is_none()
        {
            // The next frame can be a minute away. Start a wake animation at its first frame.
            self.previous = -1;
            reply | STATIC_CLOCK
        } else {
            reply
        }
    }
}
