use super::{CardSurface, draw_panel, round_box, text_x};
use crate::android::render::{
    batch::{Batch, Color},
    chrome::{Layout, contains},
    home::{LEFT, UP},
    text::{TextImage, TextPainter, TextStyle},
};
use crate::geometry::Rect;

const HINT: &str = "按 ↑ ↓ 选择 · OK 确认 · 返回键返回";
const PADDING: f32 = 24.0;
const TITLE_TOP: f32 = 19.0;
const FOOTER_BOTTOM: f32 = 21.0;
const SECTION_GAP: f32 = 13.0;
const ROW_GAP: f32 = 10.0;
const ROW_PADDING: f32 = 10.0;
const TEXT_INSET: f32 = 16.0;
const TEXT_GAP: f32 = 6.0;
const MIN_ROW_HEIGHT: f32 = 52.0;
const TITLE: TextStyle = TextStyle::new(19.0, 600, 0.0).alpha(0.94);
const FOOTER: TextStyle = TextStyle::new(11.0, 400, 0.0).alpha(0.62);
const MAX_ROWS: i32 = 7;

pub struct OptionRow {
    pub label: String,
    pub detail: String,
    pub enabled: bool,
}

struct RowText {
    label: TextImage,
    detail: TextImage,
    gap: f32,
}

impl RowText {
    fn height(&self) -> f32 {
        self.label.h + self.gap + self.detail.h
    }
}

fn row_text(t: &mut TextPainter<'_, '_>, l: &Layout, entry: &OptionRow, width: f32) -> RowText {
    let width = (width - 2.0 * l.px(TEXT_INSET)).max(1.0) as i32;
    let label = t.fit(
        &entry.label,
        TextStyle::new(15.0, 500, 0.0).alpha(if entry.enabled { 0.94 } else { 0.43 }),
        width,
        1,
    );
    let detail = t.fit(
        &entry.detail,
        TextStyle::new(11.0, 400, 0.0).alpha(0.67),
        width,
        1,
    );
    RowText {
        label,
        detail,
        gap: if detail.h > 0.0 { l.px(TEXT_GAP) } else { 0.0 },
    }
}

#[derive(Default)]
pub struct OptionsPanel {
    pub title: String,
    pub rows: Vec<OptionRow>,
    pub library: bool,
    pub wallpaper_preview: bool,
    pub settings_depth: usize,
    pub cover: u32,
    pub index: i32,
    pub first: i32,
    pub shown: i32,
    row_bounds: [Rect; MAX_ROWS as usize],
    cover_bounds: Rect,
}

impl OptionsPanel {
    pub fn select(&mut self, at: i32) {
        if self.rows.is_empty() {
            self.index = -1;
            return;
        }
        self.index = at.clamp(0, self.rows.len() as i32 - 1);
        if !self.rows[self.index as usize].enabled
            && let Some(next) = self.rows.iter().position(|row| row.enabled)
        {
            self.index = next as i32;
        }
    }

    pub fn direction(&mut self, code: i32) {
        let delta = if matches!(code, UP | LEFT) { -1 } else { 1 };
        let mut next = self.index + delta;
        while (0..self.rows.len() as i32).contains(&next) {
            if self.rows[next as usize].enabled {
                self.index = next;
                break;
            }
            next += delta;
        }
    }

    pub fn bounds(&mut self, l: &Layout, t: &mut TextPainter<'_, '_>) -> Rect {
        let cover = self.cover != 0;
        let width = l
            .px(if cover { 718.0 } else { 510.0 })
            .min(l.viewport.width as f32 - l.px(28.0));
        let padding = l.px(PADDING);
        let text_width = (width - 2.0 * padding).max(1.0) as i32;
        let top = l.px(TITLE_TOP) + t.fit(&self.title, TITLE, text_width, 1).h + l.px(SECTION_GAP);
        let bottom = l.px(FOOTER_BOTTOM) + t.fit(HINT, FOOTER, text_width, 1).h + l.px(SECTION_GAP);
        let available = (l.viewport.height as f32 - l.px(28.0) - top - bottom).max(0.0);
        let preview_width = if cover {
            ((width - l.px(78.0)) * 0.55).clamp(0.0, l.px(340.0))
        } else {
            0.0
        };
        let preview_height = preview_width * 0.6;
        let cover_col = if cover {
            preview_width + l.px(18.0)
        } else {
            0.0
        };
        let row_width = width - 2.0 * padding - cover_col;
        let gap = l.px(ROW_GAP);
        let rows = &self.rows;
        let mut height_at = |i: i32| {
            (row_text(t, l, &rows[i as usize], row_width).height() + 2.0 * l.px(ROW_PADDING))
                .max(l.px(MIN_ROW_HEIGHT))
        };
        let count = rows.len() as i32;
        let mut first = self
            .first
            .clamp((self.index - MAX_ROWS + 1).max(0), self.index.max(0));
        let mut end = first;
        let mut used = 0.0;
        // Count a trailing gap so inserting and removing a row use identical measures.
        let limit = available + gap;
        while end < count && end - first < MAX_ROWS {
            let next = height_at(end) + gap;
            if end > self.index && end > first && used + next > limit {
                break;
            }
            while end > first && used + next > limit {
                used -= height_at(first) + gap;
                first += 1;
            }
            used += next;
            end += 1;
        }
        while end == count && first > 0 && end - first < MAX_ROWS {
            let previous = height_at(first - 1) + gap;
            if used + previous > limit {
                break;
            }
            used += previous;
            first -= 1;
        }
        self.first = first;
        self.shown = end - first;
        let height = top + preview_height.max(used - gap) + bottom;
        let x = (l.viewport.width as f32 - width) * 0.5;
        let center_y = (l.viewport.height as f32 - height) * 0.5;
        let y = if self.wallpaper_preview {
            l.px(96.0).min(center_y)
        } else {
            center_y
        };
        self.cover_bounds = Rect::new(
            if l.rtl {
                x + width - padding - preview_width
            } else {
                x + padding
            },
            y + top,
            preview_width,
            preview_height,
        );
        let row_x = x + padding + if l.rtl { 0.0 } else { cover_col };
        let mut row_y = y + top;
        for i in first..end {
            let h = height_at(i);
            self.row_bounds[(i - first) as usize] = Rect::new(row_x, row_y, row_width, h);
            row_y += h + gap;
        }
        Rect::new(x, y, width, height)
    }

