use super::{
    anim::{Spring, Tween, fast_out_slow_in},
    batch::{Batch, Color},
    chrome::{Layout, contains},
    home::{DOWN, LEFT, Millis, RIGHT, UP},
    shader,
    text::TextPainter,
    tile::{Tile, TilePainter},
};
use crate::android::theme::{
    color,
    layout::{TILE_ASPECT, grid as spec},
    motion, typography,
};
use crate::geometry::{Rect, smooth_rect};
use jni::JNIEnv;
use jni::objects::GlobalRef;
use std::ops::Range;

pub use spec::COLUMNS;

pub fn upload_cover(env: &mut JNIEnv<'_>, path: &str) -> jni::errors::Result<u32> {
    if path.is_empty() {
        return Ok(0);
    }
    env.with_local_frame(8, |env| {
        let path = env.new_string(path)?;
        let bitmap = env
            .call_static_method(
                "com/hydrogen/launcher/render/NativeTile",
                "decodeCover",
                "(Ljava/lang/String;)Landroid/graphics/Bitmap;",
                &[(&path).into()],
            )?
            .l()?;
        let texture = shader::upload_bitmap(env, &bitmap);
        if texture != 0 && !shader::check("upload custom cover") {
            shader::delete_textures(&[texture]);
            return Ok(0);
        }
        Ok(texture)
    })
}

pub struct GridItem {
    pub tile: Tile,
    pub key: String,
    pub cover: String,
    pub back: Option<GlobalRef>,
    pub fore: Option<GlobalRef>,
    custom_cover: bool,
    cover_tried: bool,
    label_drop: Spring,
    label_alpha: Spring,
    caret: Spring,
    push_y: Spring,
}

impl GridItem {
    pub fn new(
        tile: Tile,
        key: String,
        cover: String,
        back: Option<GlobalRef>,
        fore: Option<GlobalRef>,
    ) -> Self {
        Self {
            tile,
            key,
            cover,
            back,
            fore,
            custom_cover: false,
            cover_tried: false,
            label_drop: Spring::default(),
            label_alpha: Spring::at(color::GRID_LABEL_IDLE),
            caret: Spring::default(),
            push_y: Spring::default(),
        }
    }

    fn reset_animation(&mut self) {
        self.tile.reset_animation();
        self.label_drop = Spring::default();
        self.caret = Spring::default();
        self.push_y = Spring::default();
        self.label_alpha = Spring::at(color::GRID_LABEL_IDLE);
    }

    fn forget_textures(&mut self) {
        self.tile.forget_context();
        self.cover_tried = false;
        self.custom_cover = false;
    }

    fn upload(&mut self, env: &mut JNIEnv<'_>) -> bool {
        if !self.cover_tried {
            self.cover_tried = true;
            self.tile.back = upload_cover(env, &self.cover).unwrap_or(0);
            self.custom_cover = self.tile.back != 0;
        }
        if self.custom_cover {
            return true;
        }
        let load_bitmap = |texture: &mut u32, bitmap: Option<&GlobalRef>| {
            let Some(bitmap) = bitmap.map(GlobalRef::as_obj) else {
                return true;
            };
            if *texture == 0 {
                *texture = shader::upload_bitmap(env, bitmap);
            }
            *texture != 0
        };
        load_bitmap(&mut self.tile.back, self.back.as_ref())
            && load_bitmap(&mut self.tile.fore, self.fore.as_ref())
    }
}

pub struct Grid {
    pub items: Vec<GridItem>,
    pub index: i32,
    pub top: f32,
    pub row_extra: f32,
    pub picker: bool,
    pub loaded: bool,
    resident: Range<usize>,
    entrance_start: Millis,
    entrance_end: i32,
    scroll: Tween,
    scroll_target: f32,
    reveal_selection: bool,
    nudge_x: i32,
    nudge_y: i32,
    nudge_at: Millis,
}

