use super::{gl, shader};
use crate::android::theme::{color, effects::glass as spec};
use crate::desktop::BlurMode;
use crate::geometry::{Point, Rect, Size};
use std::ptr;

const CROP: &str = include_str!("shaders/glass-crop.frag");
const BLUR: &str = include_str!("shaders/glass-blur.frag");
const SURFACE: &str = include_str!("shaders/glass-surface.frag");

fn surface_defines() -> String {
    shader::style_defines(
        &[
            ("LENS_DISPERSION", spec::LENS_DISPERSION),
            ("LENS_CORNER_GRADIENT", spec::LENS_CORNER_GRADIENT),
            ("TINT_GRADIENT", spec::TINT_GRADIENT),
            ("TINT_PRESS", spec::TINT_PRESS),
            ("SHEEN_HEIGHT", spec::SHEEN_HEIGHT),
            ("SHEEN_TOP", spec::SHEEN_TOP),
            ("SHEEN_MIDDLE", spec::SHEEN_MIDDLE),
            ("SHEEN_BOTTOM", spec::SHEEN_BOTTOM),
            ("SHEEN_PRESS", spec::SHEEN_PRESS),
            ("LIGHT_RADIUS", spec::LIGHT_RADIUS),
            ("LIGHT_CORE", spec::LIGHT_CORE),
            ("LIGHT_CENTER", spec::LIGHT_CENTER),
            ("LIGHT_EDGE", spec::LIGHT_EDGE),
            ("LIGHT_PRESS", spec::LIGHT_PRESS),
            ("SHADE_START", spec::SHADE_START),
            ("SHADE_ALPHA", spec::SHADE_ALPHA),
            ("SHADE_PRESS", spec::SHADE_PRESS),
        ],
        &[
            ("GLASS_TINT", color::GLASS_TINT),
            ("GLASS_LIGHT", color::ACCENT),
            ("GLASS_SHEEN", color::WHITE),
        ],
    )
}

#[derive(Default)]
struct Target {
    texture: u32,
    framebuffer: u32,
    size: Option<Size>,
}

