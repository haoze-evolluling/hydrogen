use super::{
    batch::{Batch, Color},
    shader,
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

#[derive(Default)]
pub struct TextCache {
    entries: VecDeque<Entry>,
    bytes: usize,
}

impl TextCache {
    pub fn clear(&mut self) {
        for entry in self.entries.drain(..) {
            shader::delete_textures(&[entry.image.texture]);
        }
        self.bytes = 0;
    }

    pub fn trim(&mut self) {
        while self.entries.len() > 128 || self.bytes > 24 * 1024 * 1024 {
            let Some(entry) = self.entries.pop_back() else {
                break;
            };
            self.bytes -= entry.image.bytes();
            shader::delete_textures(&[entry.image.texture]);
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
        if text.is_empty() || self.env.exception_check().unwrap_or(true) {
            return TextImage::default();
        }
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
                    texture: shader::upload_bitmap(env, &bitmap),
                    w: m[0] as f32,
                    h: m[1] as f32,
                    pad: m[2] as f32,
                })
            });
        let image = result.unwrap_or_default();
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
}
