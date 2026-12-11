use super::Scene;
use crate::android::render::{
    chrome::{CLOCK_LABEL, top_bar_rects},
    glass::GlassParams,
    text::TextPainter,
};
use crate::desktop::BlurMode;
use crate::geometry::{Point, Rect, Size, wallpaper_region_uv};

const TOP_DIM: f32 = 0.30;

impl Scene {
    /// The time and settings pills share the dock's glass so both sample the
    /// wallpaper continuously, even on frames that keep the recorded batches.
    pub(super) fn prepare_top_glass(
        &mut self,
        text: &mut TextPainter<'_, '_>,
        show_home: bool,
        blur_mode: BlurMode,
    ) -> bool {
        let label = text.get(&self.clock.top, CLOCK_LABEL);
        let l = &self.layout;
        // The chrome batch slides up with the library page; when the library
        // covers the home screen the pills stay at their resting position.
        let shift = if show_home {
            self.library * l.viewport.height as f32
        } else {
            0.0
        };
        let params = top_bar_rects(l, label.w).map(|r| {
            let position = Rect {
                y: r.y - shift,
                ..r
            };
            GlassParams {
                source: wallpaper_region_uv(self.image, l.viewport, position, self.wallpaper_zoom),
                previous: self.previous_wallpaper(position),
                size: Point::new(r.w, r.h),
                buffer: Size {
                    width: r.w as i32,
                    height: r.h as i32,
                },
                density: l.density,
                radius: r.h / 2.0,
                focus_x: 0.0,
                focus_y: 0.0,
                focus_alpha: 0.0,
                press: 0.0,
                blur_mode,
                dim: TOP_DIM,
            }
        });
        let wallpaper = self.wallpaper;
        self.top_glass
            .iter_mut()
            .zip(params)
            .all(|(glass, params)| glass.update(wallpaper, params))
    }
}