impl Target {
    fn bind(&mut self, size: Size) -> bool {
        if self.texture == 0 {
            self.texture = shader::new_texture();
        }
        unsafe {
            if self.framebuffer == 0 {
                gl::GenFramebuffers(1, &mut self.framebuffer);
            }
            gl::BindFramebuffer(gl::FRAMEBUFFER, self.framebuffer);
            gl::Viewport(0, 0, size.width, size.height);
            // This target owns its attachment. Its completeness only changes on allocation.
            if self.size == Some(size) {
                return true;
            }
            self.size = None;
            gl::BindTexture(gl::TEXTURE_2D, self.texture);
            gl::TexImage2D(
                gl::TEXTURE_2D,
                0,
                gl::RGBA8 as i32,
                size.width,
                size.height,
                0,
                gl::RGBA,
                gl::UNSIGNED_BYTE,
                ptr::null(),
            );
            gl::FramebufferTexture2D(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_2D,
                self.texture,
                0,
            );
            let status = gl::CheckFramebufferStatus(gl::FRAMEBUFFER);
            if status == gl::FRAMEBUFFER_COMPLETE {
                self.size = Some(size);
                return true;
            }
            shader::log(
                true,
                &format!(
                    "Glass framebuffer {}x{}: status 0x{status:x}",
                    size.width, size.height
                ),
            );
        }
        false
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct WallpaperSample {
    pub texture: u32,
    pub source: Rect,
    pub opacity: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub struct GlassParams {
    pub source: Rect,
    pub previous: Option<WallpaperSample>,
    pub size: Point,
    pub buffer: Size,
    pub density: f32,
    pub radius: f32,
    pub focus_x: f32,
    pub focus_alpha: f32,
    pub press: f32,
    pub blur_mode: BlurMode,
    pub dim: f32,
    pub focus_y: f32,
}

#[derive(Clone, Copy, Default)]
pub struct GlassPrograms {
    crop: u32,
    blur: u32,
    surface: u32,
    source_uv: i32,
    previous_uv: i32,
    previous_opacity: i32,
    sample_footprint: i32,
    axis: i32,
    center_weight: i32,
    taps: i32,
    size: i32,
    focus: i32,
    radius: i32,
    height: i32,
    amount: i32,
    lens_enabled: i32,
    light: i32,
    dim: i32,
    focus_y: i32,
    max_texture: i32,
}

impl GlassPrograms {
    pub fn create(sdk: i32) -> Option<Self> {
        let mut programs = Self::default();
        let vertex = shader::PANEL_VERTEX;
        let crop_defines = shader::style_defines(
            &[
                ("GLASS_SATURATION", spec::SATURATION),
                ("GLASS_CONTRAST", spec::CONTRAST),
            ],
            &[],
        );
        let crop = shader::program("wallpaper slice", vertex, CROP, &crop_defines)?;
        programs.crop = crop;
        programs.source_uv = shader::uniform(crop, c"source");
        programs.previous_uv = shader::uniform(crop, c"previousSource");
        programs.previous_opacity = shader::uniform(crop, c"previousOpacity");
        programs.sample_footprint = shader::uniform(crop, c"sampleFootprint");
        unsafe {
            gl::UseProgram(crop);
            gl::Uniform1i(shader::uniform(crop, c"previousWallpaper"), 1);
        }
        if sdk >= 31
            && let Some(blur) = shader::program("glass blur", vertex, BLUR, "")
        {
            programs.blur = blur;
            programs.axis = shader::uniform(blur, c"axis");
            programs.center_weight = shader::uniform(blur, c"centerWeight");
            programs.taps = shader::uniform(blur, c"taps[0]");
        }
        let defines = surface_defines();
        let surface = (sdk >= 33 && programs.blur != 0)
            .then(|| {
                shader::program(
                    "glass lens",
                    vertex,
                    SURFACE,
                    &format!("{defines}#define LIQUID_LENS\n"),
                )
            })
            .flatten()
            .or_else(|| shader::program("glass surface", vertex, SURFACE, &defines));
        let surface = surface?;
        programs.surface = surface;
        programs.size = shader::uniform(surface, c"size");
        programs.focus = shader::uniform(surface, c"focusX");
        programs.light = shader::uniform(surface, c"lightState");
        programs.dim = shader::uniform(surface, c"dim");
        programs.focus_y = shader::uniform(surface, c"focusY");
        programs.radius = shader::uniform(surface, c"cornerRadius");
        programs.height = shader::uniform(surface, c"refractionHeight");
        programs.amount = shader::uniform(surface, c"refractionAmount");
        programs.lens_enabled = shader::uniform(surface, c"lensEnabled");
        unsafe {
            gl::GetIntegerv(gl::MAX_TEXTURE_SIZE, &mut programs.max_texture);
        }
        let tier = if programs.lens_enabled >= 0 {
            "blur + refraction"
        } else if programs.blur != 0 {
            "blur"
        } else {
            "approximate blur"
        };
        shader::log(false, &format!("Glass: {tier}"));
        Some(programs)
    }
}

#[derive(Default)]
struct BlurKernel {
    sigma: f32,
    taps: [[f32; 2]; 6],
    center: f32,
}

impl BlurKernel {
    fn update(&mut self, sigma: f32) {
        if self.sigma == sigma {
            return;
        }
        self.sigma = sigma;
        let weight = |i: f32| (-0.5 * i * i / (sigma * sigma)).exp();
        let mut total = 1.0;
        for (i, tap) in self.taps.iter_mut().enumerate() {
            let x = (2 * i + 1) as f32;
            let (a, b) = (weight(x), weight(x + 1.0));
            let w = a + b;
            *tap = [x + if w > 0.0 { b / w } else { 0.0 }, w];
            total += 2.0 * w;
        }
        for tap in &mut self.taps {
            tap[1] /= total;
        }
        self.center = 1.0 / total;
    }
}

#[derive(Default)]
pub struct Glass {
    programs: GlassPrograms,
    slice: Target,
    temp: Target,
    output: Target,
    horizontal: BlurKernel,
    vertical: BlurKernel,
    last: Option<GlassParams>,
}

impl Glass {
    pub fn new(programs: GlassPrograms) -> Self {
        let mut glass = Self {
            programs,
            ..Self::default()
        };
        glass.output.texture = shader::new_texture();
        glass
    }

    pub fn texture(&self) -> u32 {
        self.output.texture
    }
    pub fn invalidate(&mut self) {
        self.last = None;
    }

    fn blur_pass(&self, input: u32, axis_x: f32, axis_y: f32, kernel: &BlurKernel) {
        unsafe {
            gl::UseProgram(self.programs.blur);
            gl::BindTexture(gl::TEXTURE_2D, input);
            gl::Uniform2f(self.programs.axis, axis_x, axis_y);
            gl::Uniform1f(self.programs.center_weight, kernel.center);
            gl::Uniform2fv(self.programs.taps, 6, kernel.taps.as_ptr().cast());
            gl::DrawArrays(gl::TRIANGLES, 0, 3);
        }
    }

    fn crop(&mut self, wallpaper: u32, p: GlassParams) -> bool {
        // Keep the Gaussian's three-sigma radius within the 12-tap half kernel.
        let radius = spec::BLUR_RADIUS_DP * p.density;
        let sigma = radius * 0.57735 + 0.5;
        let approximate = p.blur_mode == BlurMode::Approximate;
        let reduction = if approximate {
            radius.round().max(2.0) as i32
        } else {
            (sigma / 4.0).ceil().max(1.0) as i32
        };
        let work = Size {
            width: ((p.buffer.width + reduction - 1) / reduction).min(self.programs.max_texture),
            height: ((p.buffer.height + reduction - 1) / reduction).min(self.programs.max_texture),
        };
        if !self.slice.bind(work) {
            return false;
        }
        let uv = p.source;
        unsafe {
            gl::UseProgram(self.programs.crop);
            gl::BindTexture(gl::TEXTURE_2D, wallpaper);
            gl::Uniform4f(self.programs.source_uv, uv.x, uv.y, uv.w, uv.h);
            // Each work texel covers `reduction` glass pixels; hand the crop
            // shader that half footprint so it can box-filter the whole area.
            let footprint = if approximate {
                reduction as f32 * 0.5
            } else {
                0.0
            };
            gl::Uniform2f(
                self.programs.sample_footprint,
                footprint / p.size.x,
                footprint / p.size.y,
            );
            if let Some(previous) = p.previous {
                gl::ActiveTexture(gl::TEXTURE1);
                gl::BindTexture(gl::TEXTURE_2D, previous.texture);
                gl::ActiveTexture(gl::TEXTURE0);
                let uv = previous.source;
                gl::Uniform4f(self.programs.previous_uv, uv.x, uv.y, uv.w, uv.h);
            }
            gl::Uniform1f(
                self.programs.previous_opacity,
                p.previous.map_or(0.0, |p| p.opacity),
            );
            gl::DrawArrays(gl::TRIANGLES, 0, 3);
        }
        if !approximate {
            let (w, h) = (work.width as f32, work.height as f32);
            if !self.temp.bind(work) {
                return false;
            }
            self.horizontal.update(sigma * w / p.size.x);
            self.blur_pass(self.slice.texture, 1.0 / w, 0.0, &self.horizontal);
            if !self.slice.bind(work) {
                return false;
            }
            self.vertical.update(sigma * h / p.size.y);
            self.blur_pass(self.temp.texture, 0.0, 1.0 / h, &self.vertical);
        }
        true
    }

    pub fn update(&mut self, wallpaper: u32, mut p: GlassParams) -> bool {
        p.blur_mode = match p.blur_mode {
            BlurMode::Advanced if self.programs.lens_enabled >= 0 => BlurMode::Advanced,
            BlurMode::Normal | BlurMode::Advanced if self.programs.blur != 0 => BlurMode::Normal,
            _ => BlurMode::Approximate,
        };
        if self.last == Some(p) {
            return true;
        }
        let new_slice = self.last.is_none_or(|last| {
            p.source != last.source
                || p.previous != last.previous
                || p.size != last.size
                || p.buffer != last.buffer
                || p.density != last.density
                || (p.blur_mode == BlurMode::Approximate)
                    != (last.blur_mode == BlurMode::Approximate)
        });
        unsafe {
            gl::Disable(gl::BLEND);
        }
        let resolution = Size {
            width: p.buffer.width.min(self.programs.max_texture),
            height: p.buffer.height.min(self.programs.max_texture),
        };
        let ok = (!new_slice || self.crop(wallpaper, p)) && self.output.bind(resolution);
        unsafe {
            if ok {
                let focus_y = if p.focus_y > 0.0 {
                    p.focus_y
                } else {
                    p.size.y * spec::FOCUS_Y
                };
                gl::UseProgram(self.programs.surface);
                gl::BindTexture(gl::TEXTURE_2D, self.slice.texture);
                gl::Uniform2f(self.programs.size, p.size.x, p.size.y);
                gl::Uniform1f(self.programs.focus, p.focus_x);
                gl::Uniform1f(self.programs.dim, p.dim);
                gl::Uniform1f(self.programs.focus_y, focus_y);
                gl::Uniform2f(self.programs.light, p.focus_alpha, p.press);
                gl::Uniform1f(self.programs.radius, p.radius);
                // Keep the lens a thin edge band on small surfaces such as the
                // top bar pills; large panels use the full theme distances.
                let refraction = spec::LENS_HEIGHT_DP * p.density;
                let height = refraction.min(p.size.y * spec::LENS_HEIGHT_LIMIT);
                let lens = p.blur_mode == BlurMode::Advanced && height > 0.0;
                let amount = if lens {
                    spec::LENS_AMOUNT_DP * p.density * (height / refraction)
                } else {
                    0.0
                };
                gl::Uniform1f(self.programs.height, height);
                gl::Uniform1f(self.programs.amount, amount);
                gl::Uniform1i(self.programs.lens_enabled, lens.into());
                gl::DrawArrays(gl::TRIANGLES, 0, 3);
            }
            gl::BindFramebuffer(gl::FRAMEBUFFER, 0);
        }
        if ok {
            self.last = Some(p);
        }
        ok && shader::check("render Dock glass")
    }
}
