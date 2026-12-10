mod editor;
mod glyphs;
mod options;
mod quick;

pub use editor::{DockEditor, EDITOR_LABELS};
pub use options::{OptionRow, OptionsPanel};
pub use quick::{QuickSettings, SETTINGS_COUNT, SettingsData};

use super::{
    batch::{Batch, Color, sample},
    chrome::Layout,
    text::TextImage,
};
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
    pub fn draw(self, b: &mut Batch, bounds: Rect, radius: f32, opacity: f32) {
        round_box(
            b,
            bounds,
            radius,
            Color::rgb(0xffffff, self.fill * opacity),
            Some((Color::rgb(0xffffff, self.ring * opacity), self.stroke)),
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
    b.band(
        path,
        Point::default(),
        [-density, 0.0],
        |p| {
            sample(
                &[
                    (0.0, Color::rgb(0xffffff, 0.56)),
                    (0.3, Color::rgb(0xffffff, 0.24)),
                    (0.72, Color::rgb(0xffffff, 0.12)),
                    (1.0, Color::rgb(0xffffff, 0.1)),
                ],
                (p.y - r.y) / r.h,
            )
            .coverage(opacity)
        },
        [1.0; 2],
    );
}

pub fn draw_panel(b: &mut Batch, r: Rect, radius: f32, density: f32, texture: u32) {
    let path = smooth_rect(r, radius, 0.0);
    b.shape(r, &path, Color::rgb(0xffffff, 1.0), texture);
    panel_rim(b, r, &path, density, 1.0);
}

fn text_x(l: &Layout, r: Rect, image: TextImage, padding: f32) -> f32 {
    if l.rtl {
        r.right() - padding - image.w
    } else {
        r.x + padding
    }
}
