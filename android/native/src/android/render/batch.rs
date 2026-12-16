use super::{gl, shader};
use crate::geometry::{Edge, Point, Rect, Size};
use std::{mem, ptr};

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
    count: i32,
}

/// Painter-ordered triangles. Adjacent draws using one texture share a GL draw call.
#[derive(Default)]
pub struct Batch {
    program: u32,
    vao: u32,
    buffer: u32,
    has_storage: bool,
    white: u32,
    viewport: i32,
    crop: i32,
    shift_y: i32,
    opacity: i32,
    clip_rect: i32,
    clip_radius: i32,
    vertices: Vec<Vertex>,
    runs: Vec<Run>,
}

impl Batch {
    pub fn init(&mut self, shared: Option<&Batch>) -> bool {
        let (program, white) = if let Some(shared) = shared {
            (shared.program, shared.white)
        } else {
            let Some(program) = shader::program(
                "2D batch",
                include_str!("shaders/batch.vert"),
                include_str!("shaders/batch.frag"),
                "",
            ) else {
                return false;
            };
            (
                program,
                shader::texture_rgba(
                    Size {
                        width: 1,
                        height: 1,
                    },
                    4,
                    &[255; 4],
                ),
            )
        };
        self.program = program;
        self.white = white;
        self.viewport = shader::uniform(program, c"viewport");
        self.crop = shader::uniform(program, c"crop");
        self.shift_y = shader::uniform(program, c"shiftY");
        self.opacity = shader::uniform(program, c"opacity");
        self.clip_rect = shader::uniform(program, c"clipRect");
        self.clip_radius = shader::uniform(program, c"clipRadius");
        unsafe {
            gl::GenVertexArrays(1, &mut self.vao);
            gl::GenBuffers(1, &mut self.buffer);
            gl::BindVertexArray(self.vao);
            gl::BindBuffer(gl::ARRAY_BUFFER, self.buffer);
            let stride = mem::size_of::<Vertex>() as i32;
            for (i, size, offset) in [
                (0, 2, mem::offset_of!(Vertex, pos)),
                (1, 2, mem::offset_of!(Vertex, uv)),
                (2, 4, mem::offset_of!(Vertex, color)),
            ] {
                gl::VertexAttribPointer(
                    i,
                    size,
                    gl::FLOAT,
                    gl::FALSE,
                    stride,
                    ptr::without_provenance(offset),
                );
                gl::EnableVertexAttribArray(i);
            }
            gl::BindVertexArray(0);
        }
        shader::check("initialize 2D batch")
    }

    pub fn clear(&mut self) {
        self.vertices.clear();
        self.runs.clear();
    }
    pub fn mark(&self) -> usize {
        self.vertices.len()
    }

    fn use_texture(&mut self, texture: u32) {
        let texture = if texture == 0 { self.white } else { texture };
        let first = self.vertices.len() as i32;
        if let Some(last) = self.runs.last_mut() {
            if last.texture == texture {
                return;
            }
            last.count = first - last.first;
        }
        self.runs.push(Run {
            texture,
            first,
            count: 0,
        });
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

    pub fn upload(&mut self) {
        if let Some(last) = self.runs.last_mut() {
            last.count = self.vertices.len() as i32 - last.first;
        }
        if self.vertices.is_empty() && !self.has_storage {
            return;
        }
        self.has_storage = !self.vertices.is_empty();
        unsafe {
            gl::BindBuffer(gl::ARRAY_BUFFER, self.buffer);
            gl::BufferData(
                gl::ARRAY_BUFFER,
                mem::size_of_val(self.vertices.as_slice()) as isize,
                self.vertices.as_ptr().cast(),
                gl::STATIC_DRAW,
            );
        }
        self.vertices.clear();
    }

    pub fn draw(&self, view: Size, crop_texture: u32, crop_uv: Rect, shift_y: f32, opacity: f32) {
        self.draw_inner(view, crop_texture, crop_uv, shift_y, opacity, None);
    }

    pub fn draw_clipped(&self, view: Size, bounds: Rect, radius: f32, opacity: f32) {
        self.draw_inner(
            view,
            0,
            Rect::default(),
            0.0,
            opacity,
            Some((bounds, radius)),
        );
    }

    fn draw_inner(
        &self,
        view: Size,
        crop_texture: u32,
        crop_uv: Rect,
        shift_y: f32,
        opacity: f32,
        clip: Option<(Rect, f32)>,
    ) {
        if opacity <= 0.0 || self.runs.is_empty() {
            return;
        }
        unsafe {
            gl::Viewport(0, 0, view.width, view.height);
            gl::Enable(gl::BLEND);
            gl::BlendFunc(gl::ONE, gl::ONE_MINUS_SRC_ALPHA);
            gl::UseProgram(self.program);
            gl::Uniform2f(self.viewport, view.width as f32, view.height as f32);
            gl::Uniform1f(self.shift_y, shift_y);
            gl::Uniform1f(self.opacity, opacity);
            let (rect, radius) = clip.unwrap_or((Rect::default(), -1.0));
            gl::Uniform4f(self.clip_rect, rect.x, rect.y, rect.w, rect.h);
            gl::Uniform1f(self.clip_radius, radius);
            gl::BindVertexArray(self.vao);
            for run in &self.runs {
                let uv = if run.texture == crop_texture {
                    crop_uv
                } else {
                    Rect::new(0.0, 0.0, 1.0, 1.0)
                };
                gl::Uniform4f(self.crop, uv.x, uv.y, uv.w, uv.h);
                gl::BindTexture(gl::TEXTURE_2D, run.texture);
                gl::DrawArrays(gl::TRIANGLES, run.first, run.count);
            }
            gl::BindVertexArray(0);
        }
    }
}

/// CPU snapshots consumed by the wgpu `gpu::batch::record_batch` bridge. The
/// geometry stays owned by this file; only the plain float tuples cross over.
impl Batch {
    pub(crate) fn gpu_vertex_snapshot(&self) -> Vec<([f32; 2], [f32; 2], [f32; 4])> {
        self.vertices
            .iter()
            .map(|v| {
                (
                    [v.pos.x, v.pos.y],
                    [v.uv.x, v.uv.y],
                    [v.color.r, v.color.g, v.color.b, v.color.a],
                )
            })
            .collect()
    }

    pub(crate) fn gpu_run_snapshot(&self) -> Vec<(u32, u32, u32)> {
        let total = self.vertices.len() as i32;
        self.runs
            .iter()
            .enumerate()
            .map(|(index, run)| {
                let count = if index + 1 == self.runs.len() && run.count == 0 {
                    total - run.first
                } else {
                    run.count
                };
                (run.texture, run.first.max(0) as u32, count.max(0) as u32)
            })
            .collect()
    }
}
