use super::{CardSurface, glyphs::glyph, round_box, text_x};
use crate::android::render::{
    anim::Spring,
    batch::{Batch, Color},
    chrome::{ClockText, Layout, contains},
    home::{DOWN, LEFT, RIGHT, UP},
    text::{TextPainter, TextStyle},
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
pub const SETTINGS_COUNT: i32 = LABELS.len() as i32;
const HINT: &str = "按方向键选择 · OK 确认 · 返回键关闭";
const TIME: TextStyle = TextStyle::new(40.0, 700, -0.5);
const DATE: TextStyle = TextStyle::new(13.0, 400, 0.0).alpha(0.62);
const FOOTER: TextStyle = TextStyle::new(11.0, 400, 0.0);
const DETAIL: TextStyle = TextStyle::new(12.0, 400, 0.0);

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
    let mut h = l.px(22.0) + t.fit(&d.detail, DETAIL, l.px(806.0) as i32, 8).h;
    if d.stage == 4 {
        h += l.px(15.0);
    }
    if d.stage == 3 {
        let width = l.px(816.0) as i32;
        if !d.message.is_empty() {
            h += l.px(5.0) + t.fit(&d.message, FOOTER, width, 8).h;
        }
        if !d.note.is_empty() {
            h += l.px(5.0) + t.fit(&d.note, FOOTER, width, 1).h;
        }
    }
    h
}

