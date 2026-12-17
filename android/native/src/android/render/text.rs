use super::{
    batch::{Batch, Color},
    gpu,
    icons::{Icon, IconImage, STROKE_WIDTH, VIEW_BOX},
};
use crate::android::theme::typography::{PANEL_LINE_HEIGHT, TextStyle};
use crate::geometry::Rect;
use jni::JNIEnv;
use jni::objects::JObject;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq)]
pub enum TextMode {
    Default,
    Page,
    Panel,
}

#[derive(Clone, Copy, Default)]
pub struct TextImage {
    pub texture: u32,
    pub w: f32,
    pub h: f32,
    pub pad: f32,
}

impl TextImage {
    pub fn draw(self, batch: &mut Batch, x: f32, y: f32, opacity: f32, scale: f32) {
        if self.texture != 0 && opacity > 0.0 {
            batch.rect(
                Rect::new(
                    x.round() - self.pad * scale,
                    y.round() - self.pad * scale,
                    (self.w + 2.0 * self.pad) * scale,
                    (self.h + 2.0 * self.pad) * scale,
                ),
                Color::texture(opacity),
                self.texture,
            );
        }
    }

    fn bytes(self) -> usize {
        ((self.w + 2.0 * self.pad) * (self.h + 2.0 * self.pad)) as usize * 4
    }
}

struct Entry {
    text: String,
    style: TextStyle,
    mode: TextMode,
    scale: f32,
    width: i32,
    lines: i32,
    image: TextImage,
}

struct IconEntry {
    icon: Icon,
    size: i32,
    texture: u32,
}

fn icon_bytes(size: i32) -> usize {
    (size * size * 4) as usize
}

#[derive(Default)]
pub struct TextCache {
    entries: VecDeque<Entry>,
    icons: VecDeque<IconEntry>,
    bytes: usize,
}

impl TextCache {
    pub fn clear(&mut self) {
        for entry in self.entries.drain(..) {
            gpu::delete_textures(&[entry.image.texture]);
        }
        for entry in self.icons.drain(..) {
            gpu::delete_textures(&[entry.texture]);
        }
        self.bytes = 0;
    }

    pub fn trim(&mut self) {
        while self.entries.len() + self.icons.len() > 128 || self.bytes > 24 * 1024 * 1024 {
            if let Some(entry) = self.icons.pop_back() {
                self.bytes -= icon_bytes(entry.size);
                gpu::delete_textures(&[entry.texture]);
            } else if let Some(entry) = self.entries.pop_back() {
                self.bytes -= entry.image.bytes();
                gpu::delete_textures(&[entry.image.texture]);
            } else {
                break;
            }
        }
    }
}

pub struct TextPainter<'env, 'local> {
    pub cache: &'env mut TextCache,
    pub env: &'env mut JNIEnv<'local>,
    pub rasterizer: &'env JObject<'local>,
    pub ui_scale: f32,
    pub max_width: i32,
    pub mode: TextMode,
}

impl TextPainter<'_, '_> {
    /// Clear any Java exception left pending by an earlier rasterization call.
    /// Returns `Err` (after logging) when an exception was pending or could
    /// not be checked, so the caller degrades to an empty image.
    fn clear_failure(&mut self, operation: &str) -> Result<(), ()> {
        match self.env.exception_check() {
            Ok(false) => Ok(()),
            Ok(true) => {
                self.log_failure(operation, "pending Java exception at entry");
                Err(())
            }
            Err(error) => {
                self.log_failure(operation, &format!("exception check failed: {error}"));
                Err(())
            }
        }
    }

    fn log_failure(&mut self, operation: &str, error: &str) {
        let cleared = match self.env.exception_check() {
            Ok(true) => self.env.exception_clear().map_or_else(
                |error| format!("exception clear failed: {error}"),
                |_| "cleared".to_owned(),
            ),
            Ok(false) => "no pending exception".to_owned(),
            Err(error) => format!("exception check failed: {error}"),
        };
        gpu::log_error(&format!(
            "text {operation} failed: {error} ({cleared}); skipping image"
        ));
    }

    pub fn get(&mut self, text: &str, style: TextStyle) -> TextImage {
        self.fit(text, style, self.max_width, 1)
    }

