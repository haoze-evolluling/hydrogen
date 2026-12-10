use super::scan::{Bounds, MatchMode, bounds};
use super::{NEUTRAL, SOLID_ALPHA, channel, distance, hsv, rgb, round_java};

const PLATE_DISTANCE: i32 = 96;

fn hue_bin(color: u32) -> usize {
    let hsv = hsv(color);
    if hsv.saturation < 0.25 || hsv.value < 0.2 {
        return if hsv.value > 0.6 { 12 } else { 13 };
    }
    ((hsv.hue + 15.0) / 30.0) as usize % 12
}

/// Hue groups near each other contribute to the same logo colour.
pub fn multi_color(pixels: &[u32], plate: u32) -> bool {
    let mut bins = [0usize; 14];
    let plate_hue = (plate != 0).then(|| hue_bin(plate)).filter(|&bin| bin < 12);
    let mut total = 0usize;
    for &color in pixels {
        if channel(color, 24) < SOLID_ALPHA
            || (plate != 0 && distance(color, plate) < PLATE_DISTANCE)
        {
            continue;
        }
        let bin = hue_bin(color);
        if plate_hue.is_some_and(|p| bin == p || bin == (p + 1) % 12 || bin == (p + 11) % 12) {
            continue;
        }
        bins[bin] += 1;
        total += 1;
    }

    let cutoff = total as f32 * 0.08;
    let significant_hues = (0..12)
        .filter(|&i| {
            let previous = bins[(i + 11) % 12];
            let next = bins[(i + 1) % 12];
            let bin = bins[i];
            bin >= previous && bin >= next && (bin + previous + next) as f32 > cutoff
        })
        .count();
    let greys = bins[12..]
        .iter()
        .filter(|&&bin| bin as f32 > cutoff)
        .count();
    significant_hues + greys >= 2
}

fn weighted_color(pixels: &[u32], weight: impl Fn(u32) -> f64) -> u32 {
    let mut red = 0.0;
    let mut green = 0.0;
    let mut blue = 0.0;
    let mut total = 0.0;
    for &color in pixels {
        let weight = weight(color);
        red += f64::from(channel(color, 16)) * weight;
        green += f64::from(channel(color, 8)) * weight;
        blue += f64::from(channel(color, 0)) * weight;
        total += weight;
    }
    if total == 0.0 {
        return NEUTRAL;
    }
    rgb(
        round_java(red / total),
        round_java(green / total),
        round_java(blue / total),
    )
}

pub fn logo_tint(pixels: &[u32], plate: u32) -> u32 {
    weighted_color(pixels, |color| {
        if channel(color, 24) < SOLID_ALPHA || distance(color, plate) < PLATE_DISTANCE {
            return 0.0;
        }
        let hsv = hsv(color);
        f64::from(hsv.saturation * hsv.value) + 0.02
    })
}

pub fn dominant(pixels: &[u32]) -> u32 {
    weighted_color(pixels, |color| {
        if channel(color, 24) < 128 {
            return 0.0;
        }
        let hsv = hsv(color);
        f64::from(hsv.saturation * hsv.value * hsv.value) + 0.04
    })
}

pub fn keep_light(pixels: &mut [u32]) {
    for pixel in pixels {
        let low = channel(*pixel, 16)
            .min(channel(*pixel, 8))
            .min(channel(*pixel, 0));
        let keep = ((low - 115) as f32 / 115.0).clamp(0.0, 1.0);
        let alpha = round_java(f64::from(channel(*pixel, 24) as f32 * keep)) as u32;
        *pixel = (alpha << 24) | 0x00ffffff;
    }
}

pub fn whiten(pixels: &mut [u32]) {
    for pixel in pixels {
        *pixel |= 0x00ffffff;
    }
}

pub fn fills_canvas(pixels: &[u32], n: usize) -> bool {
    let Some(rect) = bounds(pixels, n, Bounds::full(n, n), SOLID_ALPHA, MatchMode::Alpha) else {
        return false;
    };
    let width = rect.width();
    width as f32 >= n as f32 * 0.88 && width.abs_diff(rect.height()) as f32 <= width as f32 * 0.06
}