    pub fn row(&self, i: i32) -> Rect {
        self.row_bounds[(i - self.first) as usize]
    }

    pub fn hit(&self, x: f32, y: f32) -> i32 {
        (self.first..self.first + self.shown)
            .find(|&i| contains(self.row(i), x, y))
            .unwrap_or(-1)
    }

    pub fn card(&self, l: &Layout, i: i32) -> Option<CardSurface> {
        if !(self.first..self.first + self.shown).contains(&i) {
            return None;
        }
        let selected = self.rows[i as usize].enabled && i == self.index;
        Some(CardSurface {
            bounds: self.row(i),
            radius: l.px(14.0),
            fill: if selected { 0.18 } else { 0.05 },
            ring: if selected { 0.92 } else { 0.12 },
            stroke: 2.0 * l.density,
        })
    }

    pub fn draw_card_content(
        &self,
        b: &mut Batch,
        t: &mut TextPainter<'_, '_>,
        l: &Layout,
        i: i32,
    ) {
        let r = self.row(i);
        let text = row_text(t, l, &self.rows[i as usize], r.w);
        let top = r.y + (r.h - text.height()) * 0.5;
        let inset = l.px(TEXT_INSET);
        text.label
            .draw(b, text_x(l, r, text.label, inset), top, 1.0, 1.0);
        text.detail.draw(
            b,
            text_x(l, r, text.detail, inset),
            top + text.label.h + text.gap,
            1.0,
            1.0,
        );
    }

    pub fn draw(
        &self,
        b: &mut Batch,
        t: &mut TextPainter<'_, '_>,
        l: &Layout,
        panel: Rect,
        skip: Option<i32>,
    ) {
        let padding = l.px(PADDING);
        let width = (panel.w - 2.0 * padding).max(1.0) as i32;
        let heading = t.fit(&self.title, TITLE, width, 1);
        heading.draw(
            b,
            text_x(l, panel, heading, padding),
            panel.y + l.px(TITLE_TOP),
            1.0,
            1.0,
        );
        if self.cover != 0 {
            draw_panel(b, self.cover_bounds, l.px(16.0), l.density, self.cover);
        }
        for i in (self.first..self.first + self.shown).filter(|i| Some(*i) != skip) {
            if let Some(card) = self.card(l, i) {
                card.draw(b, card.bounds, card.radius, 1.0);
                self.draw_card_content(b, t, l, i);
            }
        }
        let footer = t.fit(HINT, FOOTER, width, 1);
        footer.draw(
            b,
            text_x(l, panel, footer, padding),
            panel.bottom() - l.px(FOOTER_BOTTOM) - footer.h,
            1.0,
            1.0,
        );
        if self.shown > 0 && self.rows.len() as i32 > self.shown {
            let top = self.row(self.first).y;
            let h = self.row(self.first + self.shown - 1).bottom() - top;
            let mark = h * self.shown as f32 / self.rows.len() as f32;
            let x = if l.rtl {
                panel.x + l.px(10.0)
            } else {
                panel.right() - l.px(13.0)
            };
            let y = top + h * self.first as f32 / self.rows.len() as f32;
            round_box(
                b,
                Rect::new(x, y, l.px(3.0), mark),
                l.px(1.5),
                Color::rgb(0xffffff, 0.42),
                None,
            );
        }
    }
}
