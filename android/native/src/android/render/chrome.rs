use super::anim::fast_out_slow_in;
use super::batch::{Batch, Color};
use super::home::{Millis, Row, Target};
use super::scene::rim;
use super::text::TextPainter;
use crate::android::theme::{
    color, effects,
    layout::{self, ambient, default_hint as hint_spec, dock, greeting, top_bar as top},
    motion, typography as type_spec,
};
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
    for (x, y) in top::SETTINGS_SLIDERS {
        pill(
            batch,
            Rect::new(
                left + size * top::SLIDER_RAIL_INSET,
                top + size * (y - top::SLIDER_RAIL_RADIUS),
                size * (1.0 - 2.0 * top::SLIDER_RAIL_INSET),
                size * (2.0 * top::SLIDER_RAIL_RADIUS),
            ),
            Color::rgb(color::WHITE, color::SLIDER_RAIL_ALPHA),
        );
        pill(
            batch,
            Rect::new(
                left + size * (x - top::SLIDER_KNOB_RADIUS),
                top + size * (y - top::SLIDER_KNOB_RADIUS),
                size * (2.0 * top::SLIDER_KNOB_RADIUS),
                size * (2.0 * top::SLIDER_KNOB_RADIUS),
            ),
            Color::rgb(color::WHITE, color::SLIDER_KNOB_ALPHA),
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
        self.ui_scale = layout::ui_scale(size, density);
        self.unit = density * self.ui_scale;
        self.tile_width = self.px(dock::TILE_WIDTH).max(1.0);
        self.tile_height = self.px(dock::TILE_HEIGHT).max(1.0);
        let width = w.min(
            count as f32 * self.tile_width
                + (count - 1) as f32 * self.px(dock::TILE_GAP)
                + 2.0 * self.px(dock::PADDING_X),
        );
        let height = self.tile_height + 2.0 * self.px(dock::PADDING_Y);
        let bottom = (h / dock::BOTTOM_DIVISOR - dock::BOTTOM_OFFSET * self.unit)
            .max(dock::MIN_BOTTOM * self.unit)
            .round();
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
        let offset =
            self.px(dock::PADDING_X) + index as f32 * (self.tile_width + self.px(dock::TILE_GAP));
        let x = if self.rtl {
            self.panel.w - offset - self.tile_width
        } else {
            offset
        };
        Rect::new(
            self.panel.x + x,
            self.panel.y + self.px(dock::PADDING_Y),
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
    pub fn update(&mut self, hour: i32, now: Millis, resumed: bool) -> bool {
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
        let interval = (now - self.start) / 40000;
        let phrase = next as usize * 3 + (interval % 3) as usize;
        if resumed && !new_period && interval > 0 {
            // The dark clock may have slept through one or more greeting changes.
            self.current = phrase;
            self.changed = self.start + interval * 40000;
            self.previous = (now - self.changed < motion::GREETING_FADE_IN_MS)
                .then_some(next as usize * 3 + ((interval - 1) % 3) as usize);
            return true;
        }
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
        if now - self.changed >= motion::GREETING_FADE_IN_MS {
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
        let x = l.px(greeting::START);
        let mut y = l.px(greeting::TOP);
        let viewport = l.viewport.width as f32;
        let rtl = l.rtl;
        let width = l.px(greeting::MAX_WIDTH).min(viewport - x).max(1.0) as i32;
        let tag = text.get(
            &format!("HYDROGEN · {}", PERIODS[self.current / 3].0),
            type_spec::GREETING_TAG,
        );
        let dash = l.px(greeting::DASH_HEIGHT);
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
                start(l.px(greeting::DASH_WIDTH), 0.0),
                y + ((tag.h - dash) / 2.0).round(),
                l.px(greeting::DASH_WIDTH),
                dash,
            ),
            Color::rgb(color::ACCENT, 1.0),
        );
        tag.draw(
            batch,
            start(tag.w, l.px(greeting::DASH_WIDTH) + l.px(greeting::TAG_GAP)),
            y,
            1.0,
            1.0,
        );
        y += tag.h + l.px(greeting::TITLE_GAP);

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
            let title = text.fit(head, type_spec::GREETING_TITLE, width, 2);
            let hint = text.fit(REMOTE_HINT, type_spec::HOME_HINT, width, 1);
            let tail = (!tail.is_empty())
                .then(|| text.fit(tail, type_spec::GREETING_CONTINUATION, width, 2));
            let group = title.h
                + tail.map_or(0.0, |img| l.px(greeting::CONTINUATION_GAP) + img.h)
                + l.px(greeting::HINT_GAP)
                + hint.h;
            if id == self.current {
                let w = title
                    .w
                    .max(hint.w)
                    .max(tail.map_or(0.0, |img| img.w))
                    .max(tag.w + l.px(greeting::DASH_WIDTH) + l.px(greeting::TAG_GAP));
                l.greeting_bounds = Rect::new(
                    start(w, 0.0),
                    l.px(greeting::TOP),
                    w,
                    y + group - l.px(greeting::TOP),
                );
            }
            let mut top = y + slide * group * motion::GREETING_SLIDE_FRACTION;
            title.draw(batch, start(title.w, 0.0), top, opacity, 1.0);
            top += title.h;
            if let Some(tail) = tail {
                top += l.px(greeting::CONTINUATION_GAP);
                tail.draw(batch, start(tail.w, 0.0), top, opacity, 1.0);
                top += tail.h;
            }
            hint.draw(
                batch,
                start(hint.w, 0.0),
                top + l.px(greeting::HINT_GAP),
                opacity,
                1.0,
            );
        };
        let age = (now - self.changed) as f32;
        if let Some(previous) = self.previous {
            phrase(
                previous,
                1.0 - fast_out_slow_in(age / motion::GREETING_FADE_OUT_MS),
                0.0,
            );
        }
        let enter = if self.previous.is_none() {
            1.0
        } else {
            fast_out_slow_in(age / motion::GREETING_FADE_IN_MS as f32)
        };
        phrase(self.current, enter, 1.0 - enter);
    }
}

