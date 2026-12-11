use super::{channel, distance};

const RADIUS: usize = 2;
const EDGE_NOISE: i32 = 12;

fn rounded_byte(value: f32) -> u32 {
    let value = value.clamp(0.0, 255.0);
    let whole = value as u32;
    // Preserve Java half-up rounding, including values immediately below a half.
    whole + u32::from(value - whole as f32 >= 0.5)
}

fn unmix(color: u32, plate: u32, share: f32, shift: u32) -> u32 {
    let base = channel(plate, shift);
    rounded_byte(base as f32 + (channel(color, shift) - base) as f32 / share)
}

fn column_distance_ranges(window: &[u16], low: &mut [u16], high: &mut [u16]) {
    let width = low.len();
    let (first_row, remaining_rows) = window.split_at(width);
    low.copy_from_slice(first_row);
    high.copy_from_slice(first_row);
    for row in remaining_rows.chunks_exact(width) {
        for ((lo, hi), &d) in low.iter_mut().zip(high.iter_mut()).zip(row) {
            *lo = (*lo).min(d);
            *hi = (*hi).max(d);
        }
    }
}

/// Remove the background of an icon. The supplied plate colours define the image's rows.
pub fn remove_plate(
    pixels: &mut [u32],
    width: usize,
    plates: &[u32],
    white: bool,
    near: i32,
    far: i32,
) -> bool {
    let height = plates.len();
    let Some(count) = width.checked_mul(height) else {
        return false;
    };
    if width == 0 || height == 0 || near <= EDGE_NOISE || far <= near || count > pixels.len() {
        return false;
    }
    let mut distances = vec![0u16; count];
    for ((row, distances), &plate) in pixels
        .chunks_exact(width)
        .zip(distances.chunks_exact_mut(width))
        .zip(plates)
    {
        for (&pixel, d) in row.iter().zip(distances) {
            *d = if pixel >> 24 == 0 {
                0
            } else {
                distance(pixel, plate) as u16
            };
        }
    }

    let mut low = vec![0; width];
    let mut high = vec![0; width];
    for (y, (row, &plate)) in pixels.chunks_exact_mut(width).zip(plates).enumerate() {
        // Adjacent pixels share the vertical reductions of their 5×5 windows.
        let first = y.saturating_sub(RADIUS);
        let last = (y + RADIUS).min(height - 1);
        let window = &distances[first * width..(last + 1) * width];
        column_distance_ranges(window, &mut low, &mut high);

        for (x, pixel) in row.iter_mut().enumerate() {
            let color = *pixel;
            if color >> 24 == 0 {
                continue;
            }
            let mut rgb = if white { 0xffffff } else { color & 0xffffff };
            let d = i32::from(distances[y * width + x]);
            if d <= EDGE_NOISE {
                *pixel = rgb;
                continue;
            }
            let left = x.saturating_sub(RADIUS);
            let right = (x + RADIUS + 1).min(width);
            let near_plate = low[left..right].iter().any(|&d| i32::from(d) <= near);
            let local = if near_plate {
                high[left..right]
                    .iter()
                    .copied()
                    .map(i32::from)
                    .max()
                    .unwrap_or(d)
            } else {
                d
            };
            let share = if near_plate && local > near {
                ((d - EDGE_NOISE) as f32 / (local as f32 * 0.95 - EDGE_NOISE as f32))
                    .clamp(0.0, 1.0)
            } else {
                1.0
            };
            let coverage = ((local - near) as f32 / (far - near) as f32).clamp(0.0, 1.0);
            let alpha = rounded_byte((color >> 24) as f32 * (share * coverage));
            if !white && share > 0.0 && share < 1.0 {
                rgb = (unmix(color, plate, share, 16) << 16)
                    | (unmix(color, plate, share, 8) << 8)
                    | unmix(color, plate, share, 0);
            }
            *pixel = (alpha << 24) | rgb;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plate_output_keeps_transparent_pixels_and_unmixes_logo_edges() {
        let mut image = [0xff204060, 0xff303840, 0xff803c20, 0x00234567];
        assert!(remove_plate(&mut image, 4, &[0xff204060], false, 24, 112));
        assert_eq!(image, [0x00204060, 0x4e542600, 0xff803c20, 0x00234567]);
    }

    #[test]
    fn rounds_the_float_below_a_half_down() {
        assert_eq!(rounded_byte(f32::from_bits(0.5_f32.to_bits() - 1)), 0);
        assert_eq!(rounded_byte(0.5), 1);
    }
}
