mod recipe;

use super::{
    Result,
    canvas::{Canvas, Tile},
    platform,
};
use crate::android::theme::{color, effects::artwork, layout::TILE_ASPECT};
use crate::pixels::{self, Bounds, MatchMode, SOLID_ALPHA, blend_argb, distance, round_java};
use jni::JNIEnv;
use jni::objects::{GlobalRef, JObject};
use recipe::{
    Colors, ICON, INTEGRATE, KEEP_COLORS, Recipe, VIDAA, WHITE, from_hsl, from_tint, to_hsl,
};

const SAMPLE: i32 = 256;

fn round(value: f32) -> i32 {
    round_java(f64::from(value))
}

fn size(w: i32, h: i32) -> Bounds {
    Bounds::full(w as usize, h as usize)
}

fn square_bounds(image: &[u32], size: i32, alpha: i32, mode: MatchMode) -> Option<Bounds> {
    pixels::bounds(
        image,
        size as usize,
        Bounds::full(size as usize, size as usize),
        alpha,
        mode,
    )
}

fn fraction(area: Bounds, width: i32, height: i32) -> [f32; 4] {
    [
        area.left as f32 / width as f32,
        area.top as f32 / height as f32,
        area.right as f32 / width as f32,
        area.bottom as f32 / height as f32,
    ]
}

fn logo_on_plate(image: &[u32], size: i32, plate: Bounds, colors: Colors) -> Bounds {
    let inset = round(plate.width() as f32 * 0.08) as usize;
    let region = Bounds {
        left: plate.left + inset,
        top: plate.top + inset,
        right: plate.right.saturating_sub(inset),
        bottom: plate.bottom.saturating_sub(inset),
    };
    pixels::bounds(
        image,
        size as usize,
        region,
        200,
        MatchMode::Plate {
            threshold: 72,
            top: colors[0],
            bottom: colors[1],
            row_base: plate.top as i32,
            row_count: plate.height() as i32,
        },
    )
    .unwrap_or(plate)
}

fn filled_plate(image: &[u32], size: i32, coverage: f32) -> Option<Bounds> {
    let area = square_bounds(image, size, SOLID_ALPHA, MatchMode::Alpha)?;
    let (w, h) = (area.width(), area.height());
    if w < size as usize / 2 || w.abs_diff(h) as f32 > w as f32 * 0.06 {
        return None;
    }
    let filled = image
        .chunks_exact(size as usize)
        .skip(area.top)
        .take(h)
        .flat_map(|row| &row[area.left..area.right])
        .filter(|&&color| (color >> 24) as i32 > SOLID_ALPHA)
        .count();
    (filled as f32 >= (w * h) as f32 * coverage).then_some(area)
}

struct Logo<'local> {
    bitmap: JObject<'local>,
    at: [f32; 4],
}

struct Painter<'env, 'local> {
    canvas: Canvas<'env, 'local>,
    width: i32,
    height: i32,
    recipe: Recipe,
}

