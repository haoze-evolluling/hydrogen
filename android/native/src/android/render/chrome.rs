use super::anim::fast_out_slow_in;
use super::batch::{Batch, Color, sample};
use super::home::{Millis, Row, Target};
use super::text::{TextPainter, TextStyle};
use crate::geometry::{Edge, Point, Rect, Size, smooth_rect};

const PERIODS: [(&str, [&str; 3]); 5] = [
    (
        "NIGHT",
        [
            "夜深了，世界安静下来，只剩你的时间。",
            "凌晨好，愿这份清醒被温柔以待。",
            "还没睡？让夜色再陪你一会儿。",
        ],
    ),
    (
        "MORNING",
        [
            "早上好，新的一天从这里慢慢开始。",
            "晨光正好，先伸个懒腰再出发。",
            "早上好，今天也请对自己宽容一点。",
        ],
    ),
    (
        "NOON",
        [
            "中午好，记得给自己留一顿饭的时间。",
            "日正中天，停下来歇一歇再继续。",
            "中午好，忙里偷闲也是正经事。",
        ],
    ),
    (
        "AFTERNOON",
        [
            "下午好，把时间花在喜欢的事上。",
            "午后微光，适合做点轻松的事。",
            "下午好，距离傍晚还有一段好时光。",
        ],
    ),
    (
        "EVENING",
        [
            "晚上好，把一天的疲惫留在门外。",
            "夜色渐深，挑一部喜欢的片子吧。",
            "晚上好，愿今晚有光也有好梦。",
        ],
    ),
];

const REMOTE_HINT: &str = "按 OK 浏览应用 · 菜单键调整设置";
pub const DEFAULT_HINT: &str = "未设为默认桌面 · 按菜单键设置";

pub fn contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.x && x < rect.right() && y >= rect.y && y < rect.bottom()
}

fn pill(batch: &mut Batch, r: Rect, fill: Color) {
    batch.shape(r, &smooth_rect(r, r.h / 2.0, 0.0), fill, 0);
}

fn border(batch: &mut Batch, outline: &[Edge], width: f32, color: Color) {
    let aa = width.min(1.0);
    let paint = |_| color;
    let shift = Point::default();
    batch.band(
        outline,
        shift,
        [-width - 0.5, -width - 0.5 + aa],
        paint,
        [0.0, 1.0],
    );
    batch.band(
        outline,
        shift,
        [-width - 0.5 + aa, 0.5 - aa],
        paint,
        [1.0; 2],
    );
    batch.band(outline, shift, [0.5 - aa, 0.5], paint, [1.0, 0.0]);
}

fn sliders(batch: &mut Batch, cx: f32, cy: f32, size: f32) {
    let (left, top) = (cx - size / 2.0, cy - size / 2.0);
    for (x, y) in [(0.66, 0.24), (0.38, 0.5), (0.58, 0.76)] {
        pill(
            batch,
            Rect::new(
                left + size * 0.055,
                top + size * (y - 0.045),
                size * 0.89,
                size * 0.09,
            ),
            Color::rgb(0xffffff, 0.85),
        );
        pill(
            batch,
            Rect::new(
                left + size * (x - 0.13),
                top + size * (y - 0.13),
                size * 0.26,
                size * 0.26,
            ),
            Color::rgb(0xffffff, 0.92),
        );
    }
}

#[derive(Clone, Copy)]
pub struct Layout {
    pub viewport: Size,
    pub rtl: bool,
    pub density: f32,
    pub ui_scale: f32,
    pub unit: f32,
    pub tile_width: f32,
    pub tile_height: f32,
    pub panel: Rect,
    pub clock: Rect,
    pub badge: Rect,
    pub greeting_bounds: Rect,
    pub hint_bounds: Rect,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            viewport: Size::default(),
            rtl: false,
            density: 1.0,
            ui_scale: 1.0,
            unit: 1.0,
            tile_width: 0.0,
            tile_height: 0.0,
            panel: Rect::default(),
            clock: Rect::default(),
            badge: Rect::default(),
            greeting_bounds: Rect::default(),
            hint_bounds: Rect::default(),
        }
    }
}

impl Layout {
    pub fn px(&self, dp: f32) -> f32 {
        (dp * self.ui_scale * self.density).round()
    }
    pub fn screen(&self) -> Rect {
        Rect::new(
            0.0,
            0.0,
            self.viewport.width as f32,
            self.viewport.height as f32,
        )
    }

