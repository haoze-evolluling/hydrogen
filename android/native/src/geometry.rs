use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
    pub fn length(self) -> f32 {
        self.x.hypot(self.y)
    }
}

impl Add for Point {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl Sub for Point {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl Mul<f32> for Point {
    type Output = Self;
    fn mul(self, scale: f32) -> Self {
        Self::new(self.x * scale, self.y * scale)
    }
}

/// Screen coordinates and bitmap UVs both start at the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl PixelRect {
    pub fn uv(self, image: Size) -> Rect {
        let (w, h) = (image.width as f32, image.height as f32);
        Rect::new(
            self.x as f32 / w,
            self.y as f32 / h,
            self.w as f32 / w,
            self.h as f32 / h,
        )
    }
}

fn crop_pixels(image: Size, viewport: Size, panel: Rect, zoom: f32) -> Rect {
    if image.width <= 0
        || image.height <= 0
        || viewport.width <= 0
        || viewport.height <= 0
        || panel.w <= 0.0
        || panel.h <= 0.0
        || zoom <= 0.0
    {
        return Rect::default();
    }
    let (iw, ih) = (image.width as f32, image.height as f32);
    let (vw, vh) = (viewport.width as f32, viewport.height as f32);
    let scale = (vw / iw).max(vh / ih) * zoom;
    let left = (vw - iw * scale) * 0.5;
    let top = (vh - ih * scale) * 0.5;
    Rect::new(
        (panel.x - left) / scale,
        (panel.y - top) / scale,
        panel.w / scale,
        panel.h / scale,
    )
}

pub fn wallpaper_uv(image: Size, viewport: Size, zoom: f32) -> Rect {
    wallpaper_region_uv(
        image,
        viewport,
        Rect::new(0.0, 0.0, viewport.width as f32, viewport.height as f32),
        zoom,
    )
}

pub fn wallpaper_region_uv(image: Size, viewport: Size, panel: Rect, zoom: f32) -> Rect {
    let src = crop_pixels(image, viewport, panel, zoom);
    if src.w <= 0.0 || src.h <= 0.0 {
        return Rect::default();
    }
    let (w, h) = (image.width as f32, image.height as f32);
    Rect::new(src.x / w, src.y / h, src.w / w, src.h / h)
}

pub fn wallpaper_source_rect(image: Size, viewport: Size, panel: Rect, zoom: f32) -> PixelRect {
    let src = crop_pixels(image, viewport, panel, zoom);
    if src.w <= 0.0 || src.h <= 0.0 {
        return PixelRect::default();
    }
    let round = |v: f32| (v + 0.5).floor() as i32;
    let x = round(src.x).clamp(0, image.width - 1);
    let y = round(src.y).clamp(0, image.height - 1);
    PixelRect {
        x,
        y,
        w: round(src.w).clamp(1, image.width - x),
        h: round(src.h).clamp(1, image.height - y),
    }
}

pub enum PathSegment {
    Move(Point),
    Line(Point),
    Cubic(Point, Point, Point),
}

/// Continuous corners shared by the GLES mesh and the Android bitmap clip.
pub fn trace_smooth_rect(
    top_left: Point,
    bottom_right: Point,
    radius: f32,
    smoothing: f32,
    mut add: impl FnMut(PathSegment),
) {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, SQRT_2};
    let budget = (bottom_right.x - top_left.x)
        .min(bottom_right.y - top_left.y)
        .max(0.0)
        / 2.0;
    let r = radius.clamp(0.0, budget);
    let s = if radius > 0.0 {
        (budget / radius - 1.0).clamp(0.0, smoothing)
    } else {
        0.0
    };
    let p = ((1.0 + s) * r).min(budget);
    let arc = (std::f64::consts::FRAC_PI_2 * f64::from(1.0 - s)) as f32;
    let alpha = (FRAC_PI_2 - arc) / 2.0;
    let beta = FRAC_PI_4 * s;
    let c = r * (alpha / 2.0).tan() * beta.cos();
    let d = c * beta.tan();
    let b = (p - (arc / 2.0).sin() * r * SQRT_2 - c - d) / 3.0;
    let a = 2.0 * b;
    let f0 = -FRAC_PI_4 - arc / 2.0;
    let f1 = -FRAC_PI_4 + arc / 2.0;
    let k = 4.0 / 3.0 * (arc / 4.0).tan() * r;
    let e0 = Point::new(-r + r * f0.cos(), r + r * f0.sin());
    let e1 = Point::new(-r + r * f1.cos(), r + r * f1.sin());
    add(PathSegment::Move(Point::new(top_left.x + p, top_left.y)));
    let mut corner = |vertex: Point, u: Point, v: Point| {
        let at = |x, y| vertex + u * x + v * y;
        add(PathSegment::Line(at(-p, 0.0)));
        if r == 0.0 {
            return;
        }
        add(PathSegment::Cubic(
            at(-p + a, 0.0),
            at(-p + a + b, 0.0),
            at(-p + a + b + c, d),
        ));
        add(PathSegment::Cubic(
            at(e0.x - k * f0.sin(), e0.y + k * f0.cos()),
            at(e1.x + k * f1.sin(), e1.y - k * f1.cos()),
            at(e1.x, e1.y),
        ));
        add(PathSegment::Cubic(
            at(0.0, p - a - b),
            at(0.0, p - a),
            at(0.0, p),
        ));
    };
    corner(
        Point::new(bottom_right.x, top_left.y),
        Point::new(1.0, 0.0),
        Point::new(0.0, 1.0),
    );
    corner(bottom_right, Point::new(0.0, 1.0), Point::new(-1.0, 0.0));
    corner(
        Point::new(top_left.x, bottom_right.y),
        Point::new(-1.0, 0.0),
        Point::new(0.0, -1.0),
    );
    corner(top_left, Point::new(0.0, -1.0), Point::new(1.0, 0.0));
}

