mod editor;
mod glyphs;
mod options;
mod quick;

pub use editor::{DockEditor, EDITOR_LABELS};
pub use options::{OptionRow, OptionsPanel};
pub use quick::{QuickSettings, SETTINGS_COUNT, SettingsData};

use super::{
    batch::{Batch, Color, alpha_stops, sample},
    chrome::Layout,
    text::{TextImage, TextPainter},
};
use crate::android::theme::{color, effects, layout::list, typography};
use crate::geometry::{Edge, Point, Rect, smooth_rect};

#[derive(Clone, Copy)]
pub struct CardSurface {
    pub bounds: Rect,
    pub radius: f32,
    pub fill: f32,
    pub ring: f32,
    pub stroke: f32,
}

impl CardSurface {
    fn list(l: &Layout, bounds: Rect, selected: bool) -> Self {
        Self {
            bounds,
            radius: l.px(list::ROW_RADIUS),
            fill: if selected {
                color::LIST_FOCUS_FILL
            } else {
                color::LIST_FILL
            },
            ring: if selected {
                color::LIST_FOCUS_RING
            } else {
                color::LIST_RING
            },
            stroke: effects::LIST_RING_WIDTH_DP * l.density,
        }
    }

    pub fn draw(self, b: &mut Batch, bounds: Rect, radius: f32, opacity: f32) {
        round_box(
            b,
            bounds,
            radius,
            Color::rgb(color::WHITE, self.fill * opacity),
            Some((Color::rgb(color::WHITE, self.ring * opacity), self.stroke)),
        );
    }
}

struct RowText {
    label: TextImage,
    detail: TextImage,
    gap: f32,
}

impl RowText {
    fn fit(
        t: &mut TextPainter<'_, '_>,
        l: &Layout,
        row: &str,
        detail: &str,
        enabled: bool,
        width: f32,
    ) -> Self {
        let width = (width - 2.0 * l.px(list::TEXT_INSET)).max(1.0) as i32;
        let style = if enabled {
            typography::ACTION_LABEL
        } else {
            typography::ACTION_DISABLED
        };
        let label = t.fit(row, style, width, 1);
        let detail = t.fit(detail, typography::ACTION_DETAIL, width, 1);
        let gap = if detail.h > 0.0 {
            l.px(list::TEXT_GAP)
        } else {
            0.0
        };
        Self { label, detail, gap }
    }

    fn height(&self) -> f32 {
        self.label.h + self.gap + self.detail.h
    }

    fn row_height(&self, l: &Layout) -> f32 {
        (self.height() + 2.0 * l.px(list::ROW_PADDING)).max(l.px(list::MIN_ROW_HEIGHT))
    }

    fn draw(&self, b: &mut Batch, l: &Layout, r: Rect) {
        let inset = l.px(list::TEXT_INSET);
        let top = r.y + (r.h - self.height()) * 0.5;
        self.label
            .draw(b, text_x(l, r, self.label, inset), top, 1.0, 1.0);
        self.detail.draw(
            b,
            text_x(l, r, self.detail, inset),
            top + self.label.h + self.gap,
            1.0,
            1.0,
        );
    }
}

fn round_box(b: &mut Batch, r: Rect, radius: f32, fill: Color, stroke: Option<(Color, f32)>) {
    let path = smooth_rect(r, radius, 0.0);
    b.shape(r, &path, fill, 0);
    if let Some((color, width)) = stroke
        && width > 0.0
        && color.alpha() > 0.0
    {
        let origin = Point::default();
        b.band(&path, origin, [-width, -0.5], |_| color, [1.0; 2]);
        b.band(&path, origin, [-0.5, 0.5], |_| color, [1.0, 0.0]);
    }
}

pub fn panel_rim(b: &mut Batch, r: Rect, path: &[Edge], density: f32, opacity: f32) {
    let stops = alpha_stops(color::WHITE, effects::GLASS_RIM, opacity);
    b.band(
        path,
        Point::default(),
        [-effects::GLASS_RIM_WIDTH_DP * density, 0.0],
        |p| sample(&stops, (p.y - r.y) / r.h),
        [1.0; 2],
    );
}

pub fn draw_panel(b: &mut Batch, r: Rect, radius: f32, density: f32, texture: u32) {
    let path = smooth_rect(r, radius, 0.0);
    b.shape(r, &path, Color::texture(1.0), texture);
    panel_rim(b, r, &path, density, 1.0);
}

fn text_x(l: &Layout, r: Rect, image: TextImage, padding: f32) -> f32 {
    if l.rtl {
        r.right() - padding - image.w
    } else {
        r.x + padding
    }
}
