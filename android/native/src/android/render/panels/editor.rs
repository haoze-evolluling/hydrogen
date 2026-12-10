use super::{draw_panel, round_box, text_x};
use crate::android::render::{
    batch::{Batch, Color},
    chrome::{Layout, contains},
    home::{LEFT, UP},
    text::{TextPainter, TextStyle},
};
use crate::geometry::Rect;

pub const EDITOR_LABELS: [&str; 5] = ["替换应用", "添加应用", "左移", "右移", "从 Dock 移除"];
const HINT: &str = "按 ↑ ↓ 选择 · OK 确认 · 返回键关闭";

#[derive(Default)]
pub struct DockEditor {
    pub index: i32,
    pub slot: i32,
    pub inserting: bool,
    pub enabled: [bool; 5],
    title: String,
}

impl DockEditor {
    pub fn configure(&mut self, count: i32, locked: bool, label: &str) {
        self.title = format!("Dock · {label}");
        self.enabled = [
            !locked,
            count < 8,
            self.slot > 0,
            self.slot < count - 1,
            !locked && count > 1,
        ];
        if !self.enabled[self.index as usize]
            && let Some(i) = self.enabled.iter().position(|&enabled| enabled)
        {
            self.index = i as i32;
        }
    }

    pub fn bounds(&self, l: &Layout, t: &mut TextPainter<'_, '_>) -> Rect {
        let width = l.px(420.0);
        let h = l.px(354.0)
            + t.fit(
                &self.title,
                TextStyle::new(18.0, 600, 0.0),
                l.px(364.0) as i32,
                8,
            )
            .h
            + t.get(HINT, TextStyle::new(11.0, 400, 0.0)).h;
        Rect::new(
            (l.viewport.width as f32 - width) / 2.0,
            l.px(96.0),
            width,
            h,
        )
    }

    pub fn row(&self, l: &Layout, panel: Rect, at: i32) -> Rect {
        Rect::new(
            panel.x + l.px(28.0),
            panel.bottom() - l.px(306.0) + l.px((at * 58) as f32),
            l.px(364.0),
            l.px(50.0),
        )
    }

    pub fn direction(&mut self, code: i32) {
        let delta = if matches!(code, UP | LEFT) { -1 } else { 1 };
        let mut next = self.index + delta;
        while (0..5).contains(&next) {
            if self.enabled[next as usize] {
                self.index = next;
                break;
            }
            next += delta;
        }
    }

    pub fn hit(&self, x: f32, y: f32, l: &Layout, panel: Rect) -> i32 {
        (0..5)
            .find(|&i| contains(self.row(l, panel, i), x, y))
            .unwrap_or(-1)
    }

    pub fn draw(
        &self,
        b: &mut Batch,
        t: &mut TextPainter<'_, '_>,
        l: &Layout,
        p: Rect,
        glass: u32,
    ) {
        draw_panel(b, p, l.px(28.0), l.density, glass);
        let title = t.fit(
            &self.title,
            TextStyle::new(18.0, 600, 0.0).alpha(0.94),
            l.px(364.0) as i32,
            8,
        );
        title.draw(
            b,
            text_x(l, p, title, l.px(28.0)),
            p.y + l.px(24.0),
            1.0,
            1.0,
        );
        let subtitle = t.get(HINT, TextStyle::new(11.0, 400, 0.0).alpha(0.52));
        subtitle.draw(
            b,
            text_x(l, p, subtitle, l.px(28.0)),
            p.y + l.px(30.0) + title.h,
            1.0,
            1.0,
        );
        for (i, label) in EDITOR_LABELS.iter().enumerate() {
            let r = self.row(l, p, i as i32);
            let selected = i as i32 == self.index;
            round_box(
                b,
                r,
                l.px(14.0),
                Color::rgb(0xffffff, if selected { 0.16 } else { 0.05 }),
                Some((
                    Color::rgb(0xffffff, if selected { 0.9 } else { 0.1 }),
                    2.0 * l.density,
                )),
            );
            let image = t.get(
                label,
                TextStyle::new(15.0, 500, 0.0).alpha(if self.enabled[i] { 0.92 } else { 0.3 }),
            );
            image.draw(
                b,
                text_x(l, r, image, l.px(18.0)),
                r.y + (r.h - image.h) / 2.0,
                1.0,
                1.0,
            );
        }
    }
}
