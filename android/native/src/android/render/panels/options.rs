use super::{CardSurface, RowText, draw_panel, round_box, text_x};
use crate::android::render::{
    batch::{Batch, Color},
    chrome::{Layout, contains},
    home::{LEFT, UP},
    text::TextPainter,
};
use crate::android::theme::{
    color,
    layout::{TILE_ASPECT, list, options, panel},
    typography,
};
use crate::geometry::Rect;

const HINT: &str = "按 ↑ ↓ 选择 · OK 确认 · 返回键返回";
use options::MAX_ROWS;

pub struct OptionRow {
    pub label: String,
    pub detail: String,
    pub enabled: bool,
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
            .px(if cover {
                options::WIDTH_WITH_PREVIEW
            } else {
                options::WIDTH
            })
            .min(l.viewport.width as f32 - l.px(panel::VIEWPORT_INSET));
        let padding = l.px(list::PADDING);
        let text_width = (width - 2.0 * padding).max(1.0) as i32;
        let top = l.px(list::TITLE_TOP)
            + t.fit(&self.title, typography::PANEL_TITLE, text_width, 1).h
            + l.px(list::SECTION_GAP);
        let bottom = l.px(list::FOOTER_BOTTOM)
            + t.fit(HINT, typography::PANEL_HINT, text_width, 1).h
            + l.px(list::SECTION_GAP);
        let available =
            (l.viewport.height as f32 - l.px(panel::VIEWPORT_INSET) - top - bottom).max(0.0);
        let preview_width = if cover {
            ((width - l.px(options::PREVIEW_WIDTH_INSET)) * options::PREVIEW_WIDTH_RATIO)
                .clamp(0.0, l.px(options::PREVIEW_MAX_WIDTH))
        } else {
            0.0
        };
        let preview_height = preview_width * TILE_ASPECT;
        let cover_col = if cover {
            preview_width + l.px(options::PREVIEW_GAP)
        } else {
            0.0
        };
        let row_width = width - 2.0 * padding - cover_col;
        let gap = l.px(list::ROW_GAP);
        let rows = &self.rows;
        let mut height_at = |i: i32| {
            let row = &rows[i as usize];
            RowText::fit(t, l, &row.label, &row.detail, row.enabled, row_width).row_height(l)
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
            l.px(panel::PREFERRED_TOP).min(center_y)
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
        Some(CardSurface::list(l, self.row(i), selected))
    }

    pub fn draw_card_content(
        &self,
        b: &mut Batch,
        t: &mut TextPainter<'_, '_>,
        l: &Layout,
        i: i32,
    ) {
        let r = self.row(i);
        let row = &self.rows[i as usize];
        RowText::fit(t, l, &row.label, &row.detail, row.enabled, r.w).draw(b, l, r);
    }

    pub fn draw(
        &self,
        b: &mut Batch,
        t: &mut TextPainter<'_, '_>,
        l: &Layout,
        panel: Rect,
        skip: Option<i32>,
    ) {
        let padding = l.px(list::PADDING);
        let width = (panel.w - 2.0 * padding).max(1.0) as i32;
        let heading = t.fit(&self.title, typography::PANEL_TITLE, width, 1);
        heading.draw(
            b,
            text_x(l, panel, heading, padding),
            panel.y + l.px(list::TITLE_TOP),
            1.0,
            1.0,
        );
        if self.cover != 0 {
            draw_panel(
                b,
                self.cover_bounds,
                l.px(options::PREVIEW_RADIUS),
                l.density,
                self.cover,
            );
        }
        for i in (self.first..self.first + self.shown).filter(|i| Some(*i) != skip) {
            if let Some(card) = self.card(l, i) {
                card.draw(b, card.bounds, card.radius, 1.0);
                self.draw_card_content(b, t, l, i);
            }
        }
        let footer = t.fit(HINT, typography::PANEL_HINT, width, 1);
        footer.draw(
            b,
            text_x(l, panel, footer, padding),
            panel.bottom() - l.px(list::FOOTER_BOTTOM) - footer.h,
            1.0,
            1.0,
        );
        if self.shown > 0 && self.rows.len() as i32 > self.shown {
            let top = self.row(self.first).y;
            let h = self.row(self.first + self.shown - 1).bottom() - top;
            let mark = h * self.shown as f32 / self.rows.len() as f32;
            let x = if l.rtl {
                panel.x + l.px(options::SCROLLBAR_INSET)
            } else {
                panel.right() - l.px(options::SCROLLBAR_INSET + options::SCROLLBAR_WIDTH)
            };
            let y = top + h * self.first as f32 / self.rows.len() as f32;
            round_box(
                b,
                Rect::new(x, y, l.px(options::SCROLLBAR_WIDTH), mark),
                l.px(options::SCROLLBAR_WIDTH * 0.5),
                Color::rgb(color::WHITE, color::LIST_SCROLLBAR),
                None,
            );
        }
    }
}