    pub fn resize(&mut self, size: Size, density: f32, count: i32) {
        let (w, h) = (size.width as f32, size.height as f32);
        self.viewport = size;
        self.density = density;
        // Retain px → dp → design scale for Android's font hinting.
        self.ui_scale = ((w / density) / 1280.0)
            .min((h / density) / 720.0)
            .clamp(0.5, 2.5);
        self.unit = density * self.ui_scale;
        self.tile_width = self.px(128.0).max(1.0);
        self.tile_height = self.px(76.8).max(1.0);
        let width = w.min(
            count as f32 * self.tile_width
                + (count - 1) as f32 * self.px(18.0)
                + 2.0 * self.px(22.0),
        );
        let height = self.tile_height + 2.0 * self.px(20.0);
        let bottom = (h / 6.0 - 58.4 * self.unit).max(16.0 * self.unit).round();
        self.panel = if count > 0 {
            Rect::new(
                ((w - width) / 2.0).round(),
                h - bottom - height,
                width,
                height,
            )
        } else {
            Rect::default()
        };
    }

    pub fn tile(&self, index: i32) -> Rect {
        let offset = self.px(22.0) + index as f32 * (self.tile_width + self.px(18.0));
        let x = if self.rtl {
            self.panel.w - offset - self.tile_width
        } else {
            offset
        };
        Rect::new(
            self.panel.x + x,
            self.panel.y + self.px(20.0),
            self.tile_width,
            self.tile_height,
        )
    }

    pub fn hit(&self, x: f32, y: f32, count: i32) -> Target {
        if contains(self.clock, x, y) {
            return Target::new(Row::TopBar, 0);
        }
        if contains(self.badge, x, y) {
            return Target::new(Row::TopBar, 1);
        }
        (0..count)
            .find(|&i| contains(self.tile(i), x, y))
            .map_or_else(Target::default, |i| Target::new(Row::Dock, i))
    }
}

#[derive(Default)]
pub struct ClockText {
    pub hour: i32,
    pub period: String,
    pub time: String,
    pub date: String,
    pub top: String,
}

pub struct Greeting {
    period: i32,
    current: usize,
    previous: Option<usize>,
    start: Millis,
    changed: Millis,
}

impl Default for Greeting {
    fn default() -> Self {
        Self {
            period: -1,
            current: 0,
            previous: None,
            start: -1,
            changed: -1000,
        }
    }
}

impl Greeting {
    pub fn update(&mut self, hour: i32, now: Millis) -> bool {
        let next = match hour {
            ..5 => 0,
            5..11 => 1,
            11..13 => 2,
            13..18 => 3,
            _ => 4,
        };
        let new_period = next != self.period || now < self.start;
        if new_period {
            self.start = now;
        }
        let phrase = next as usize * 3 + ((now - self.start) / 40000 % 3) as usize;
        if new_period || phrase != self.current {
            self.previous = (self.period >= 0).then_some(self.current);
            self.period = next;
            self.current = phrase;
            self.changed = now;
            return true;
        }
        if self.previous.is_none() {
            return false;
        }
        if now - self.changed >= 650 {
            self.previous = None;
        }
        true
    }

    pub fn description(&self) -> String {
        format!(
            "{} {REMOTE_HINT}",
            PERIODS[self.current / 3].1[self.current % 3]
        )
    }