#[derive(Clone, Copy)]
pub struct Edge {
    pub point: Point,
    /// Miter for offsetting both adjacent edges by one pixel.
    pub normal: Point,
}

pub fn smooth_rect(rect: Rect, radius: f32, smoothing: f32) -> Vec<Edge> {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return Vec::new();
    }
    let mut points: Vec<Point> = Vec::new();
    let append = |points: &mut Vec<Point>, point: Point| {
        if points
            .last()
            .is_none_or(|last| (point - *last).length() > 0.001)
        {
            points.push(point);
        }
    };
    trace_smooth_rect(
        Point::new(rect.x, rect.y),
        Point::new(rect.right(), rect.bottom()),
        radius,
        smoothing,
        |segment| {
            match segment {
                PathSegment::Move(point) | PathSegment::Line(point) => append(&mut points, point),
                PathSegment::Cubic(b, c, d) => {
                    let a = points[points.len() - 1];
                    // Subdivide long curves more finely on 4K surfaces.
                    let bend = (a - b * 2.0 + c).length() + (b - c * 2.0 + d).length();
                    let steps = ((bend.sqrt() * 2.0).ceil() as i32).clamp(1, 64);
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        let s = 1.0 - t;
                        append(
                            &mut points,
                            a * (s * s * s)
                                + b * (3.0 * s * s * t)
                                + c * (3.0 * s * t * t)
                                + d * (t * t * t),
                        );
                    }
                }
            }
        },
    );
    if points.len() > 1 && (points[0] - points[points.len() - 1]).length() < 0.001 {
        points.pop();
    }
    let normal = |delta: Point| {
        let len = delta.length();
        Point::new(delta.y / len, -delta.x / len)
    };
    let count = points.len();
    if count < 3 {
        return Vec::new();
    }
    points
        .iter()
        .enumerate()
        .map(|(i, &point)| {
            let n1 = normal(point - points[(i + count - 1) % count]);
            let n2 = normal(points[(i + 1) % count] - point);
            Edge {
                point,
                normal: (n1 + n2) * (1.0 / (1.0 + n1.x * n2.x + n1.y * n2.y)),
            }
        })
        .collect()
}
