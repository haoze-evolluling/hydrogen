use super::gpu::BatchVertex;
use crate::geometry::{Edge, Point, Rect, Size};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Color {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

impl Color {
    pub fn rgb(rgb: u32, alpha: f32) -> Self {
        let byte = |shift: u32| ((rgb >> shift) & 255) as f32 / 255.0;
        Self {
            r: byte(16),
            g: byte(8),
            b: byte(0),
            a: alpha,
        }
    }

    pub fn texture(alpha: f32) -> Self {
        Self {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: alpha,
        }
    }

    pub fn coverage(self, ratio: f32) -> Self {
        Self {
            a: self.a * ratio,
            ..self
        }
    }
    pub fn alpha(self) -> f32 {
        self.a
    }
}

pub fn alpha_stops<const N: usize>(
    rgb: u32,
    stops: [(f32, f32); N],
    opacity: f32,
) -> [(f32, Color); N] {
    stops.map(|(at, alpha)| (at, Color::rgb(rgb, alpha * opacity)))
}

pub fn sample(stops: &[(f32, Color)], t: f32) -> Color {
    let Some(&(mut start, mut a)) = stops.first() else {
        return Color::default();
    };
    for &(end, b) in stops {
        if t <= end {
            let f = if end > start {
                (t - start) / (end - start)
            } else {
                0.0
            };
            return Color {
                r: a.r + (b.r - a.r) * f,
                g: a.g + (b.g - a.g) * f,
                b: a.b + (b.b - a.b) * f,
                a: a.a + (b.a - a.a) * f,
            };
        }
        start = end;
        a = b;
    }
    a
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: Point,
    uv: Point,
    color: Color,
}

struct Run {
    texture: u32,
    first: i32,
}

/// Painter-ordered triangles. Adjacent draws using one texture share one draw
/// call. Pure CPU geometry: the wgpu command list is produced from snapshots
/// by `gpu::batch::record_batch`.
#[derive(Default)]
pub struct Batch {
    vertices: Vec<Vertex>,
    runs: Vec<Run>,
}

impl Batch {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.runs.clear();
    }
    pub fn mark(&self) -> usize {
        self.vertices.len()
    }

    fn use_texture(&mut self, texture: u32) {
        let first = self.vertices.len() as i32;
        if let Some(last) = self.runs.last()
            && last.texture == texture
        {
            return;
        }
        self.runs.push(Run { texture, first });
    }

    fn quad(&mut self, a: Vertex, b: Vertex, c: Vertex, d: Vertex) {
        self.vertices.extend_from_slice(&[a, b, c, a, c, d]);
    }

    fn rect_colors(&mut self, r: Rect, [tl, tr, br, bl]: [Color; 4]) {
        let v = |x, y, u, v, color| Vertex {
            pos: Point::new(x, y),
            uv: Point::new(u, v),
            color,
        };
        self.quad(
            v(r.x, r.y, 0.0, 0.0, tl),
            v(r.right(), r.y, 1.0, 0.0, tr),
            v(r.right(), r.bottom(), 1.0, 1.0, br),
            v(r.x, r.bottom(), 0.0, 1.0, bl),
        );
    }

    pub fn rect(&mut self, bounds: Rect, color: Color, texture: u32) {
        self.use_texture(texture);
        self.rect_colors(bounds, [color; 4]);
    }

    pub fn rect_uv(&mut self, bounds: Rect, color: Color, texture: u32, uv: Rect) {
        let start = self.mark();
        self.rect(bounds, color, texture);
        for vertex in &mut self.vertices[start..] {
            vertex.uv = Point::new(uv.x + vertex.uv.x * uv.w, uv.y + vertex.uv.y * uv.h);
        }
    }

    pub fn fill(&mut self, bounds: Rect, color: Color) {
        self.rect(bounds, color, 0);
    }

    pub fn gradient(&mut self, r: Rect, vertical: bool, stops: &[(f32, Color)]) {
        if let [(_, color)] = stops {
            self.fill(r, *color);
            return;
        }
        for stops in stops.windows(2) {
            let (start, a) = stops[0];
            let (end, b) = stops[1];
            let span = end - start;
            self.use_texture(0);
            if vertical {
                self.rect_colors(
                    Rect::new(r.x, r.y + start * r.h, r.w, span * r.h),
                    [a, a, b, b],
                );
            } else {
                self.rect_colors(
                    Rect::new(r.x + start * r.w, r.y, span * r.w, r.h),
                    [a, b, b, a],
                );
            }
        }
    }

    fn strip(
        &mut self,
        outline: &[Edge],
        shift: Point,
        inside: f32,
        outside: f32,
        vertex: impl Fn(Point, bool) -> Vertex,
    ) {
        let Some((first, rest)) = outline.split_first() else {
            return;
        };
        let pair = |edge: &Edge| {
            let point = edge.point + shift;
            (
                vertex(point + edge.normal * inside, false),
                vertex(point + edge.normal * outside, true),
            )
        };
        let first_pair = pair(first);
        let mut previous = first_pair;
        for next in rest.iter().map(pair).chain([first_pair]) {
            self.quad(previous.0, next.0, next.1, previous.1);
            previous = next;
        }
    }

    pub fn shape(&mut self, bounds: Rect, outline: &[Edge], color: Color, texture: u32) {
        self.paint_shape(bounds, outline, |_| color, texture);
    }

    pub fn paint_shape(
        &mut self,
        bounds: Rect,
        outline: &[Edge],
        paint: impl Fn(Point) -> Color,
        texture: u32,
    ) {
        let Some((first, rest)) = outline.split_first() else {
            return;
        };
        self.use_texture(texture);
        let vertex = |p: Point, fade| Vertex {
            pos: p,
            uv: Point::new((p.x - bounds.x) / bounds.w, (p.y - bounds.y) / bounds.h),
            color: paint(p).coverage(if fade { 0.0 } else { 1.0 }),
        };
        let center = vertex(
            Point::new(bounds.x + bounds.w / 2.0, bounds.y + bounds.h / 2.0),
            false,
        );
        let inner = |edge: &Edge| vertex(edge.point - edge.normal * 0.5, false);
        let first_vertex = inner(first);
        let mut previous = first_vertex;
        for next in rest.iter().map(inner).chain([first_vertex]) {
            self.vertices.extend_from_slice(&[center, previous, next]);
            previous = next;
        }
        self.strip(outline, Point::default(), -0.5, 0.5, vertex);
    }

    pub fn band(
        &mut self,
        outline: &[Edge],
        shift: Point,
        offsets: [f32; 2],
        paint: impl Fn(Point) -> Color,
        alpha: [f32; 2],
    ) {
        if outline.is_empty() {
            return;
        }
        self.use_texture(0);
        self.strip(outline, shift, offsets[0], offsets[1], |p, outer| Vertex {
            pos: p,
            uv: Point::default(),
            color: paint(p).coverage(alpha[usize::from(outer)]),
        });
    }

    /// Paints the band `band` relative to the outline along its normals
    /// (negative offsets point inward). Both edges get a feather of at most
    /// `pixel`, split evenly across the nominal boundary, so the 50% coverage
    /// line stays where the band ends.
    pub fn stroke(
        &mut self,
        outline: &[Edge],
        band: [f32; 2],
        pixel: f32,
        paint: &dyn Fn(Point) -> Color,
    ) {
        let aa = (band[1] - band[0]).min(pixel);
        let (inner, outer) = (band[0] - 0.5 * aa, band[1] + 0.5 * aa);
        let (start, end) = (band[0] + 0.5 * aa, band[1] - 0.5 * aa);
        let origin = Point::default();
        self.band(outline, origin, [inner, start], paint, [0.0, 1.0]);
        self.band(outline, origin, [start, end], paint, [1.0; 2]);
        self.band(outline, origin, [end, outer], paint, [1.0, 0.0]);
    }

    pub fn transform(
        &mut self,
        first: usize,
        pivot: Point,
        scale: Point,
        shift: Point,
        lean: f32,
        camera: f32,
    ) {
        if lean == 0.0 && scale == Point::new(1.0, 1.0) && shift == Point::default() {
            return;
        }
        let radians = lean * 0.017453293;
        let (sine, cosine) = (radians.sin(), radians.cos());
        for vertex in &mut self.vertices[first..] {
            let p = vertex.pos - pivot;
            let depth = camera / (camera + p.x * scale.x * sine).max(camera * 0.25);
            vertex.pos = pivot + shift + Point::new(p.x * scale.x * cosine, p.y * scale.y) * depth;
        }
    }

    pub fn scale(&mut self, first: usize, pivot: Point, x: f32, y: f32) {
        self.transform(first, pivot, Point::new(x, y), Point::default(), 0.0, 1.0);
    }

    pub fn translate(&mut self, first: usize, offset: Point) {
        for vertex in &mut self.vertices[first..] {
            vertex.pos = vertex.pos + offset;
        }
    }

    pub fn opacity(&mut self, first: usize, alpha: f32) {
        for vertex in &mut self.vertices[first..] {
            vertex.color.a *= alpha;
        }
    }

    pub fn tint(&mut self, first: usize, color: Color) {
        for vertex in &mut self.vertices[first..] {
            vertex.color.r *= color.r;
            vertex.color.g *= color.g;
            vertex.color.b *= color.b;
        }
    }

    /// Compatibility no-op: geometry stays in `vertices` until the frame is
    /// recorded; there is no longer a GL buffer upload step.
    pub fn upload(&mut self) {}

    pub fn draw(&self, view: Size, crop_texture: u32, crop_uv: Rect, shift_y: f32, opacity: f32) {
        crate::android::render::gpu::record_batch_current(
            self,
            view,
            crop_texture,
            crop_uv,
            shift_y,
            opacity,
            None,
        );
    }

    pub fn draw_clipped(&self, view: Size, bounds: Rect, radius: f32, opacity: f32) {
        crate::android::render::gpu::record_batch_current(
            self,
            view,
            0,
            Rect::default(),
            0.0,
            opacity,
            Some((bounds, radius)),
        );
    }
}

/// CPU snapshots consumed by the wgpu `gpu::batch::record_batch` bridge. The
/// geometry stays owned by this file; only the plain vertex data crosses over.
impl Batch {
    pub(crate) fn gpu_vertex_snapshot(&self) -> Vec<BatchVertex> {
        self.vertices
            .iter()
            .map(|v| BatchVertex {
                pos: [v.pos.x, v.pos.y],
                uv: [v.uv.x, v.uv.y],
                color: [v.color.r, v.color.g, v.color.b, v.color.a],
            })
            .collect()
    }

    pub(crate) fn gpu_run_count(&self) -> usize {
        self.runs.len()
    }

    pub(crate) fn gpu_run_snapshot(&self) -> Vec<(u32, u32, u32)> {
        let total = self.vertices.len() as i32;
        self.runs
            .iter()
            .enumerate()
            .map(|(index, run)| {
                let end = if index + 1 == self.runs.len() {
                    total
                } else {
                    self.runs[index + 1].first
                };
                (
                    run.texture,
                    run.first.max(0) as u32,
                    (end - run.first).max(0) as u32,
                )
            })
            .collect()
    }
}