impl Grid {
    pub fn new(picker: bool) -> Self {
        Self {
            items: Vec::new(),
            index: 0,
            top: 0.0,
            row_extra: 0.0,
            picker,
            loaded: false,
            resident: 0..0,
            entrance_start: 0,
            entrance_end: -1,
            scroll: Tween::default(),
            scroll_target: 0.0,
            reveal_selection: false,
            nudge_x: 0,
            nudge_y: 0,
            nudge_at: -1000,
        }
    }

    pub fn replace(&mut self, items: Vec<GridItem>) {
        let old_key = self.items.get(self.index as usize).map(|item| &item.key);
        let selected = old_key
            .filter(|key| !key.is_empty())
            .and_then(|key| items.iter().position(|item| item.key == *key));
        for item in &mut self.items[self.resident.clone()] {
            item.tile.release();
        }
        self.resident = 0..0;
        self.index = selected.map_or_else(
            || self.index.clamp(0, (items.len() as i32 - 1).max(0)),
            |i| i as i32,
        );
        self.items = items;
        self.reveal_selection = !self.items.is_empty();
    }

    pub fn reset(&mut self) {
        self.index = 0;
        self.reveal_selection = false;
        self.snap_scroll(0.0);
        self.entrance_end = -1;
        for item in &mut self.items[self.resident.clone()] {
            item.reset_animation();
        }
    }

    pub fn context_lost(&mut self) {
        for item in &mut self.items {
            item.forget_textures();
        }
    }

    pub fn changed_text(&mut self) {
        for item in &mut self.items {
            item.tile.baked_lift = -1.0;
        }
    }

    pub fn clip(&self, l: &Layout) -> Rect {
        Rect::new(
            0.0,
            self.top,
            l.viewport.width as f32,
            l.viewport.height as f32 - self.top,
        )
    }

    pub fn cell(&self, at: i32, l: &Layout) -> Rect {
        let width = (l.viewport.width as f32
            - l.px(2.0 * spec::SIDE_PADDING + (COLUMNS - 1) as f32 * spec::COLUMN_GAP))
            / COLUMNS as f32;
        let height = width * TILE_ASPECT;
        let col = at % COLUMNS;
        let col = if l.rtl { COLUMNS - 1 - col } else { col };
        Rect::new(
            l.px(spec::SIDE_PADDING) + col as f32 * (width + l.px(spec::COLUMN_GAP)),
            self.top + l.px(spec::ROW_TOP) + (at / COLUMNS) as f32 * (height + self.row_extra)
                - self.scroll.value,
            width,
            height,
        )
    }

    pub fn visible_range(&self, l: &Layout) -> Range<i32> {
        let first = self.cell(0, l);
        let view = self.clip(l);
        let stride = first.h + self.row_extra;
        if self.items.is_empty() || stride <= 0.0 || view.h <= 0.0 {
            return 0..0;
        }
        let count = self.items.len() as i32;
        let first_row = ((view.y - first.y) / stride).floor() as i32;
        let end_row = ((view.bottom() - first.y) / stride).ceil() as i32;
        (first_row * COLUMNS).clamp(0, count)..(end_row * COLUMNS).clamp(0, count)
    }

    fn max_scroll(&self, l: &Layout) -> f32 {
        if self.items.is_empty() {
            return 0.0;
        }
        let rows = self.items.len().div_ceil(COLUMNS as usize) as f32;
        (l.px(spec::SCROLL_END_PADDING)
            + rows * (self.cell(0, l).h + self.row_extra - l.px(spec::ROW_BOTTOM_GAP))
            + (rows - 1.0) * l.px(spec::ROW_BOTTOM_GAP)
            - self.clip(l).h)
            .max(0.0)
    }

    fn snap_scroll(&mut self, position: f32) {
        self.scroll = Tween::at(position);
        self.scroll_target = position;
    }

