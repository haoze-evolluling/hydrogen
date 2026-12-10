use super::{
    batch::{Batch, Color},
    shader,
};
use crate::geometry::Rect;
use jni::JNIEnv;
use jni::objects::JObject;
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq)]
pub struct TextStyle {
    pub sp: f32,
    pub weight: i32,
    pub tracking: f32,
    pub shadow: i32,
    pub alpha: f32,
    pub line_height: f32,
}

impl TextStyle {
    pub const fn new(sp: f32, weight: i32, tracking: f32) -> Self {
        Self {
            sp,
            weight,
            tracking,
            shadow: 0,
            alpha: 1.0,
            line_height: 0.0,
        }
    }
    pub const fn shadow(self, shadow: i32) -> Self {
        Self { shadow, ..self }
    }
    pub const fn alpha(self, alpha: f32) -> Self {
        Self { alpha, ..self }
    }
    pub const fn line_height(self, line_height: f32) -> Self {
        Self {
            line_height,
            ..self
        }
    }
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
                Color::rgb(0xffffff, opacity),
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
    pub flags: i32,
}

impl TextPainter<'_, '_> {
    pub fn get(&mut self, text: &str, style: TextStyle) -> TextImage {
        self.fit(text, style, self.max_width, 1)
    }

    pub fn fit(&mut self, text: &str, mut style: TextStyle, width: i32, lines: i32) -> TextImage {
        let width = if width > 0 { width } else { self.max_width };
        let scale = self.ui_scale;
        style.shadow |= self.flags;
        if style.shadow & 32 != 0 && style.line_height <= 0.0 {
            style.line_height = 24.0;
        }
        let entries = &mut self.cache.entries;
        if let Some(index) = entries.iter().position(|e| {
            e.text == text
                && e.style == style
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
                let metrics = env.new_int_array(3)?;
                let argb = (((style.alpha * 255.0).round() as u32) << 24 | 0xffffff) as i32;
                let bitmap = env
                    .call_method(
                        self.rasterizer,
                        "rasterize",
                        "(Ljava/lang/String;FIIFFIII[I)Landroid/graphics/Bitmap;",
                        &[
                            (&string).into(),
                            (style.sp * scale).into(),
                            style.weight.into(),
                            argb.into(),
                            (style.tracking * scale).into(),
                            (style.line_height * scale).into(),
                            style.shadow.into(),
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
                scale,
                width,
                lines,
                image,
            });
        }
        image
    }
}