pub fn top_bar_rects(l: &Layout, label_width: f32) -> [Rect; 2] {
    let h = l.px(top::HEIGHT);
    let y = l.px(top::TOP);
    let end = l.viewport.width as f32 - l.px(top::END);
    let w = 2.0 * l.px(top::CLOCK_PADDING)
        + l.px(top::CLOCK_ICON)
        + l.px(top::CLOCK_LABEL_GAP)
        + label_width;
    let mut clock = Rect::new(end - h - l.px(top::GAP) - w, y, w, h);
    let mut badge = Rect::new(end - h, y, h, h);
    if l.rtl {
        badge.x = l.viewport.width as f32 - end;
        clock.x = badge.x + h + l.px(top::GAP);
    }
    [clock, badge]
}

pub fn top_bar(
    batch: &mut Batch,
    text: &mut TextPainter<'_, '_>,
    l: &mut Layout,
    clock: &ClockText,
    scale: [f32; 2],
    ring: [f32; 2],
    glass: [u32; 2],
) {
    let label = text.get(&clock.top, type_spec::TOP_CLOCK);
    let [clock_bounds, badge_bounds] = top_bar_rects(l, label.w);
    l.clock = clock_bounds;
    l.badge = badge_bounds;
    for (i, r) in [clock_bounds, badge_bounds].into_iter().enumerate() {
        let start = batch.mark();
        let path = smooth_rect(r, r.h / 2.0, 0.0);
        batch.shape(r, &path, Color::texture(1.0), glass[i]);
        rim(batch, r, &path, l.density, 0.0, 1.0);
        if ring[i] > 0.01 {
            border(
                batch,
                &path,
                effects::TOP_BAR_RING_WIDTH_DP * l.density,
                Color::rgb(color::WHITE, ring[i]),
            );
        }
        let center = Point::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
        if i == 1 {
            sliders(
                batch,
                center.x,
                center.y,
                (r.h * top::SETTINGS_ICON_RATIO).round(),
            );
        } else {
            let radius = l.px(top::CLOCK_ICON) / 2.0;
            let cx = if l.rtl {
                r.right() - l.px(top::CLOCK_PADDING) - radius
            } else {
                r.x + l.px(top::CLOCK_PADDING) + radius
            };
            let cy = center.y;
            let mint = Color::rgb(color::ACCENT, color::CLOCK_ICON_ALPHA);
            let diameter = 2.0 * top::CLOCK_OUTLINE_RATIO * radius;
            let circle = Rect::new(cx - diameter / 2.0, cy - diameter / 2.0, diameter, diameter);
            border(
                batch,
                &smooth_rect(circle, diameter / 2.0, 0.0),
                top::CLOCK_STROKE_RATIO * radius,
                mint,
            );
            let pen = top::CLOCK_STROKE_RATIO * radius;
            pill(
                batch,
                Rect::new(
                    cx - pen / 2.0,
                    cy - radius * top::CLOCK_MINUTE_HAND - pen / 2.0,
                    pen,
                    radius * top::CLOCK_MINUTE_HAND + pen,
                ),
                mint,
            );
            let hand = Point::new(
                radius * top::CLOCK_HOUR_HAND[0],
                radius * top::CLOCK_HOUR_HAND[1],
            );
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
                    r.x + l.px(top::CLOCK_PADDING)
                } else {
                    cx + radius + l.px(top::CLOCK_LABEL_GAP)
                },
                r.y + (r.h - label.h) / 2.0,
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
    let hint = text.get(DEFAULT_HINT, type_spec::DEFAULT_HINT);
    let (h, dot, pad, gap) = (
        l.px(hint_spec::HEIGHT),
        l.px(hint_spec::DOT),
        l.px(hint_spec::PADDING),
        l.px(hint_spec::GAP),
    );
    let w = 2.0 * pad + dot + gap + hint.w;
    let x = ((l.viewport.width as f32 - w) / 2.0).round();
    let y = l.px(hint_spec::TOP);
    let rect = Rect::new(x, y, w, h);
    l.hint_bounds = rect;
    let path = smooth_rect(rect, h / 2.0, 0.0);
    batch.shape(
        rect,
        &path,
        Color::rgb(color::GLASS_TINT, color::DEFAULT_HINT_FILL * opacity),
        0,
    );
    border(
        batch,
        &path,
        effects::HINT_RING_WIDTH_DP * l.density,
        Color::rgb(color::WHITE, color::DEFAULT_HINT_STROKE * opacity),
    );
    pill(
        batch,
        Rect::new(
            if l.rtl { x + w - pad - dot } else { x + pad },
            y + (h - dot) / 2.0,
            dot,
            dot,
        ),
        Color::rgb(color::ACCENT, opacity),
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
    let period = text.get(&clock.period, type_spec::AMBIENT_PERIOD);
    let time = text.get(&clock.time, type_spec::AMBIENT_TIME);
    let date = text.get(&clock.date, type_spec::AMBIENT_DATE);
    let hint = text.get(
        if locked {
            "已锁定 · 按任意键解锁"
        } else {
            "按任意键继续"
        },
        type_spec::AMBIENT_HINT,
    );
    let height = period.h
        + l.px(ambient::PERIOD_GAP)
        + time.h
        + l.px(ambient::DATE_GAP)
        + date.h
        + l.px(ambient::GROUP_BOTTOM_SPACE);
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
    let y = y + period.h + l.px(ambient::PERIOD_GAP);
    line(time, y);
    line(date, y + time.h + l.px(ambient::DATE_GAP));
    line(
        hint,
        l.viewport.height as f32 - l.px(ambient::HINT_BOTTOM) - hint.h,
    );
}