    fn reveal(&mut self, l: &Layout) {
        let r = self.cell(self.index, l);
        let c = self.clip(l);
        let stride = r.h + self.row_extra;
        if stride <= 0.0 || c.h <= 0.0 {
            return;
        }
        if self.picker {
            let bottom = r.y + stride - l.px(spec::ROW_BOTTOM_GAP);
            let offset = if r.y >= c.bottom() || bottom <= c.y {
                r.y - c.y - l.px(spec::ROW_TOP)
            } else if r.y < c.y {
                r.y - c.y
            } else if bottom > c.bottom() {
                bottom - c.bottom()
            } else {
                0.0
            };
            self.snap_scroll((self.scroll.value + offset).clamp(0.0, self.max_scroll(l)));
            return;
        }
        // Repeated keys check the destination viewport while a row is moving.
        let y = r.y + self.scroll.value - self.scroll_target;
        let bottom = y + stride - l.px(spec::ROW_BOTTOM_GAP);
        if y < c.y {
            self.scroll_target -= ((c.y - y) / stride).ceil() * stride;
        } else if bottom > c.bottom() {
            self.scroll_target += ((bottom - c.bottom()) / stride).ceil() * stride;
        }
        self.scroll_target = self.scroll_target.clamp(0.0, self.max_scroll(l));
    }

    pub fn direction(&mut self, code: i32, now: Millis, l: &Layout) {
        let (dx, dy) = match code {
            LEFT => (-1, 0),
            RIGHT => (1, 0),
            UP => (0, -1),
            DOWN => (0, 1),
            _ => return,
        };
        let count = self.items.len() as i32;
        let mut target = self.index + dx + dy * COLUMNS;
        if !self.picker && dy > 0 && count > 0 && self.index / COLUMNS < (count - 1) / COLUMNS {
            target = target.min(count - 1);
        }
        if (0..count).contains(&target) && (dx == 0 || self.index / COLUMNS == target / COLUMNS) {
            self.index = target;
            self.reveal(l);
        } else {
            self.nudge_x = dx;
            self.nudge_y = dy;
            self.nudge_at = now;
        }
    }

    pub fn step(&mut self, dt: f32, now: Millis, l: &Layout) -> bool {
        let limit = self.max_scroll(l);
        self.scroll_target = self.scroll_target.clamp(0.0, limit);
        if self.reveal_selection {
            self.reveal_selection = false;
            self.reveal(l);
        }
        let mut changed = self
            .scroll
            .step(self.scroll_target, dt, motion::GRID_SCROLL);
        let position = self.scroll.value.clamp(0.0, limit);
        changed |= position != self.scroll.value;
        self.scroll.value = position;
        let visible = self.visible_range(l);
        if !self.picker && self.entrance_end < 0 && !visible.is_empty() {
            self.entrance_start = now;
            self.entrance_end = visible.end;
        }
        changed |= self.entrance_end > 0;
        if self.entrance_end > 0
            && (self.scroll_target > 0.0
                || now - self.entrance_start
                    >= i64::from(self.entrance_end - 1) * motion::GRID_STAGGER_MS
                        + motion::GRID_RISE_MS)
        {
            self.entrance_end = 0;
        }
        for i in visible {
            let item = &mut self.items[i as usize];
            let focus = i == self.index;
            let nudge = focus && now - self.nudge_at < motion::TILE_NUDGE_MS;
            changed |= item
                .tile
                .animate(focus, if nudge { self.nudge_x } else { 0 }, dt);
            changed |= item.label_drop.step(
                if focus {
                    motion::GRID_LABEL_FOCUS_DROP
                } else {
                    0.0
                },
                dt,
                motion::GRID_LABEL_DROP,
            );
            changed |= item.label_alpha.step(
                if focus { 1.0 } else { color::GRID_LABEL_IDLE },
                dt,
                motion::GRID_LABEL_ALPHA,
            );
            changed |= item.caret.step(
                if focus { color::GRID_CARET } else { 0.0 },
                dt,
                motion::FOCUS_RING,
            );
            changed |= item.push_y.step(
                if nudge {
                    self.nudge_y as f32 * motion::TILE_NUDGE_DISTANCE
                } else {
                    0.0
                },
                dt,
                motion::TILE_NUDGE,
            );
        }
        changed
    }

