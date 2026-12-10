use super::{blend_argb, channel, distance, rgb};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Bounds {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

impl Bounds {
    pub fn full(width: usize, height: usize) -> Self {
        Self {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        }
    }

    pub fn width(self) -> usize {
        self.right - self.left
    }

    pub fn height(self) -> usize {
        self.bottom - self.top
    }

    fn valid(self, image: &[u32], stride: usize) -> bool {
        stride > 0
            && self.left < self.right
            && self.top < self.bottom
            && self.right <= stride
            && self.bottom <= image.len() / stride
    }
}

#[derive(Clone, Copy)]
pub enum MatchMode {
    Alpha,
    Light(i32),
    Plate {
        threshold: i32,
        top: u32,
        bottom: u32,
        row_base: i32,
        row_count: i32,
    },
}

/// The exclusive bounds of the matching pixels in a region of a stride-wide image.
pub fn bounds(
    image: &[u32],
    stride: usize,
    area: Bounds,
    alpha_threshold: i32,
    mode: MatchMode,
) -> Option<Bounds> {
    if !area.valid(image, stride) {
        return None;
    }
    let mut result = Bounds {
        left: area.right,
        top: area.bottom,
        right: 0,
        bottom: 0,
    };
    for y in area.top..area.bottom {
        let row = &image[y * stride + area.left..y * stride + area.right];
        let row_color = match mode {
            MatchMode::Plate {
                top,
                bottom,
                row_base,
                row_count,
                ..
            } => {
                let share = (y as i64 - i64::from(row_base)) as f32 / row_count as f32;
                blend_argb(top, bottom, share)
            }
            _ => 0,
        };
        let matches = |&color: &u32| {
            channel(color, 24) > alpha_threshold
                && match mode {
                    MatchMode::Alpha => true,
                    MatchMode::Light(value) => {
                        channel(color, 16)
                            .min(channel(color, 8))
                            .min(channel(color, 0))
                            > value
                    }
                    MatchMode::Plate { threshold, .. } => distance(color, row_color) > threshold,
                }
        };
        if let Some(first) = row.iter().position(matches) {
            let last = first + row[first..].iter().rposition(matches).unwrap_or(0);
            result.left = result.left.min(area.left + first);
            result.right = result.right.max(area.left + last + 1);
            result.top = result.top.min(y);
            result.bottom = y + 1;
        }
    }
    (result.bottom != 0).then_some(result)
}

/// Per-channel upper median, accepted only when the band is mostly that colour.
pub fn band_color(image: &[u32], stride: usize, area: Bounds) -> Option<u32> {
    if !area.valid(image, stride) {
        return None;
    }
    let rows = image
        .chunks_exact(stride)
        .skip(area.top)
        .take(area.height());
    let mut red = [0usize; 256];
    let mut green = [0usize; 256];
    let mut blue = [0usize; 256];
    for row in rows.clone() {
        for &color in &row[area.left..area.right] {
            red[channel(color, 16) as usize] += 1;
            green[channel(color, 8) as usize] += 1;
            blue[channel(color, 0) as usize] += 1;
        }
    }
    let count = area.width() * area.height();
    let median = |bins: &[usize; 256]| {
        let mut seen = 0;
        for (value, &frequency) in bins.iter().enumerate() {
            seen += frequency;
            if seen > count / 2 {
                return value as i32;
            }
        }
        255
    };
    let color = rgb(median(&red), median(&green), median(&blue));
    let near = rows
        .flat_map(|row| &row[area.left..area.right])
        .filter(|&&pixel| distance(pixel, color) <= 48)
        .count();
    (near as f32 >= count as f32 * 0.6).then_some(color)
}

pub fn is_flat(pixels: &[u32]) -> bool {
    let Some(&center) = pixels.get(pixels.len() / 2) else {
        return false;
    };
    let center_alpha = channel(center, 24);
    let different = pixels
        .iter()
        .filter(|&&color| {
            distance(color, center) > 24 || (channel(color, 24) - center_alpha).abs() > 24
        })
        .count();
    different < pixels.len() / 20
}
