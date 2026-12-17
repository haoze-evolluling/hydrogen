//! Lucide icon path data (https://lucide.dev, ISC license; see THIRD_PARTY_NOTICES.md).
//!
//! Paths are vendored from `lucide-static` 1.93.0, normalized to the 24x24
//! viewBox and rasterized through Android Canvas in `TextRasterizer`.

use super::batch::{Batch, Color};
use crate::geometry::Rect;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Icon {
    House,
    Sliders,
    Refresh,
    Download,
    Droplet,
    Image,
    Clock,
    Grid,
}

pub const VIEW_BOX: f32 = 24.0;
pub const STROKE_WIDTH: f32 = 2.0;

const HOUSE: &str = "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8 M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z";
const SLIDERS: &str =
    "M10 5H3 M12 19H3 M14 3v4 M16 17v4 M21 12h-9 M21 19h-5 M21 5h-7 M8 10v4 M8 12H3";
const REFRESH: &str = "M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8 M21 3v5h-5 M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16 M8 16H3v5";
const DOWNLOAD: &str = "M12 15V3 M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4 M0 0 m7 10 5 5 5-5";
const DROPLET: &str =
    "M12 22a7 7 0 0 0 7-7c0-2-1-3.9-3-5.5s-3.5-4-4-6.5c-.5 2.5-2 4.9-4 6.5S5 13 5 15a7 7 0 0 0 7 7";
const IMAGE: &str = "M5 3 H19 A2 2 0 0 1 21 5 V19 A2 2 0 0 1 19 21 H5 A2 2 0 0 1 3 19 V5 A2 2 0 0 1 5 3 Z M7 9 A2 2 0 1 0 11 9 A2 2 0 1 0 7 9 Z M0 0 m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21";
const CLOCK: &str = "M2 12 A10 10 0 1 0 22 12 A10 10 0 1 0 2 12 Z M12 6v6l4 2";
const GRID: &str = "M4 3 H9 A1 1 0 0 1 10 4 V9 A1 1 0 0 1 9 10 H4 A1 1 0 0 1 3 9 V4 A1 1 0 0 1 4 3 Z M15 3 H20 A1 1 0 0 1 21 4 V9 A1 1 0 0 1 20 10 H15 A1 1 0 0 1 14 9 V4 A1 1 0 0 1 15 3 Z M15 14 H20 A1 1 0 0 1 21 15 V20 A1 1 0 0 1 20 21 H15 A1 1 0 0 1 14 20 V15 A1 1 0 0 1 15 14 Z M4 14 H9 A1 1 0 0 1 10 15 V20 A1 1 0 0 1 9 21 H4 A1 1 0 0 1 3 20 V15 A1 1 0 0 1 4 14 Z";

impl Icon {
    pub fn path(self) -> &'static str {
        match self {
            Self::House => HOUSE,
            Self::Sliders => SLIDERS,
            Self::Refresh => REFRESH,
            Self::Download => DOWNLOAD,
            Self::Droplet => DROPLET,
            Self::Image => IMAGE,
            Self::Clock => CLOCK,
            Self::Grid => GRID,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct IconImage {
    pub texture: u32,
    pub size: f32,
}

impl IconImage {
    pub fn draw(self, batch: &mut Batch, x: f32, y: f32, color: Color) {
        if self.texture != 0 {
            batch.rect(Rect::new(x, y, self.size, self.size), color, self.texture);
        }
    }
}