    pub fn hit_bounds(&self, at: i32, l: &Layout) -> Rect {
        let clip = self.clip(l);
        let mut cell = self.cell(at, l);
        let bottom = (cell.bottom() + l.px(spec::LABEL_HIT_HEIGHT)).min(clip.bottom());
        cell.y = cell.y.max(clip.y);
        cell.h = bottom - cell.y;
        cell
    }

    pub fn hit(&self, x: f32, y: f32, l: &Layout) -> i32 {
        let c = self.clip(l);
        if y < c.y || y >= c.bottom() {
            return -1;
        }
        self.visible_range(l)
            .find(|&i| contains(self.hit_bounds(i, l), x, y))
            .unwrap_or(-1)
    }

    pub fn drag(&mut self, delta: f32, l: &Layout) {
        self.snap_scroll((self.scroll.value - delta).clamp(0.0, self.max_scroll(l)));
    }

    pub fn draw(
        &mut self,
        b: &mut Batch,
        text: &mut TextPainter<'_, '_>,
        painter: &mut TilePainter,
        l: &Layout,
        now: Millis,
    ) -> bool {
        let clip = self.clip(l);
        let visible = self.visible_range(l);
        let keep = (visible.start - COLUMNS).max(0) as usize
            ..(visible.end + COLUMNS).min(self.items.len() as i32) as usize;
        for i in self.resident.clone().filter(|i| !keep.contains(i)) {
            let item = &mut self.items[i];
            item.tile.release();
            item.forget_textures();
            item.reset_animation();
        }
        self.resident = keep;
        for i in visible {
            let mut r = self.cell(i, l);
            let item = &mut self.items[i as usize];
            if r.bottom() + l.px(spec::LABEL_DRAW_MARGIN) < clip.y || r.y > clip.bottom() {
                continue;
            }
            if !item.upload(text.env) {
                return false;
            }
            let mut alpha = 1.0;
            if i < self.entrance_end {
                let elapsed =
                    (now - self.entrance_start - i64::from(i) * motion::GRID_STAGGER_MS) as f32;
                alpha = fast_out_slow_in(elapsed / motion::GRID_FADE_MS);
                r.y += motion::GRID_RISE_DP
                    * l.density
                    * (1.0 - fast_out_slow_in(elapsed / motion::GRID_RISE_MS as f32));
            }
            r.y += item.push_y.value;
            let start = b.mark();
            if !painter.draw(b, text, &mut item.tile, r, l.density) {
                return false;
            }
            let selected = i == self.index;
            let label = text.fit(
                &item.tile.label,
                if selected {
                    typography::GRID_LABEL_FOCUSED
                } else {
                    typography::GRID_LABEL
                },
                (r.w - l.px(spec::LABEL_WIDTH_INSET)) as i32,
                1,
            );
            let y = r.bottom() + l.px(spec::LABEL_TOP + item.label_drop.value);
            let opacity = if self.picker {
                if selected {
                    1.0
                } else {
                    color::PICKER_LABEL_IDLE
                }
            } else {
                item.label_alpha.value
            };
            label.draw(b, r.x + (r.w - label.w) / 2.0, y, opacity, 1.0);
            if !self.picker {
                let caret = Rect::new(
                    r.x + r.w / 2.0 - l.px(spec::CARET_WIDTH * 0.5),
                    y + label.h + l.px(spec::CARET_GAP),
                    l.px(spec::CARET_WIDTH),
                    l.px(spec::CARET_HEIGHT),
                );
                b.shape(
                    caret,
                    &smooth_rect(caret, l.px(spec::CARET_WIDTH * 0.5), 0.0),
                    Color::rgb(color::WHITE, item.caret.value),
                    0,
                );
            }
            if alpha < 1.0 {
                b.opacity(start, alpha);
            }
        }
        true
    }
}