impl<'local> Painter<'_, 'local> {
    fn banner(&mut self, drawable: &JObject<'_>, mut intrinsic: (i32, i32)) -> Result<Tile> {
        let mut width = self.width;
        let bitmap = self.canvas.drawable_bitmap(drawable)?;
        if !bitmap.is_null() {
            intrinsic = self.canvas.size(&bitmap, false)?;
            width = intrinsic.0.min(2 * width);
        }
        let height = round(width as f32 * TILE_ASPECT).max(1);
        let source_w = if intrinsic.0 > 0 { intrinsic.0 } else { width } as f32;
        let source_h = if intrinsic.1 > 0 { intrinsic.1 } else { height } as f32;
        let scale = (width as f32 / source_w).max(height as f32 / source_h);
        let draw_w = round(source_w * scale);
        let draw_h = round(source_h * scale);
        let l = (width - draw_w) / 2;
        let t = (height - draw_h) / 2;
        let back = self.canvas.bitmap(width, height)?;
        self.canvas.fill(&back, color::ARTWORK_BACKGROUND)?;
        self.canvas
            .draw_drawable(&back, drawable, [l, t, l + draw_w, t + draw_h])?;
        self.compose(&back, &JObject::null())
    }

    fn icon(&mut self, drawable: &JObject<'_>) -> Result<Tile> {
        if self.recipe.colors.is_none()
            && let Some([fore, back]) = self.canvas.adaptive_layers(drawable)?
            && !fore.is_null()
            && let Some(art) = self.adaptive(&fore, &back)?
        {
            return Ok(art);
        }
        let sample = self.raster_pixels(drawable, SAMPLE)?;
        if let Some(art) = self.plate(drawable, &sample)? {
            return Ok(art);
        }
        self.legacy(drawable, &sample)
    }

    fn raster(&mut self, drawable: &JObject<'_>, n: i32) -> Result<JObject<'local>> {
        let bitmap = self.canvas.bitmap(n, n)?;
        self.canvas.draw_drawable(&bitmap, drawable, [0, 0, n, n])?;
        Ok(bitmap)
    }

    fn raster_pixels(&mut self, drawable: &JObject<'_>, n: i32) -> Result<Vec<u32>> {
        let bitmap = self.raster(drawable, n)?;
        let pixels = self.canvas.pixels(&bitmap, size(n, n))?;
        self.canvas.recycle(&bitmap)?;
        Ok(pixels)
    }

    fn compose(&mut self, back: &JObject<'_>, fore: &JObject<'_>) -> Result<Tile> {
        if fore.is_null() {
            return self.canvas.tile(back, fore, [0.0; 4]);
        }
        let Some(bounds) = self.canvas.alpha(fore, 0, size(self.width, self.height))? else {
            self.canvas.recycle(fore)?;
            return self.canvas.tile(back, &JObject::null(), [0.0; 4]);
        };
        let trimmed = self.canvas.crop(fore, bounds)?;
        if !self.canvas.same(&trimmed, fore)? {
            self.canvas.recycle(fore)?;
        }
        self.canvas
            .tile(back, &trimmed, fraction(bounds, self.width, self.height))
    }

    fn color_tile(&mut self, colors: Colors) -> Result<JObject<'local>> {
        let back = self.canvas.bitmap(self.width, self.height)?;
        let (w, h) = (self.width as f32, self.height as f32);
        self.canvas
            .linear(&back, [0.0, 0.0, w * artwork::GRADIENT_X, h], colors)?;
        self.canvas.radial(
            &back,
            [
                w * artwork::GLOW_CENTER_X,
                h * artwork::GLOW_CENTER_Y,
                w * artwork::GLOW_RADIUS,
            ],
            color::ARTWORK_GLOW,
        )?;
        Ok(back)
    }

    fn on_tile(&self, [l, t, r, b]: [f32; 4], scale: f32) -> [f32; 4] {
        let (width, height) = (self.width as f32, self.height as f32);
        let aspect = (r - l) / (b - t);
        let h = (scale * artwork::LOGO_HEIGHT * height / aspect.sqrt())
            .min(artwork::MAX_LOGO_HEIGHT * height)
            .min(artwork::MAX_LOGO_WIDTH * width / aspect);
        let length = h / (b - t);
        let left = width / 2.0 - length * ((l + r) * 0.5);
        let top = height / 2.0 - length * ((t + b) * 0.5);
        [left, top, left + length, top + length]
    }

    fn place(
        &mut self,
        drawable: &JObject<'_>,
        first: Option<[f32; 4]>,
        rounded: bool,
        scale: f32,
        find: impl FnOnce(&mut Canvas<'_, 'local>, &JObject<'local>, i32) -> Result<Option<Bounds>>,
    ) -> Result<Option<Logo<'local>>> {
        let Some(first) = first else {
            return Ok(None);
        };
        let [l, _, r, _] = self.on_tile(first, scale);
        let n = round(r - l).clamp(16, (4 * self.height).max(16));
        let sample = self.raster(drawable, n)?;
        let logo = find(&mut self.canvas, &sample, n)?.map_or(first, |area| fraction(area, n, n));
        let [l, t, r, b] = self.on_tile(logo, scale);
        let bitmap = self.canvas.bitmap(self.width, self.height)?;
        self.canvas
            .draw_bitmap(&bitmap, &sample, [l, t, r, b], rounded)?;
        self.canvas.recycle(&sample)?;
        let length = r - l;
        Ok(Some(Logo {
            bitmap,
            at: [
                l + length * logo[0],
                t + length * logo[1],
                l + length * logo[2],
                t + length * logo[3],
            ],
        }))
    }

    fn place_alpha(
        &mut self,
        drawable: &JObject<'_>,
        first: Option<[f32; 4]>,
        rounded: bool,
        scale: f32,
    ) -> Result<Option<Logo<'local>>> {
        self.place(drawable, first, rounded, scale, |canvas, sample, n| {
            canvas.alpha(sample, 96, size(n, n))
        })
    }

    fn logo_pixels(&mut self, logo: &Logo<'_>) -> Result<Vec<u32>> {
        let [l, t, r, b] = logo.at;
        let left = (l as i32).clamp(0, self.width - 1);
        let top = (t as i32).clamp(0, self.height - 1);
        self.canvas.pixels(
            &logo.bitmap,
            Bounds {
                left: left as usize,
                top: top as usize,
                right: (r as i32).clamp(left + 1, self.width) as usize,
                bottom: (b as i32).clamp(top + 1, self.height) as usize,
            },
        )
    }

    fn cut_out(
        &mut self,
        logo: &Logo<'_>,
        colors: Colors,
        white: bool,
        near: i32,
        far: i32,
    ) -> Result<()> {
        let [_, t, _, b] = logo.at;
        let plates: Vec<_> = (0..self.height)
            .map(|y| {
                let ratio = ((y as f32 - t) / (b - t)).clamp(0.0, 1.0);
                blend_argb(colors[0], colors[1], ratio)
            })
            .collect();
        let mut image = self
            .canvas
            .pixels(&logo.bitmap, size(self.width, self.height))?;
        pixels::remove_plate(&mut image, self.width as usize, &plates, white, near, far);
        self.canvas
            .replace(&logo.bitmap, image, self.width, self.height)
    }

    fn feather(
        &mut self,
        bitmap: &JObject<'_>,
        keep: [f32; 4],
        margin: f32,
        fade: f32,
    ) -> Result<()> {
        let [l, t, r, b] = keep;
        let span_x = r - l + 2.0 * (margin + fade);
        let span_y = b - t + 2.0 * (margin + fade);
        let x = l - margin - fade;
        let y = t - margin - fade;
        self.canvas
            .mask(bitmap, [x, 0.0, x + span_x, 0.0], fade / span_x)?;
        self.canvas
            .mask(bitmap, [0.0, y, 0.0, y + span_y], fade / span_y)
    }

    fn unify(&mut self, logo: &Logo<'_>, colors: Colors) -> Result<Tile> {
        let plate = blend_argb(colors[0], colors[1], 0.5);
        let [hue, saturation, lightness] = to_hsl(plate);
        let tile = if saturation > 0.25 && (0.18..=0.85).contains(&lightness) {
            let s = saturation.clamp(0.45, 0.85);
            let l = lightness.clamp(0.4, 0.56);
            [from_hsl(hue, s, l + 0.08), from_hsl(hue, s, l - 0.08)]
        } else {
            from_tint(pixels::logo_tint(&self.logo_pixels(logo)?, plate))
        };
        self.cut_out(logo, colors, true, 24, 96)?;
        let back = self.color_tile(tile)?;
        self.compose(&back, &logo.bitmap)
    }

    fn adaptive(&mut self, fore: &JObject<'_>, back: &JObject<'_>) -> Result<Option<Tile>> {
        let sample = self.raster(fore, SAMPLE)?;
        let visible = self.canvas.alpha(&sample, 96, size(SAMPLE, SAMPLE))?;
        self.canvas.recycle(&sample)?;
        let Some(visible) = visible else {
            return Ok(None);
        };
        let rect = fraction(visible, SAMPLE, SAMPLE);
        if (rect[2] - rect[0]).max(rect[3] - rect[1]) > 0.7 {
            return Ok(None);
        }
        let bg = if back.is_null() {
            Vec::new()
        } else {
            self.raster_pixels(back, 32)?
        };
        if !bg.is_empty() && !pixels::is_flat(&bg) {
            return Ok(None);
        }
        let Some(logo) = self.place_alpha(fore, Some(rect), false, 1.0)? else {
            return Ok(None);
        };
        let middle = bg.get(bg.len() / 2).copied().unwrap_or(0);
        let color = if middle >> 24 > 200 {
            middle
        } else {
            color::ARTWORK_BACKGROUND
        };
        if !pixels::multi_color(&self.logo_pixels(&logo)?, color) {
            return self.unify(&logo, [color; 2]).map(Some);
        }
        let plate = self.canvas.bitmap(self.width, self.height)?;
        self.canvas.fill(&plate, color::ARTWORK_BACKGROUND)?;
        if !back.is_null() {
            let top = (self.height - self.width) / 2;
            self.canvas
                .draw_drawable(&plate, back, [0, top, self.width, top + self.width])?;
        }
        self.compose(&plate, &logo.bitmap).map(Some)
    }

    fn plate(&mut self, drawable: &JObject<'_>, sample: &[u32]) -> Result<Option<Tile>> {
        let Some(area) = filled_plate(sample, SAMPLE, 0.9) else {
            return Ok(None);
        };
        let left = area.left + area.width() / 6;
        let right = area.right - area.width() / 6;
        let edge = round(area.height() as f32 * 0.04) as usize;
        let depth = round(area.height() as f32 * 0.06) as usize;
        let top = pixels::band_color(
            sample,
            SAMPLE as usize,
            Bounds {
                left,
                right,
                top: area.top + edge,
                bottom: area.top + edge + depth + 1,
            },
        );
        let Some(top) = top else {
            return Ok(None);
        };
        let mut bottom = pixels::band_color(
            sample,
            SAMPLE as usize,
            Bounds {
                left,
                right,
                top: area.bottom - 1 - edge - depth,
                bottom: area.bottom - edge,
            },
        );
        if bottom.is_none() && self.recipe.has(INTEGRATE) {
            bottom = Some(top);
        }
        let Some(bottom) = bottom.filter(|&bottom| distance(top, bottom) <= 150) else {
            return Ok(None);
        };
        let colors = [top, bottom];
        let first = fraction(logo_on_plate(sample, SAMPLE, area, colors), SAMPLE, SAMPLE);
        let logo = self.place(drawable, Some(first), false, 1.0, |canvas, bitmap, n| {
            let image = canvas.pixels(bitmap, size(n, n))?;
            Ok(square_bounds(&image, n, SOLID_ALPHA, MatchMode::Alpha)
                .map(|solid| logo_on_plate(&image, n, solid, colors)))
        })?;
        let Some(logo) = logo else {
            return Ok(None);
        };
        let white = self.recipe.has(WHITE);
        let back = if let Some(tile) = self.recipe.colors {
            self.cut_out(&logo, colors, true, 24, 96)?;
            self.color_tile(tile)?
        } else if self.recipe.has(INTEGRATE) {
            self.cut_out(&logo, colors, white, 96, 160)?;
            self.color_tile(colors)?
        } else {
            if !self.recipe.has(KEEP_COLORS)
                && (white
                    || !pixels::multi_color(
                        &self.logo_pixels(&logo)?,
                        blend_argb(top, bottom, 0.5),
                    ))
            {
                return self.unify(&logo, colors).map(Some);
            }
            let back = self.canvas.bitmap(self.width, self.height)?;
            self.canvas
                .linear(&back, [0.0, 0.0, 0.0, self.height as f32], colors)?;
            if white {
                self.cut_out(&logo, colors, true, 24, 96)?;
            } else {
                self.feather(
                    &logo.bitmap,
                    logo.at,
                    self.height as f32 * 0.04,
                    self.height as f32 * 0.22,
                )?;
            }
            back
        };
        self.compose(&back, &logo.bitmap).map(Some)
    }

    fn edge_colors(&mut self, drawable: &JObject<'_>, integrate: bool) -> Result<Option<Colors>> {
        const N: i32 = 96;
        let image = self.raster_pixels(drawable, N)?;
        let Some(area) = filled_plate(&image, N, 0.88) else {
            return Ok(None);
        };
        let left = area.left + area.width() / 5;
        let right = area.right - area.width() / 5;
        let near = area.height() * 2 / 100;
        let far = area.height() * 5 / 100;
        let top = pixels::band_color(
            &image,
            N as usize,
            Bounds {
                left,
                right,
                top: area.top + near,
                bottom: area.top + far + 1,
            },
        );
        let Some(top) = top else {
            return Ok(None);
        };
        let bottom = pixels::band_color(
            &image,
            N as usize,
            Bounds {
                left,
                right,
                top: area.bottom - 1 - far,
                bottom: area.bottom - near,
            },
        )
        .filter(|&bottom| distance(top, bottom) <= 260);
        let bottom = bottom.or_else(|| integrate.then_some(top));
        Ok(bottom.map(|bottom| [top, bottom]))
    }

    fn legacy(&mut self, drawable: &JObject<'_>, sample: &[u32]) -> Result<Tile> {
        const N: i32 = 192;
        let icon = self.raster(drawable, N)?;
        let inset = round(N as f32 * 0.03);
        let edge = N - 1 - inset;
        let mut opaque = true;
        for (x, y) in [(inset, inset), (edge, inset), (inset, edge), (edge, edge)] {
            if self.canvas.pixel(&icon, x, y)? >> 24 <= 200 {
                opaque = false;
                break;
            }
        }
        let integrate = self.recipe.has(INTEGRATE);
        let white = self.recipe.has(WHITE);
        let square = opaque
            || integrate
                && pixels::fills_canvas(&self.canvas.pixels(&icon, size(N, N))?, N as usize);
        let small = self.canvas.scale(&icon, 24, 14)?;
        let tint = self.canvas.pixels(&small, size(24, 14))?;
        self.canvas.recycle(&small)?;
        self.canvas.recycle(&icon)?;
        let colors = self
            .recipe
            .colors
            .unwrap_or_else(|| from_tint(pixels::dominant(&tint)));
        let visible = square_bounds(sample, SAMPLE, 96, MatchMode::Alpha)
            .map(|r| fraction(r, SAMPLE, SAMPLE));
        if integrate {
            let edges = self.edge_colors(drawable, true)?.unwrap_or(colors);
            if let Some(logo) = self.place_alpha(drawable, visible, false, 1.0)? {
                self.cut_out(&logo, edges, white, 96, 160)?;
                let back = self.color_tile(edges)?;
                return self.compose(&back, &logo.bitmap);
            }
        }
        if white && (square || self.edge_colors(drawable, false)?.is_some()) {
            let light =
                |image: &[u32], n| square_bounds(image, n, SOLID_ALPHA, MatchMode::Light(200));
            let first = light(sample, SAMPLE).map(|r| fraction(r, SAMPLE, SAMPLE));
            if let Some(logo) = self.place(drawable, first, false, 1.0, |canvas, bitmap, n| {
                Ok(light(&canvas.pixels(bitmap, size(n, n))?, n))
            })? {
                let mut image = self
                    .canvas
                    .pixels(&logo.bitmap, size(self.width, self.height))?;
                pixels::keep_light(&mut image);
                self.canvas
                    .replace(&logo.bitmap, image, self.width, self.height)?;
                let back = self.color_tile(colors)?;
                return self.compose(&back, &logo.bitmap);
            }
        }
        if !square
            && !self.recipe.has(KEEP_COLORS)
            && let Some(logo) = self.place_alpha(drawable, visible, false, 1.0)?
        {
            if white || !pixels::multi_color(&self.logo_pixels(&logo)?, 0) {
                let mut image = self
                    .canvas
                    .pixels(&logo.bitmap, size(self.width, self.height))?;
                pixels::whiten(&mut image);
                self.canvas
                    .replace(&logo.bitmap, image, self.width, self.height)?;
                let back = self.color_tile(colors)?;
                return self.compose(&back, &logo.bitmap);
            }
            self.canvas.recycle(&logo.bitmap)?;
        }
        if self.recipe.colors.is_none()
            && let Some(edges) = self.edge_colors(drawable, false)?
            && let Some(logo) = self.place_alpha(drawable, visible, false, 1.25)?
        {
            let [l, t, r, b] = logo.at;
            let fade = (r - l) * 0.18;
            self.feather(
                &logo.bitmap,
                [l + fade, t + fade, r - fade, b - fade],
                0.0,
                fade,
            )?;
            let back = self.canvas.bitmap(self.width, self.height)?;
            self.canvas.linear(&back, [0.0, t, 0.0, b], edges)?;
            return self.compose(&back, &logo.bitmap);
        }
        let logo = self.place_alpha(drawable, visible, square, if square { 1.25 } else { 1.0 })?;
        let back = self.color_tile(colors)?;
        let null = JObject::null();
        self.compose(&back, logo.as_ref().map_or(&null, |logo| &logo.bitmap))
    }
}

pub fn build(
    env: &mut JNIEnv<'_>,
    android: &JObject<'_>,
    graphics: &GlobalRef,
    info: &JObject<'_>,
    package: &str,
    width: i32,
) -> Result<Option<Tile>> {
    if width <= 0 {
        return Ok(None);
    }
    let mut recipe = recipe::recipe(package);
    if recipe.has(VIDAA) && !platform::has_package(env, android, "com.jamdeo.tv.vod")? {
        recipe = Recipe::default();
    }
    let height = round(width as f32 * TILE_ASPECT).max(1);
    if !recipe.has(ICON) {
        let banner = platform::drawable(env, android, info, "banner")?;
        if !banner.is_null() {
            let mut painter = Painter {
                canvas: Canvas::new(env, graphics),
                width,
                height,
                recipe,
            };
            let size = painter.canvas.size(&banner, true)?;
            if size.0 >= size.1 * 4 / 3 {
                return painter.banner(&banner, size).map(Some);
            }
        }
    }
    let icon = platform::drawable(env, android, info, "icon")?;
    if icon.is_null() {
        return Ok(None);
    }
    Painter {
        canvas: Canvas::new(env, graphics),
        width,
        height,
        recipe,
    }
    .icon(&icon)
    .map(Some)
}
