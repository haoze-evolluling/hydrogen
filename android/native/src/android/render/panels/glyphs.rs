use super::round_box;
use crate::android::render::batch::{Batch, Color};
use crate::android::theme::{color, layout::top_bar as top};
use crate::geometry::{Edge, Point, Rect, smooth_rect};

fn polygon(b: &mut Batch, r: Rect, points: &[Point], color: Color) {
    let (mut l, mut t, mut right, mut bottom) = (r.right(), r.bottom(), r.x, r.y);
    let mut path = Vec::with_capacity(points.len());
    for &point in points {
        l = l.min(point.x);
        t = t.min(point.y);
        right = right.max(point.x);
        bottom = bottom.max(point.y);
        path.push(Edge {
            point,
            normal: Point::default(),
        });
    }
    b.shape(Rect::new(l, t, right - l, bottom - t), &path, color, 0);
}

fn disc(b: &mut Batch, p: Point, r: f32, color: Color) {
    let rect = Rect::new(p.x - r, p.y - r, 2.0 * r, 2.0 * r);
    b.shape(rect, &smooth_rect(rect, r, 0.0), color, 0);
}

fn line(b: &mut Batch, a: Point, c: Point, width: f32, color: Color) {
    let d = c - a;
    let len = d.length();
    if len == 0.0 {
        return;
    }
    let n = Point::new(-d.y / len * width / 2.0, d.x / len * width / 2.0);
    let path = [a + n, c + n, c - n, a - n].map(|point| Edge {
        point,
        normal: Point::default(),
    });
    let rect = Rect::new(
        a.x.min(c.x) - width / 2.0,
        a.y.min(c.y) - width / 2.0,
        (a.x - c.x).abs() + width,
        (a.y - c.y).abs() + width,
    );
    b.shape(rect, &path, color, 0);
    disc(b, a, width / 2.0, color);
    disc(b, c, width / 2.0, color);
}

pub fn glyph(b: &mut Batch, r: Rect, kind: usize) {
    let point = |x, y| Point::new(r.x + r.w * x, r.y + r.h * y);
    let rect = |x, y, w, h| Rect::new(r.x + r.w * x, r.y + r.h * y, r.w * w, r.h * h);
    let white = Color::rgb(color::WHITE, color::QUICK_GLYPH_ALPHA);
    match kind {
        0 => {
            polygon(
                b,
                r,
                &[point(0.14, 0.48), point(0.5, 0.16), point(0.86, 0.48)],
                white,
            );
            b.fill(rect(0.22, 0.48, 0.56, 0.14), white);
            b.fill(rect(0.22, 0.62, 0.22, 0.22), white);
            b.fill(rect(0.56, 0.62, 0.22, 0.22), white);
        }
        1 => {
            for (x, y) in top::SETTINGS_SLIDERS {
                line(
                    b,
                    point(top::SLIDER_RAIL_CENTER_INSET, y),
                    point(1.0 - top::SLIDER_RAIL_CENTER_INSET, y),
                    r.h * (2.0 * top::SLIDER_RAIL_RADIUS),
                    white.coverage(color::QUICK_GLYPH_SECONDARY),
                );
                disc(b, point(x, y), r.h * top::SLIDER_KNOB_RADIUS, white);
            }
        }
        2 => {
            let arc = |a: f32| point(0.5 + 0.31 * a.cos(), 0.5 + 0.31 * a.sin());
            let mut prev = arc(0.610865);
            for i in 1..=48 {
                let next = arc((35.0 + i as f32 * 285.0 / 48.0) * 0.017453293);
                line(b, prev, next, r.w * 0.09, white);
                prev = next;
            }
            let tip = point(0.804056, 0.195944);
            polygon(
                b,
                r,
                &[
                    tip,
                    tip + Point::new(-r.w * 0.21, -r.h * 0.02),
                    tip + Point::new(-r.w * 0.03, -r.h * 0.21),
                ],
                white,
            );
        }
        3 => {
            line(b, point(0.5, 0.14), point(0.5, 0.56), r.w * 0.11, white);
            polygon(
                b,
                r,
                &[point(0.3, 0.42), point(0.7, 0.42), point(0.5, 0.68)],
                white,
            );
            line(
                b,
                point(0.22, 0.84),
                point(0.78, 0.84),
                r.w * 0.11,
                white.coverage(color::QUICK_GLYPH_SECONDARY),
            );
        }
        4 => {
            let mut points = vec![point(0.5, 0.08)];
            let mut cubic = |a: Point, c: Point, d: Point, e: Point| {
                for i in 1..=12 {
                    let t = i as f32 / 12.0;
                    let s = 1.0 - t;
                    points.push(
                        a * (s * s * s)
                            + c * (3.0 * s * s * t)
                            + d * (3.0 * s * t * t)
                            + e * (t * t * t),
                    );
                }
            };
            cubic(
                point(0.5, 0.08),
                point(0.63, 0.29),
                point(0.82, 0.47),
                point(0.82, 0.65),
            );
            cubic(
                point(0.82, 0.65),
                point(0.82, 0.84),
                point(0.68, 0.93),
                point(0.5, 0.93),
            );
            cubic(
                point(0.5, 0.93),
                point(0.32, 0.93),
                point(0.18, 0.84),
                point(0.18, 0.65),
            );
            cubic(
                point(0.18, 0.65),
                point(0.18, 0.47),
                point(0.37, 0.29),
                point(0.5, 0.08),
            );
            polygon(b, r, &points, white);
        }
        5 => {
            round_box(
                b,
                rect(0.1, 0.18, 0.8, 0.64),
                r.w * 0.1,
                Color::default(),
                Some((white, r.w * 0.065)),
            );
            disc(b, point(0.34, 0.38), r.w * 0.07, white);
            polygon(
                b,
                r,
                &[
                    point(0.19, 0.74),
                    point(0.42, 0.5),
                    point(0.55, 0.63),
                    point(0.72, 0.43),
                    point(0.84, 0.74),
                ],
                white,
            );
        }
        6 => {
            round_box(
                b,
                rect(0.13, 0.13, 0.74, 0.74),
                r.w * 0.37,
                Color::default(),
                Some((white, r.w * 0.071)),
            );
            line(b, point(0.5, 0.31), point(0.5, 0.51), r.w * 0.074, white);
            line(b, point(0.5, 0.51), point(0.66, 0.6), r.w * 0.074, white);
        }
        _ => {
            for y in [0.15, 0.54] {
                for x in [0.12, 0.53] {
                    round_box(b, rect(x, y, 0.35, 0.31), r.w * 0.065, white, None);
                }
            }
        }
    }
}