    pub fn fit(&mut self, text: &str, mut style: TextStyle, width: i32, lines: i32) -> TextImage {
        let width = if width > 0 { width } else { self.max_width };
        let scale = self.ui_scale;
        let mode = self.mode;
        if mode == TextMode::Panel && style.line_height <= 0.0 {
            style.line_height = PANEL_LINE_HEIGHT;
        }
        {
            let entries = &mut self.cache.entries;
            if let Some(index) = entries.iter().position(|e| {
                e.text == text
                    && e.style == style
                    && e.mode == mode
                    && e.scale == scale
                    && e.width == width
                    && e.lines == lines
            }) && let Some(entry) = entries.remove(index)
            {
                let image = entry.image;
                entries.push_front(entry);
                return image;
            }
        }
        if text.is_empty() {
            return TextImage::default();
        }
        if self.clear_failure("rasterize").is_err() {
            return TextImage::default();
        }
        let entries = &mut self.cache.entries;
        let result = self
            .env
            .with_local_frame(12, |env| -> jni::errors::Result<TextImage> {
                let string = env.new_string(text)?;
                let family: JObject<'_> = match style.family {
                    Some(family) => env.new_string(family)?.into(),
                    None => JObject::null(),
                };
                let metrics = env.new_int_array(3)?;
                let argb = (((style.alpha * 255.0).round() as u32) << 24 | style.color) as i32;
                let shadow = style.shadow;
                let bitmap = env
                    .call_method(
                        self.rasterizer,
                        "rasterize",
                        "(Ljava/lang/String;Ljava/lang/String;FIIFFFFFIZII[I)Landroid/graphics/Bitmap;",
                        &[
                            (&string).into(),
                            (&family).into(),
                            (style.sp * scale).into(),
                            style.weight.into(),
                            argb.into(),
                            (style.tracking * scale).into(),
                            (style.line_height * scale).into(),
                            shadow.radius_px.into(),
                            shadow.offset_x_px.into(),
                            shadow.offset_y_px.into(),
                            (shadow.argb as i32).into(),
                            (mode != TextMode::Default).into(),
                            width.into(),
                            lines.into(),
                            (&metrics).into(),
                        ],
                    )?
                    .l()?;
                let mut m = [0; 3];
                env.get_int_array_region(&metrics, 0, &mut m)?;
                Ok(TextImage {
                    texture: gpu::upload_bitmap(env, &bitmap),
                    w: m[0] as f32,
                    h: m[1] as f32,
                    pad: m[2] as f32,
                })
            });
        let image = match result {
            Ok(image) => image,
            Err(error) => {
                self.log_failure("rasterize", &error.to_string());
                return TextImage::default();
            }
        };
        if image.texture != 0 {
            self.cache.bytes += image.bytes();
            entries.push_front(Entry {
                text: text.to_owned(),
                style,
                mode,
                scale,
                width,
                lines,
                image,
            });
        }
        image
    }

    pub fn icon(&mut self, icon: Icon, size: f32) -> IconImage {
        let px = size.round().max(1.0) as i32;
        if let Some(index) = self
            .cache
            .icons
            .iter()
            .position(|entry| entry.icon == icon && entry.size == px)
            && let Some(entry) = self.cache.icons.remove(index)
        {
            let image = IconImage {
                texture: entry.texture,
                size: px as f32,
            };
            self.cache.icons.push_front(entry);
            return image;
        }
        if self.clear_failure("rasterizeIcon").is_err() {
            return IconImage {
                texture: 0,
                size: px as f32,
            };
        }
        let texture = match self
            .env
            .with_local_frame(8, |env| -> jni::errors::Result<u32> {
                let path = env.new_string(icon.path())?;
                let bitmap = env
                    .call_method(
                        self.rasterizer,
                        "rasterizeIcon",
                        "(Ljava/lang/String;FFI)Landroid/graphics/Bitmap;",
                        &[
                            (&path).into(),
                            VIEW_BOX.into(),
                            STROKE_WIDTH.into(),
                            px.into(),
                        ],
                    )?
                    .l()?;
                Ok(gpu::upload_bitmap(env, &bitmap))
            }) {
            Ok(texture) => texture,
            Err(error) => {
                self.log_failure("rasterizeIcon", &error.to_string());
                return IconImage {
                    texture: 0,
                    size: px as f32,
                };
            }
        };
        if texture != 0 {
            self.cache.bytes += icon_bytes(px);
            self.cache.icons.push_front(IconEntry {
                icon,
                size: px,
                texture,
            });
        }
        IconImage {
            texture,
            size: px as f32,
        }
    }
}