pub struct QuickSettings {
    pub data: SettingsData,
    footer_height: f32,
    pub status_height: f32,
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
            fill: [Spring::at(0.1); LABELS.len()],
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
        self.footer_height = t.get(HINT, FOOTER).h;
        self.status_height = if self.data.stage != 0 {
            l.px(16.0) + strip_height(t, l, &self.data)
        } else {
            0.0
        };
        let h = l.px(342.0)
            + t.get(&clock.top, TIME).h
            + t.get(&clock.date, DATE).h
            + self.footer_height
            + self.status_height;
        let w = l.px(920.0);
        Rect::new(
            (l.viewport.width as f32 - w) / 2.0,
            l.viewport.height as f32 - l.px(26.0) - h,
            w,
            h,
        )
    }

    pub fn tile(&self, l: &Layout, p: Rect, i: i32) -> Rect {
        let column = if l.rtl { 3 - i % 4 } else { i % 4 };
        Rect::new(
            p.x + l.px((36 + column * 216) as f32),
            p.bottom() - l.px(282.0) - self.footer_height - self.status_height
                + l.px((i / 4 * 124) as f32),
            l.px(200.0),
            l.px(108.0),
        )
    }

    pub fn step(&mut self, dt: f32, l: &Layout, p: Rect) -> bool {
        let mut changed = false;
        for i in 0..LABELS.len() {
            let active = i as i32 == self.index;
            changed |= self.scale[i].step(if active { 1.035 } else { 1.0 }, dt, 0.75, 420.0);
            changed |= self.ring[i].step(if active { 0.95 } else { 0.0 }, dt, 0.9, 520.0);
            changed |= self.fill[i].step(if active { 0.22 } else { 0.1 }, dt, 0.9, 400.0);
        }
        let r = self.tile(l, p, self.index);
        changed |= self.light_x.step(r.x + r.w / 2.0 - p.x, dt, 0.82, 380.0);
        changed |= self.light_y.step(r.y + r.h / 2.0 - p.y, dt, 0.82, 380.0);
        changed
    }

    pub fn direction(&mut self, code: i32, rtl: bool) -> bool {
        match code {
            LEFT | RIGHT => {
                let next = self.index + if (code == LEFT) != rtl { -1 } else { 1 };
                if (0..SETTINGS_COUNT).contains(&next) && next / 4 == self.index / 4 {
                    self.index = next;
                }
            }
            UP if self.index >= 4 => self.index -= 4,
            DOWN => {
                if self.index >= 4 {
                    return false;
                }
                self.index += 4;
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
            radius: l.px(22.0) * scale,
            fill: self.fill[i].value,
            ring: self.ring[i].value,
            stroke: 3.0 * l.density * scale,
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
        let label = t.get(LABELS[i], TextStyle::new(13.0, 500, 0.0).alpha(0.9));
        let sub = t.get(
            &self.data.subtitles[i],
            TextStyle::new(10.0, 400, 0.0).alpha(0.55),
        );
        let h = l.px(38.0) + label.h + sub.h;
        let top = r.y + (r.h - h) / 2.0;
        let icon = l.px(26.0);
        glyph(b, Rect::new(r.x + (r.w - icon) / 2.0, top, icon, icon), i);
        label.draw(b, r.x + (r.w - label.w) / 2.0, top + l.px(35.0), 1.0, 1.0);
        sub.draw(
            b,
            r.x + (r.w - sub.w) / 2.0,
            top + l.px(38.0) + label.h,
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
        let inset = l.px(36.0);
        let time = t.get(&clock.top, TIME);
        time.draw(b, text_x(l, p, time, inset), p.y + l.px(30.0), 1.0, 1.0);
        let date = t.get(&clock.date, DATE);
        date.draw(
            b,
            text_x(l, p, date, inset),
            p.y + l.px(34.0) + time.h,
            1.0,
            1.0,
        );
        let brand = t.get("Hydrogen", TextStyle::new(16.0, 600, 0.4).alpha(0.9));
        let version = t.get(&format!("桌面 v{}", self.data.version), FOOTER.alpha(0.72));
        let y = p.y
            + l.px(30.0)
            + (time.h + date.h + l.px(4.0) - brand.h - version.h - l.px(3.0)) / 2.0;
        let other_side = Layout { rtl: !l.rtl, ..*l };
        brand.draw(b, text_x(&other_side, p, brand, inset), y, 1.0, 1.0);
        version.draw(
            b,
            text_x(&other_side, p, version, inset),
            y + brand.h + l.px(3.0),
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
        let footer = t.get(HINT, FOOTER.alpha(0.5));
        footer.draw(
            b,
            text_x(l, p, footer, inset),
            p.bottom() - l.px(30.0) - self.footer_height,
            1.0,
            1.0,
        );
    }

    fn draw_status(&self, b: &mut Batch, t: &mut TextPainter<'_, '_>, l: &Layout, p: Rect) {
        let data = &self.data;
        let strip = Rect::new(
            p.x + l.px(36.0),
            self.tile(l, p, 4).y + l.px(124.0),
            l.px(848.0),
            strip_height(t, l, data),
        );
        round_box(
            b,
            strip,
            l.px(14.0),
            Color::rgb(0xffffff, 0.08),
            Some((Color::rgb(0xffffff, 0.1), l.density)),
        );
        let error = data.stage == 6;
        let tint = match data.stage {
            6 => 0xffb4ab,
            3..=5 => 0x6be9d2,
            _ => 0xffffff,
        };
        let detail = t.fit(
            &data.detail,
            DETAIL.alpha(if error { 1.0 } else { 0.82 }),
            l.px(806.0) as i32,
            8,
        );
        let top = strip.y + l.px(11.0);
        let dot = l.px(6.0);
        let left = strip.x + l.px(16.0);
        round_box(
            b,
            Rect::new(left, top + (detail.h - dot) / 2.0, dot, dot),
            l.px(3.0),
            Color::rgb(tint, if tint == 0xffffff { 0.45 } else { 1.0 }),
            None,
        );
        let start = b.mark();
        detail.draw(b, strip.x + l.px(32.0), top, 1.0, 1.0);
        if error {
            b.tint(start, Color::rgb(0xffb4ab, 1.0));
        }
        let mut next = top + detail.h;
        if data.stage == 4 {
            let r = Rect::new(left, next + l.px(10.0), l.px(816.0), l.px(5.0));
            round_box(b, r, l.px(2.5), Color::rgb(0xffffff, 0.14), None);
            round_box(
                b,
                Rect {
                    w: r.w * data.progress.clamp(0.0, 1.0),
                    ..r
                },
                l.px(2.5),
                Color::rgb(0x6be9d2, 1.0),
                None,
            );
        }
        if data.stage == 3 {
            if !data.message.is_empty() {
                let msg = t.fit(&data.message, FOOTER, l.px(816.0) as i32, 8);
                let start = b.mark();
                msg.draw(b, left, next + l.px(5.0), 1.0, 1.0);
                b.tint(start, Color::rgb(0xffb4ab, 1.0));
                next += l.px(5.0) + msg.h;
            }
            if !data.note.is_empty() {
                t.fit(&data.note, FOOTER.alpha(0.52), l.px(816.0) as i32, 1)
                    .draw(b, left, next + l.px(5.0), 1.0, 1.0);
            }
        }
    }
}
