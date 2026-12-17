use super::{CardSurface, round_box, text_x};
use crate::android::render::{
    anim::Spring,
    batch::{Batch, Color},
    chrome::{ClockText, Layout, contains},
    home::{DOWN, LEFT, RIGHT, UP},
    icons::Icon,
    text::TextPainter,
};
use crate::android::theme::{
    color, effects,
    layout::{quick as q, status},
    motion, typography as type_spec,
};
use crate::geometry::{Point, Rect};

const LABELS: [&str; 8] = [
    "默认桌面",
    "系统设置",
    "刷新应用",
    "检查更新",
    "模糊效果",
    "壁纸",
    "待机时钟",
    "桌面管理",
];
const CARD_ICONS: [Icon; 8] = [
    Icon::House,
    Icon::Sliders,
    Icon::Refresh,
    Icon::Download,
    Icon::Droplet,
    Icon::Image,
    Icon::Clock,
    Icon::Grid,
];
pub const SETTINGS_COUNT: i32 = LABELS.len() as i32;
const HINT: &str = "按方向键选择 · OK 确认 · 返回键关闭";

#[derive(Default)]
pub struct SettingsData {
    pub version: String,
    pub subtitles: [String; SETTINGS_COUNT as usize],
    pub detail: String,
    pub message: String,
    pub note: String,
    pub stage: i32,
    pub progress: f32,
}

fn strip_height(t: &mut TextPainter<'_, '_>, l: &Layout, d: &SettingsData) -> f32 {
    if d.stage == 0 {
        return 0.0;
    }
    let mut h = l.px(2.0 * status::TOP)
        + t.fit(
            &d.detail,
            type_spec::STATUS_DETAIL,
            l.px(status::DETAIL_WIDTH) as i32,
            status::MAX_LINES,
        )
        .h;
    if d.stage == 4 {
        h += l.px(status::PROGRESS_GAP + status::PROGRESS_HEIGHT);
    }
    if d.stage == 3 {
        let width = l.px(status::BODY_WIDTH) as i32;
        if !d.message.is_empty() {
            h += l.px(status::MESSAGE_GAP)
                + t.fit(
                    &d.message,
                    type_spec::STATUS_MESSAGE,
                    width,
                    status::MAX_LINES,
                )
                .h;
        }
        if !d.note.is_empty() {
            h += l.px(status::MESSAGE_GAP) + t.fit(&d.note, type_spec::STATUS_NOTE, width, 1).h;
        }
    }
    h
}

pub struct QuickSettings {
    pub data: SettingsData,
    footer_height: f32,
    status_height: f32,
    pub index: i32,
    scale: [Spring; SETTINGS_COUNT as usize],
    ring: [Spring; SETTINGS_COUNT as usize],
    fill: [Spring; SETTINGS_COUNT as usize],
    pub light_x: Spring,
    pub light_y: Spring,
}

impl Default for QuickSettings {
    fn default() -> Self {
        Self {
            data: SettingsData::default(),
            footer_height: 0.0,
            status_height: 0.0,
            index: 0,
            scale: [Spring::at(1.0); LABELS.len()],
            ring: [Spring::default(); LABELS.len()],
            fill: [Spring::at(color::QUICK_FILL); LABELS.len()],
            light_x: Spring::default(),
            light_y: Spring::default(),
        }
    }
}