    pub fn draw(
        &self,
        batch: &mut Batch,
        text: &mut TextPainter<'_, '_>,
        l: &mut Layout,
        now: Millis,
    ) {
        let x = l.px(60.0);
        let mut y = l.px(66.0);
        let viewport = l.viewport.width as f32;
        let rtl = l.rtl;
        let width = l.px(780.0).min(viewport - x).max(1.0) as i32;
        let tag = text.get(
            &format!("HYDROGEN · {}", PERIODS[self.current / 3].0),
            TextStyle::new(12.0, 500, 3.2).shadow(1).alpha(0.92),
        );
        let dash = l.px(2.0);
        let start = |w, inset| {
            if rtl {
                viewport - x - inset - w
            } else {
                x + inset
            }
        };
        pill(
            batch,
            Rect::new(
                start(l.px(20.0), 0.0),
                y + ((tag.h - dash) / 2.0).round(),
                l.px(20.0),
                dash,
            ),
            Color::rgb(0x6be9d2, 1.0),
        );
        tag.draw(batch, start(tag.w, l.px(20.0) + l.px(10.0)), y, 1.0, 1.0);
        y += tag.h + l.px(14.0);

        let mut phrase = |id: usize, opacity: f32, slide: f32| {
            if opacity <= 0.0 {
                return;
            }
            let line = PERIODS[id / 3].1[id % 3];
            let (head, tail) = line
                .char_indices()
                .find(|&(_, c)| matches!(c, '，' | '？' | '！' | '；'))
                .map_or((line, ""), |(i, delimiter)| {
                    let end = i + delimiter.len_utf8();
                    if i == 0 || end == line.len() {
                        return (line, "");
                    }
                    (
                        &line[..if delimiter == '，' { i } else { end }],
                        &line[end..],
                    )
                });
            let title = text.fit(
                head,
                TextStyle::new(46.0, 700, 0.4).shadow(3).line_height(54.0),
                width,
                2,
            );
            let hint = text.fit(
                REMOTE_HINT,
                TextStyle::new(15.0, 400, 0.4).shadow(1).alpha(0.84),
                width,
                1,
            );
            let tail = (!tail.is_empty()).then(|| {
                text.fit(
                    tail,
                    TextStyle::new(36.0, 700, 0.4).shadow(3).line_height(46.0),
                    width,
                    2,
                )
            });
            let group = title.h + tail.map_or(0.0, |img| l.px(4.0) + img.h) + l.px(10.0) + hint.h;
            if id == self.current {
                let w = title
                    .w
                    .max(hint.w)
                    .max(tail.map_or(0.0, |img| img.w))
                    .max(tag.w + l.px(20.0) + l.px(10.0));
                l.greeting_bounds = Rect::new(start(w, 0.0), l.px(66.0), w, y + group - l.px(66.0));
            }
            let mut top = y + slide * group / 14.0;
            title.draw(batch, start(title.w, 0.0), top, opacity, 1.0);
            top += title.h;
            if let Some(tail) = tail {
                top += l.px(4.0);
                tail.draw(batch, start(tail.w, 0.0), top, opacity, 1.0);
                top += tail.h;
            }
            hint.draw(batch, start(hint.w, 0.0), top + l.px(10.0), opacity, 1.0);
        };
        let age = (now - self.changed) as f32;
        if let Some(previous) = self.previous {
            phrase(previous, 1.0 - fast_out_slow_in(age / 260.0), 0.0);
        }
        let enter = if self.previous.is_none() {
            1.0
        } else {
            fast_out_slow_in(age / 650.0)
        };
        phrase(self.current, enter, 1.0 - enter);
    }
}

pub fn top_bar(
    batch: &mut Batch,
    text: &mut TextPainter<'_, '_>,
    l: &mut Layout,
    clock: &ClockText,
    scale: [f32; 2],
    ring: [f32; 2],
) {
    let label = text.get(&clock.top, TextStyle::new(15.0, 500, 0.2).alpha(0.96));
    let h = l.px(42.0);
    let y = l.px(26.0);
    let end = l.viewport.width as f32 - l.px(56.0);
    let w = 2.0 * l.px(18.0) + l.px(18.0) + l.px(10.0) + label.w;
    l.badge = Rect::new(end - h, y, h, h);
    l.clock = Rect::new(end - h - l.px(14.0) - w, y, w, h);
    if l.rtl {
        l.badge.x = l.viewport.width as f32 - end;
        l.clock.x = l.badge.x + h + l.px(14.0);
    }
    for (i, r) in [l.clock, l.badge].into_iter().enumerate() {
        let start = batch.mark();
        let path = smooth_rect(r, h / 2.0, 0.0);
        batch.paint_shape(
            r,
            &path,
            |p| {
                if i == 0 {
                    return Color::rgb(0x06222e, 0.62 - 0.18 * (p.y - r.y) / r.h);
                }
                sample(
                    &[
                        (0.0, Color::rgb(0xa79bff, 1.0)),
                        (1.0, Color::rgb(0x4b3fb8, 1.0)),
                    ],
                    ((p.x - r.x) + (p.y - r.y)) / (2.0 * r.w),
                )
            },
            0,
        );
        border(
            batch,
            &path,
            l.density,
            Color::rgb(0xffffff, if i == 1 { 0.34 } else { 0.26 }),
        );
        if ring[i] > 0.01 {
            border(batch, &path, 3.0 * l.density, Color::rgb(0xffffff, ring[i]));
        }
        let center = Point::new(r.x + r.w / 2.0, y + h / 2.0);
        if i == 1 {
            sliders(batch, center.x, center.y, (h * 0.52).round());
        } else {
            let radius = l.px(18.0) / 2.0;
            let cx = if l.rtl {
                r.right() - l.px(18.0) - radius
            } else {
                r.x + l.px(18.0) + radius
            };
            let cy = center.y;
            let mint = Color::rgb(0x6be9d2, 0.96);
            let diameter = 2.0 * 0.93 * radius;
            let circle = Rect::new(cx - diameter / 2.0, cy - diameter / 2.0, diameter, diameter);
            border(
                batch,
                &smooth_rect(circle, diameter / 2.0, 0.0),
                0.14 * radius,
                mint,
            );
            let pen = 0.14 * radius;
            pill(
                batch,
                Rect::new(
                    cx - pen / 2.0,
                    cy - radius * 0.48 - pen / 2.0,
                    pen,
                    radius * 0.48 + pen,
                ),
                mint,
            );
            let hand = Point::new(radius * 0.4, radius * 0.1);
            let len = hand.length();
            let dir = hand * (1.0 / len);
            let normal = Point::new(-dir.y, dir.x);
            let mut hand_path = smooth_rect(
                Rect::new(-pen / 2.0, -pen / 2.0, len + pen, pen),
                pen / 2.0,
                0.0,
            );
            for edge in &mut hand_path {
                edge.point = Point::new(cx, cy) + dir * edge.point.x + normal * edge.point.y;
                edge.normal = dir * edge.normal.x + normal * edge.normal.y;
            }
            batch.shape(
                Rect::new(cx - pen / 2.0, cy - pen / 2.0, hand.x + pen, hand.y + pen),
                &hand_path,
                mint,
                0,
            );
            label.draw(
                batch,
                if l.rtl {
                    r.x + l.px(18.0)
                } else {
                    cx + radius + l.px(10.0)
                },
                y + (h - label.h) / 2.0,
                1.0,
                1.0,
            );
        }
        batch.scale(start, center, scale[i], scale[i]);
    }
}

