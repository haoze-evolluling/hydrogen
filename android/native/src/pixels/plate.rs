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
    const ROWS: usize = 2 * RADIUS + 1;
    let mut distances = vec![0u16; width * height.min(ROWS)];
    let mut next = 0;
    let mut low = vec![0; width];
    let mut high = vec![0; width];
    for (y, &plate) in plates.iter().enumerate() {
        let first = y.saturating_sub(RADIUS);
        let last = (y + RADIUS).min(height - 1);
        // Read ahead before modifying the source. Each original row stays until its last window.
        while next <= last {
            let slot = &mut distances[(next % ROWS) * width..][..width];
            for (&pixel, d) in pixels[next * width..][..width].iter().zip(slot) {
                *d = if pixel >> 24 == 0 {
                    0
                } else {
                    distance(pixel, plates[next]) as u16
                };
            }
            next += 1;
        }
        let row_at = |i: usize| &distances[(i % ROWS) * width..][..width];
        low.copy_from_slice(row_at(first));
        high.copy_from_slice(row_at(first));
        for i in first + 1..=last {
            for ((lo, hi), &d) in low.iter_mut().zip(&mut high).zip(row_at(i)) {
                *lo = (*lo).min(d);
                *hi = (*hi).max(d);
            }
        }

        let row = &mut pixels[y * width..][..width];
        for (x, (pixel, &d)) in row.iter_mut().zip(row_at(y)).enumerate() {
            let color = *pixel;
            if color >> 24 == 0 {
                continue;
            }
            let mut rgb = if white { 0xffffff } else { color & 0xffffff };
            let d = i32::from(d);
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
    fn vertical_windows_keep_original_distances_across_row_reuse() {
        let distances = [8, 38, 120, 27, 28, 12, 90, 27, 18, 140, 14, 20];
        let plates: Vec<_> = (0..distances.len() as u32)
            .map(|y| 0xff202020 + y)
            .collect();
        let mut pixels: Vec<_> = plates
            .iter()
            .zip(distances)
            .map(|(&plate, distance)| plate + (distance << 16))
            .collect();
        assert!(remove_plate(&mut pixels, 1, &plates, true, 24, 96));
        let alpha: Vec<_> = pixels.iter().map(|pixel| pixel >> 24).collect();
        assert_eq!(alpha, [0, 65, 255, 38, 40, 0, 234, 32, 13, 255, 4, 17]);
    }

    #[test]
    fn rounds_the_float_below_a_half_down() {
        assert_eq!(rounded_byte(f32::from_bits(0.5_f32.to_bits() - 1)), 0);
        assert_eq!(rounded_byte(0.5), 1);
    }
}
