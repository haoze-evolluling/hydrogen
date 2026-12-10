mod plate;
mod scan;
mod stats;

pub use plate::remove_plate;
pub use scan::{Bounds, MatchMode, band_color, bounds, is_flat};
pub use stats::{dominant, fills_canvas, keep_light, logo_tint, multi_color, whiten};

pub(crate) const SOLID_ALPHA: i32 = 200;
pub(crate) const NEUTRAL: u32 = 0xff3a3a3c;

#[inline]
pub(crate) fn channel(color: u32, shift: u32) -> i32 {
    ((color >> shift) & 255) as i32
}

#[inline]
pub(crate) fn distance(a: u32, b: u32) -> i32 {
    (channel(a, 16) - channel(b, 16)).abs()
        + (channel(a, 8) - channel(b, 8)).abs()
        + (channel(a, 0) - channel(b, 0)).abs()
}

#[inline]
pub(crate) fn round_java(value: f64) -> i32 {
    (value + 0.5).floor() as i32
}

pub(crate) fn rgb(red: i32, green: i32, blue: i32) -> u32 {
    0xff000000 | (red as u32) << 16 | (green as u32) << 8 | blue as u32
}

pub(crate) fn blend_argb(from: u32, to: u32, ratio: f32) -> u32 {
    let rest = 1.0 - ratio;
    let blend = |shift| {
        (channel(from, shift) as f32 * rest + channel(to, shift) as f32 * ratio) as i32 as u32
    };
    (blend(24) << 24) | (blend(16) << 16) | (blend(8) << 8) | blend(0)
}

pub(crate) struct Hsv {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
}

pub(crate) fn hsv(color: u32) -> Hsv {
    let red = channel(color, 16) as f32;
    let green = channel(color, 8) as f32;
    let blue = channel(color, 0) as f32;
    let max = red.max(green).max(blue);
    let min = red.min(green).min(blue);
    let delta = max - min;
    let saturation = if max == 0.0 { 0.0 } else { delta / max };
    let mut hue = 0.0;
    if delta != 0.0 {
        hue = if red == max {
            (green - blue) / delta
        } else if green == max {
            (blue - red) / delta + 2.0
        } else {
            (red - green) / delta + 4.0
        } * 60.0;
        if hue < 0.0 {
            hue += 360.0;
        }
    }
    Hsv {
        hue,
        saturation,
        value: max / 255.0,
    }
}
