use super::gpu::{
    self, GlassBlurDraw, GlassBlurUniform, GlassCropDraw, GlassCropUniform, GlassSurfaceDraw,
    GlassSurfaceUniform, RenderTarget,
};
use crate::android::theme::effects::glass as spec;
use crate::desktop::BlurMode;
use crate::geometry::{Point, Rect, Size};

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

#[derive(Default)]
struct BlurKernel {
    sigma: f32,
    taps: [[f32; 4]; 6],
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
            *tap = [x + if w > 0.0 { b / w } else { 0.0 }, w, 0.0, 0.0];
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
    slice: RenderTarget,
    temp: RenderTarget,
    output: RenderTarget,
    horizontal: BlurKernel,
    vertical: BlurKernel,
    last: Option<GlassParams>,
}

fn max_texture_dimension() -> i32 {
    gpu::with_runtime(|runtime| runtime.context.max_texture_dimension_2d() as i32).unwrap_or(0)
}

impl Glass {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn texture(&self) -> u32 {
        self.output.handle()
    }
    pub fn invalidate(&mut self) {
        self.last = None;
    }

    fn blur_pass(&self, input: u32, target: u32, axis_x: f32, axis_y: f32, kernel: &BlurKernel) {
        let uniform = GlassBlurUniform {
            axis: [axis_x, axis_y],
            center_weight: kernel.center,
            _pad0: 0.0,
            taps: kernel.taps,
        };
        gpu::with_runtime(|runtime| {
            runtime.frame.push_glass_blur(GlassBlurDraw {
                target,
                uniform,
                input,
            });
        });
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
        let max_texture = max_texture_dimension();
        let work = Size {
            width: ((p.buffer.width + reduction - 1) / reduction).min(max_texture),
            height: ((p.buffer.height + reduction - 1) / reduction).min(max_texture),
        };
        let uv = p.source;
        let footprint = if approximate {
            reduction as f32 * 0.5
        } else {
            0.0
        };
        let uniform = GlassCropUniform {
            source: [uv.x, uv.y, uv.w, uv.h],
            previous_source: p.previous.map_or([0.0; 4], |previous| {
                let uv = previous.source;
                [uv.x, uv.y, uv.w, uv.h]
            }),
            previous_opacity: p.previous.map_or(0.0, |p| p.opacity),
            _pad0: 0.0,
            sample_footprint: [footprint / p.size.x, footprint / p.size.y],
            _pad1: [0.0; 4],
        };
        let previous_texture = p.previous.map_or(wallpaper, |previous| previous.texture);
        let ensured = gpu::with_runtime(|runtime| {
            if !self.slice.ensure(&mut runtime.textures, work) {
                return false;
            }
            runtime.frame.push_glass_crop(GlassCropDraw {
                target: self.slice.handle(),
                uniform,
                wallpaper,
                previous: previous_texture,
            });
            true
        })
        .unwrap_or(false);
        if !ensured {
            return false;
        }
        if !approximate {
            let (w, h) = (work.width as f32, work.height as f32);
            if !gpu::with_runtime(|runtime| self.temp.ensure(&mut runtime.textures, work))
                .unwrap_or(false)
            {
                return false;
            }
            self.horizontal.update(sigma * w / p.size.x);
            self.blur_pass(
                self.slice.handle(),
                self.temp.handle(),
                1.0 / w,
                0.0,
                &self.horizontal,
            );
            if !gpu::with_runtime(|runtime| self.slice.ensure(&mut runtime.textures, work))
                .unwrap_or(false)
            {
                return false;
            }
            self.vertical.update(sigma * h / p.size.y);
            self.blur_pass(
                self.temp.handle(),
                self.slice.handle(),
                0.0,
                1.0 / h,
                &self.vertical,
            );
        }
        true
    }

    pub fn update(&mut self, wallpaper: u32, mut p: GlassParams) -> bool {
        let (has_blur, has_lens) = gpu::glass_capabilities();
        p.blur_mode = match p.blur_mode {
            BlurMode::Advanced if has_lens => BlurMode::Advanced,
            BlurMode::Normal | BlurMode::Advanced if has_blur => BlurMode::Normal,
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
        let max_texture = max_texture_dimension();
        let resolution = Size {
            width: p.buffer.width.min(max_texture),
            height: p.buffer.height.min(max_texture),
        };
        let ok = (!new_slice || self.crop(wallpaper, p))
            && gpu::with_runtime(|runtime| self.output.ensure(&mut runtime.textures, resolution))
                .unwrap_or(false);
        if ok {
            let focus_y = if p.focus_y > 0.0 {
                p.focus_y
            } else {
                p.size.y * spec::FOCUS_Y
            };
            let refraction = spec::LENS_HEIGHT_DP * p.density;
            let height = refraction.min(p.size.y * spec::LENS_HEIGHT_LIMIT);
            let lens = p.blur_mode == BlurMode::Advanced && height > 0.0;
            let amount = if lens {
                spec::LENS_AMOUNT_DP * p.density * (height / refraction)
            } else {
                0.0
            };
            let uniform = GlassSurfaceUniform {
                size: [p.size.x, p.size.y],
                focus_x: p.focus_x,
                focus_y,
                dim: p.dim,
                _pad0: 0.0,
                light_state: [p.focus_alpha, p.press],
                corner_radius: p.radius,
                refraction_height: height,
                refraction_amount: amount,
                lens_enabled: u32::from(lens),
                _pad1: [0.0; 4],
            };
            gpu::with_runtime(|runtime| {
                runtime.frame.push_glass_surface(GlassSurfaceDraw {
                    target: self.output.handle(),
                    uniform,
                    input: self.slice.handle(),
                    lens,
                });
            });
        }
        if ok {
            self.last = Some(p);
        }
        ok
    }
}
