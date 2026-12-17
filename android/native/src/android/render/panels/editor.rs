use super::{CardSurface, RowText, text_x};
use crate::android::render::{
    batch::Batch,
    chrome::{Layout, contains},
    home::{LEFT, UP},
    text::TextPainter,
};
use crate::android::theme::{
    layout::{editor, list, panel},
    typography,
};
use crate::geometry::Rect;

pub const EDITOR_LABELS: [&str; 5] = ["替换应用", "添加应用", "左移", "右移", "从 Dock 移除"];
const HINT: &str = "按 ↑ ↓ 选择 · OK 确认 · 返回键关闭";

#[derive(Default)]
pub struct DockEditor {
    pub index: i32,
    pub slot: i32,
    pub inserting: bool,
    pub enabled: [bool; EDITOR_LABELS.len()],
    title: String,
    title_lines: i32,
    rows: [Rect; EDITOR_LABELS.len()],
}

impl DockEditor {
    pub fn configure(&mut self, count: i32, locked: bool, label: &str) {
        self.title = format!("Dock · {label}");
        self.enabled = [
            !locked,
            count < crate::desktop::MAX_DOCK_SLOTS as i32,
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

    pub fn bounds(&mut self, l: &Layout, t: &mut TextPainter<'_, '_>) -> Rect {
        let width = l
            .px(editor::WIDTH)
            .min((l.viewport.width as f32 - l.px(panel::VIEWPORT_INSET)).max(1.0));
        let padding = l.px(list::PADDING);
        let row_width = (width - 2.0 * padding).max(1.0);
        let gap = l.px(list::ROW_GAP);
        let heights: [f32; EDITOR_LABELS.len()] = std::array::from_fn(|i| {
            RowText::fit(t, l, EDITOR_LABELS[i], "", self.enabled[i], row_width).row_height(l)
        });
        let rows_height = heights.iter().sum::<f32>() + gap * (EDITOR_LABELS.len() - 1) as f32;
        let hint = t.fit(HINT, typography::PANEL_HINT, row_width as i32, 1);
        let before_rows =
            l.px(list::TITLE_TOP) + l.px(list::TEXT_GAP) + hint.h + l.px(list::SECTION_GAP);
        let fixed_height = before_rows + rows_height + l.px(list::FOOTER_BOTTOM);
        let available = l.viewport.height as f32 - fixed_height;
        let mut lines = editor::MAX_TITLE_LINES;
        let mut title = t.fit(
            &self.title,
            typography::PANEL_TITLE,
            row_width as i32,
            lines,
        );
        while lines > 1 && title.h > available {
            lines -= 1;
            title = t.fit(
                &self.title,
                typography::PANEL_TITLE,
                row_width as i32,
                lines,
            );
        }
        self.title_lines = lines;
        let height = fixed_height + title.h;
        let x = (l.viewport.width as f32 - width) * 0.5;
        let y = l
            .px(panel::PREFERRED_TOP)
            .min((l.viewport.height as f32 - height).max(0.0));
        let mut row_y = y + before_rows + title.h;
        for (row, height) in self.rows.iter_mut().zip(heights) {
            *row = Rect::new(x + padding, row_y, row_width, height);
            row_y += height + gap;
        }
        Rect::new(x, y, width, height)
    }

    pub fn row(&self, at: usize) -> Rect {
        self.rows[at]
    }

    pub fn direction(&mut self, code: i32) {
        let delta = if matches!(code, UP | LEFT) { -1 } else { 1 };
        let mut next = self.index + delta;
        while (0..EDITOR_LABELS.len() as i32).contains(&next) {
            if self.enabled[next as usize] {
                self.index = next;
                break;
            }
            next += delta;
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> i32 {
        self.rows
            .iter()
            .position(|&r| contains(r, x, y))
            .map_or(-1, |i| i as i32)
    }

    pub fn draw(&self, b: &mut Batch, t: &mut TextPainter<'_, '_>, l: &Layout, p: Rect) {
        let padding = l.px(list::PADDING);
        let text_width = (p.w - 2.0 * padding).max(1.0) as i32;
        let title_top = p.y + l.px(list::TITLE_TOP);
        let title = t.fit(
            &self.title,
            typography::PANEL_TITLE,
            text_width,
            self.title_lines,
        );
        title.draw(b, text_x(l, p, title, padding), title_top, 1.0, 1.0);
        let subtitle = t.fit(HINT, typography::PANEL_HINT, text_width, 1);
        subtitle.draw(
            b,
            text_x(l, p, subtitle, padding),
            title_top + title.h + l.px(list::TEXT_GAP),
            1.0,
            1.0,
        );
        for (i, label) in EDITOR_LABELS.iter().enumerate() {
            let r = self.row(i);
            let enabled = self.enabled[i];
            let card = CardSurface::list(l, r, enabled && i as i32 == self.index);
            card.draw(b, r, card.radius, 1.0);
            RowText::fit(t, l, label, "", enabled, r.w).draw(b, l, r);
        }
    }
}