impl QuickSettings {
    pub fn label(i: i32) -> &'static str {
        LABELS[i as usize]
    }

    pub fn bounds(&mut self, l: &Layout, t: &mut TextPainter<'_, '_>, clock: &ClockText) -> Rect {
        self.footer_height = t.get(HINT, type_spec::PANEL_HINT).h;
        self.status_height = if self.data.stage != 0 {
            l.px(status::GAP) + strip_height(t, l, &self.data)
        } else {
            0.0
        };
        let h = l.px(q::BODY_HEIGHT)
            + t.get(&clock.top, type_spec::QUICK_TIME).h
            + t.get(&clock.date, type_spec::QUICK_DATE).h
            + self.footer_height
            + self.status_height;
        let w = l.px(q::WIDTH);
        Rect::new(
            (l.viewport.width as f32 - w) / 2.0,
            l.viewport.height as f32 - l.px(q::BOTTOM) - h,
            w,
            h,
        )
    }

    pub fn tile(&self, l: &Layout, p: Rect, i: i32) -> Rect {
        let column = i % q::COLUMNS;
        let column = if l.rtl {
            q::COLUMNS - 1 - column
        } else {
            column
        };
        Rect::new(
            p.x + l.px(q::PADDING + column as f32 * (q::CARD_WIDTH + q::CARD_GAP)),
            p.bottom() - l.px(q::GRID_BASE_OFFSET) - self.footer_height - self.status_height
                + l.px((i / q::COLUMNS) as f32 * (q::CARD_HEIGHT + q::CARD_GAP)),
            l.px(q::CARD_WIDTH),
            l.px(q::CARD_HEIGHT),
        )
    }

    pub fn step(&mut self, dt: f32, l: &Layout, p: Rect) -> bool {
        let mut changed = false;
        for i in 0..LABELS.len() {
            let active = i as i32 == self.index;
            changed |= self.scale[i].step(
                if active {
                    motion::QUICK_FOCUS_SCALE
                } else {
                    1.0
                },
                dt,
                motion::FOCUS_SCALE,
            );
            changed |= self.ring[i].step(
                if active {
                    color::STRONG_FOCUS_RING
                } else {
                    0.0
                },
                dt,
                motion::FOCUS_RING,
            );
            changed |= self.fill[i].step(
                if active {
                    color::QUICK_FOCUS_FILL
                } else {
                    color::QUICK_FILL
                },
                dt,
                motion::CARD_FILL,
            );
        }
        let r = self.tile(l, p, self.index);
        changed |= self
            .light_x
            .step(r.x + r.w / 2.0 - p.x, dt, motion::FOCUS_POSITION);
        changed |= self
            .light_y
            .step(r.y + r.h / 2.0 - p.y, dt, motion::FOCUS_POSITION);
        changed
    }

    pub fn direction(&mut self, code: i32, rtl: bool) -> bool {
        match code {
            LEFT | RIGHT => {
                let next = self.index + if (code == LEFT) != rtl { -1 } else { 1 };
                if (0..SETTINGS_COUNT).contains(&next)
                    && next / q::COLUMNS == self.index / q::COLUMNS
                {
                    self.index = next;
                }
            }
            UP if self.index >= q::COLUMNS => self.index -= q::COLUMNS,
            DOWN => {
                if self.index >= q::COLUMNS {
                    return false;
                }
                self.index += q::COLUMNS;
            }
            _ => {}
        }
        true
    }

    pub fn hit(&self, x: f32, y: f32, l: &Layout, p: Rect) -> i32 {
        (0..SETTINGS_COUNT)
            .find(|&i| contains(self.tile(l, p, i), x, y))
            .unwrap_or(-1)
    }

    pub fn card(&self, l: &Layout, p: Rect, index: i32) -> CardSurface {
        let i = index as usize;
        let r = self.tile(l, p, index);
        let scale = self.scale[i].value;
        let (w, h) = (r.w * scale, r.h * scale);
        CardSurface {
            bounds: Rect::new(r.x + (r.w - w) * 0.5, r.y + (r.h - h) * 0.5, w, h),
            radius: l.px(q::CARD_RADIUS) * scale,
            fill: self.fill[i].value,
            ring: self.ring[i].value,
            stroke: effects::QUICK_RING_WIDTH_DP * l.density * scale,
        }
    }

    pub fn draw_card_content(
        &self,
        b: &mut Batch,
        t: &mut TextPainter<'_, '_>,
        l: &Layout,
        p: Rect,
        index: i32,
    ) {
        let i = index as usize;
        let r = self.tile(l, p, index);
        let start = b.mark();
        let label = t.get(LABELS[i], type_spec::QUICK_CARD_LABEL);
        let sub = t.get(&self.data.subtitles[i], type_spec::QUICK_CARD_DETAIL);
        let h = l.px(q::CARD_TEXT_HEIGHT) + label.h + sub.h;
        let top = r.y + (r.h - h) / 2.0;
        let icon = t.icon(CARD_ICONS[i], l.px(q::CARD_ICON));
        icon.draw(
            b,
            r.x + (r.w - icon.size) / 2.0,
            top,
            Color::rgb(color::WHITE, color::QUICK_GLYPH_ALPHA),
        );
        label.draw(
            b,
            r.x + (r.w - label.w) / 2.0,
            top + l.px(q::CARD_TITLE_TOP),
            1.0,
            1.0,
        );
        sub.draw(
            b,
            r.x + (r.w - sub.w) / 2.0,
            top + l.px(q::CARD_TEXT_HEIGHT) + label.h,
            1.0,
            1.0,
        );
        b.scale(
            start,
            Point::new(r.x + r.w / 2.0, r.y + r.h / 2.0),
            self.scale[i].value,
            self.scale[i].value,
        );
    }

    pub fn draw(
        &self,
        b: &mut Batch,
        t: &mut TextPainter<'_, '_>,
        l: &Layout,
        p: Rect,
        clock: &ClockText,
        skip: Option<i32>,
    ) {
        let inset = l.px(q::PADDING);
        let time = t.get(&clock.top, type_spec::QUICK_TIME);
        time.draw(
            b,
            text_x(l, p, time, inset),
            p.y + l.px(q::TIME_TOP),
            1.0,
            1.0,
        );
        let date = t.get(&clock.date, type_spec::QUICK_DATE);
        date.draw(
            b,
            text_x(l, p, date, inset),
            p.y + l.px(q::TIME_TOP + q::DATE_GAP) + time.h,
            1.0,
            1.0,
        );
        let brand = t.get("Hydrogen", type_spec::QUICK_BRAND);
        let version = t.get(
            &format!("桌面 v{}", self.data.version),
            type_spec::QUICK_VERSION,
        );
        let y = p.y
            + l.px(q::TIME_TOP)
            + (time.h + date.h + l.px(q::DATE_GAP) - brand.h - version.h - l.px(q::VERSION_GAP))
                / 2.0;
        let other_side = Layout { rtl: !l.rtl, ..*l };
        brand.draw(b, text_x(&other_side, p, brand, inset), y, 1.0, 1.0);
        version.draw(
            b,
            text_x(&other_side, p, version, inset),
            y + brand.h + l.px(q::VERSION_GAP),
            1.0,
            1.0,
        );

        for i in (0..SETTINGS_COUNT).filter(|i| Some(*i) != skip) {
            let card = self.card(l, p, i);
            card.draw(b, card.bounds, card.radius, 1.0);
            self.draw_card_content(b, t, l, p, i);
        }
        if self.data.stage != 0 {
            self.draw_status(b, t, l, p);
        }
        let footer = t.get(HINT, type_spec::PANEL_HINT);
        footer.draw(
            b,
            text_x(l, p, footer, inset),
            p.bottom() - l.px(q::HINT_BOTTOM) - self.footer_height,
            1.0,
            1.0,
        );
    }

    pub fn status_rect(&self, l: &Layout, p: Rect) -> Rect {
        Rect::new(
            p.x + l.px(q::PADDING),
            self.tile(l, p, q::COLUMNS).y + l.px(q::CARD_HEIGHT + q::CARD_GAP),
            l.px(status::WIDTH),
            self.status_height - l.px(status::GAP),
        )
    }

    fn draw_status(&self, b: &mut Batch, t: &mut TextPainter<'_, '_>, l: &Layout, p: Rect) {
        let data = &self.data;
        let strip = self.status_rect(l, p);
        round_box(
            b,
            strip,
            l.px(status::RADIUS),
            Color::rgb(color::WHITE, color::STATUS_FILL),
            Some((
                Color::rgb(color::WHITE, color::STATUS_STROKE),
                effects::STATUS_RING_WIDTH_DP * l.density,
            )),
        );
        let error = data.stage == 6;
        let tint = match data.stage {
            6 => color::ERROR,
            3..=5 => color::ACCENT,
            _ => color::WHITE,
        };
        let detail = t.fit(
            &data.detail,
            if error {
                type_spec::STATUS_ERROR
            } else {
                type_spec::STATUS_DETAIL
            },
            l.px(status::DETAIL_WIDTH) as i32,
            status::MAX_LINES,
        );
        let top = strip.y + l.px(status::TOP);
        let dot = l.px(status::DOT);
        let left = strip.x + l.px(status::INSET);
        round_box(
            b,
            Rect::new(left, top + (detail.h - dot) / 2.0, dot, dot),
            l.px(status::DOT * 0.5),
            Color::rgb(
                tint,
                if tint == color::WHITE {
                    color::STATUS_NEUTRAL_DOT
                } else {
                    1.0
                },
            ),
            None,
        );
        let start = b.mark();
        detail.draw(b, strip.x + l.px(status::DETAIL_INSET), top, 1.0, 1.0);
        if error {
            b.tint(start, Color::rgb(color::ERROR, 1.0));
        }
        let mut next = top + detail.h;
        if data.stage == 4 {
            let r = Rect::new(
                left,
                next + l.px(status::PROGRESS_GAP),
                l.px(status::BODY_WIDTH),
                l.px(status::PROGRESS_HEIGHT),
            );
            round_box(
                b,
                r,
                l.px(status::PROGRESS_HEIGHT * 0.5),
                Color::rgb(color::WHITE, color::STATUS_PROGRESS_TRACK),
                None,
            );
            round_box(
                b,
                Rect {
                    w: r.w * data.progress.clamp(0.0, 1.0),
                    ..r
                },
                l.px(status::PROGRESS_HEIGHT * 0.5),
                Color::rgb(color::ACCENT, 1.0),
                None,
            );
        }
        if data.stage == 3 {
            if !data.message.is_empty() {
                let msg = t.fit(
                    &data.message,
                    type_spec::STATUS_MESSAGE,
                    l.px(status::BODY_WIDTH) as i32,
                    status::MAX_LINES,
                );
                let start = b.mark();
                msg.draw(b, left, next + l.px(status::MESSAGE_GAP), 1.0, 1.0);
                b.tint(start, Color::rgb(color::ERROR, 1.0));
                next += l.px(status::MESSAGE_GAP) + msg.h;
            }
            if !data.note.is_empty() {
                t.fit(
                    &data.note,
                    type_spec::STATUS_NOTE,
                    l.px(status::BODY_WIDTH) as i32,
                    1,
                )
                .draw(b, left, next + l.px(status::MESSAGE_GAP), 1.0, 1.0);
            }
        }
    }
}