pub fn default_hint(
    batch: &mut Batch,
    text: &mut TextPainter<'_, '_>,
    l: &mut Layout,
    opacity: f32,
) {
    if opacity <= 0.0 {
        return;
    }
    let hint = text.get(DEFAULT_HINT, TextStyle::new(11.0, 400, 0.2).alpha(0.86));
    let (h, dot, pad, gap) = (l.px(32.0), l.px(6.0), l.px(14.0), l.px(8.0));
    let w = 2.0 * pad + dot + gap + hint.w;
    let x = ((l.viewport.width as f32 - w) / 2.0).round();
    let y = l.px(30.0);
    let rect = Rect::new(x, y, w, h);
    l.hint_bounds = rect;
    let path = smooth_rect(rect, h / 2.0, 0.0);
    batch.shape(rect, &path, Color::rgb(0x06222e, 0.62 * opacity), 0);
    border(
        batch,
        &path,
        l.density,
        Color::rgb(0xffffff, 0.20 * opacity),
    );
    pill(
        batch,
        Rect::new(
            if l.rtl { x + w - pad - dot } else { x + pad },
            y + (h - dot) / 2.0,
            dot,
            dot,
        ),
        Color::rgb(0x6be9d2, opacity),
    );
    hint.draw(
        batch,
        if l.rtl { x + pad } else { x + pad + dot + gap },
        y + (h - hint.h) / 2.0,
        opacity,
        1.0,
    );
}

pub fn ambient_clock(
    batch: &mut Batch,
    text: &mut TextPainter<'_, '_>,
    l: &Layout,
    clock: &ClockText,
    locked: bool,
    opacity: f32,
) {
    let period = text.get(&clock.period, TextStyle::new(15.0, 500, 4.0).alpha(0.55));
    let time = text.get(&clock.time, TextStyle::new(112.0, 300, 1.0).alpha(0.95));
    let date = text.get(&clock.date, TextStyle::new(16.0, 400, 1.0).alpha(0.48));
    let hint = text.get(
        if locked {
            "已锁定 · 按任意键解锁"
        } else {
            "按任意键继续"
        },
        TextStyle::new(11.0, 400, 0.6).alpha(0.35),
    );
    let height = period.h + l.px(6.0) + time.h + l.px(10.0) + date.h + l.px(10.0);
    let y = ((l.viewport.height as f32 - height) / 2.0).round();
    let mut line = |img: super::text::TextImage, top| {
        img.draw(
            batch,
            (l.viewport.width as f32 - img.w) / 2.0,
            top,
            opacity,
            1.0,
        );
    };
    line(period, y);
    let y = y + period.h + l.px(6.0);
    line(time, y);
    line(date, y + time.h + l.px(10.0));
    line(hint, l.viewport.height as f32 - l.px(42.0) - hint.h);
}
