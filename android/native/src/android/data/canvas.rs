use super::Result;
use crate::android::theme::{effects::artwork::CORNER_RATIO, layout::CONTINUOUS_CORNER};
use crate::android::{bitmap, read_argb, write_argb};
use crate::geometry::{PathSegment, Point, trace_smooth_rect};
use crate::pixels::Bounds;
use jni::JNIEnv;
use jni::objects::{GlobalRef, JByteArray, JClass, JIntArray, JObject, JObjectArray, JValue};

const CLASS: &str = "com/hydrogen/launcher/data/AndroidTileCanvas";

pub struct Tile {
    pub back: GlobalRef,
    pub fore: Option<GlobalRef>,
    pub placement: [f32; 4],
}

impl Tile {
    pub fn java<'local>(&self, env: &mut JNIEnv<'local>) -> Result<JObject<'local>> {
        let null = JObject::null();
        let fore = self.fore.as_ref().map_or(&null, GlobalRef::as_obj);
        let [l, t, r, b] = self.placement;
        Ok(env.new_object(
            "com/hydrogen/launcher/data/TileArt",
            "(Landroid/graphics/Bitmap;Landroid/graphics/Bitmap;FFFF)V",
            &[
                self.back.as_obj().into(),
                fore.into(),
                l.into(),
                t.into(),
                r.into(),
                b.into(),
            ],
        )?)
    }
}

pub struct Canvas<'env, 'local> {
    env: &'env mut JNIEnv<'local>,
    class: &'env GlobalRef,
}

impl<'env, 'local> Canvas<'env, 'local> {
    pub fn new(env: &'env mut JNIEnv<'local>, class: &'env GlobalRef) -> Self {
        Self { env, class }
    }

    pub fn binding(env: &mut JNIEnv<'_>) -> Result<GlobalRef> {
        let class = env.find_class(CLASS)?;
        Ok(env.new_global_ref(class)?)
    }

    pub fn clear_exception(&self) {
        let _ = self.env.exception_clear();
    }

    fn call(
        &mut self,
        name: &str,
        sig: &str,
        args: &[JValue<'_, '_>],
    ) -> Result<jni::objects::JValueOwned<'local>> {
        Ok(self
            .env
            .call_static_method(<&JClass>::from(self.class.as_obj()), name, sig, args)?)
    }

    pub fn bitmap(&mut self, width: i32, height: i32) -> Result<JObject<'local>> {
        Ok(self
            .call(
                "bitmap",
                "(II)Landroid/graphics/Bitmap;",
                &[width.into(), height.into()],
            )?
            .l()?)
    }

    pub fn fill(&mut self, bitmap: &JObject<'_>, color: u32) -> Result<()> {
        self.env
            .call_method(bitmap, "eraseColor", "(I)V", &[(color as i32).into()])?;
        Ok(())
    }

    pub fn crop(&mut self, bitmap: &JObject<'_>, area: Bounds) -> Result<JObject<'local>> {
        Ok(self
            .call(
                "crop",
                "(Landroid/graphics/Bitmap;IIII)Landroid/graphics/Bitmap;",
                &[
                    bitmap.into(),
                    (area.left as i32).into(),
                    (area.top as i32).into(),
                    (area.width() as i32).into(),
                    (area.height() as i32).into(),
                ],
            )?
            .l()?)
    }

    pub fn scale(
        &mut self,
        bitmap: &JObject<'_>,
        width: i32,
        height: i32,
    ) -> Result<JObject<'local>> {
        Ok(self
            .call(
                "scale",
                "(Landroid/graphics/Bitmap;II)Landroid/graphics/Bitmap;",
                &[bitmap.into(), width.into(), height.into()],
            )?
            .l()?)
    }

    pub fn recycle(&mut self, bitmap: &JObject<'_>) -> Result<()> {
        self.env.call_method(bitmap, "recycle", "()V", &[])?;
        Ok(())
    }

    pub fn same(&self, a: &JObject<'_>, b: &JObject<'_>) -> Result<bool> {
        Ok(self.env.is_same_object(a, b)?)
    }

    pub fn size(&mut self, object: &JObject<'_>, intrinsic: bool) -> Result<(i32, i32)> {
        let (w, h) = if intrinsic {
            ("getIntrinsicWidth", "getIntrinsicHeight")
        } else {
            ("getWidth", "getHeight")
        };
        let width = self.env.call_method(object, w, "()I", &[])?.i()?;
        let height = self.env.call_method(object, h, "()I", &[])?.i()?;
        Ok((width, height))
    }

    pub fn drawable_bitmap(&mut self, drawable: &JObject<'_>) -> Result<JObject<'local>> {
        Ok(self
            .call(
                "drawableBitmap",
                "(Landroid/graphics/drawable/Drawable;)Landroid/graphics/Bitmap;",
                &[drawable.into()],
            )?
            .l()?)
    }

    pub fn adaptive_layers(
        &mut self,
        drawable: &JObject<'_>,
    ) -> Result<Option<[JObject<'local>; 2]>> {
        let array = JObjectArray::from(
            self.call(
                "adaptiveLayers",
                "(Landroid/graphics/drawable/Drawable;)[Landroid/graphics/drawable/Drawable;",
                &[drawable.into()],
            )?
            .l()?,
        );
        if array.is_null() {
            return Ok(None);
        }
        Ok(Some([
            self.env.get_object_array_element(&array, 0)?,
            self.env.get_object_array_element(&array, 1)?,
        ]))
    }

    pub fn draw_drawable(
        &mut self,
        target: &JObject<'_>,
        drawable: &JObject<'_>,
        at: [i32; 4],
    ) -> Result<()> {
        let [l, t, r, b] = at;
        self.call(
            "drawDrawable",
            "(Landroid/graphics/Bitmap;Landroid/graphics/drawable/Drawable;IIII)V",
            &[
                target.into(),
                drawable.into(),
                l.into(),
                t.into(),
                r.into(),
                b.into(),
            ],
        )?;
        Ok(())
    }

    fn rounded_path(&mut self, at: [f32; 4]) -> Result<JObject<'local>> {
        let [l, t, r, b] = at;
        let path = self.env.new_object("android/graphics/Path", "()V", &[])?;
        let mut result = Ok(());
        trace_smooth_rect(
            Point::new(l, t),
            Point::new(r, b),
            (r - l) * CORNER_RATIO,
            CONTINUOUS_CORNER,
            |segment| {
                if result.is_err() {
                    return;
                }
                result = match segment {
                    PathSegment::Move(p) => {
                        self.env
                            .call_method(&path, "moveTo", "(FF)V", &[p.x.into(), p.y.into()])
                    }
                    PathSegment::Line(p) => {
                        self.env
                            .call_method(&path, "lineTo", "(FF)V", &[p.x.into(), p.y.into()])
                    }
                    PathSegment::Cubic(a, b, c) => self.env.call_method(
                        &path,
                        "cubicTo",
                        "(FFFFFF)V",
                        &[
                            a.x.into(),
                            a.y.into(),
                            b.x.into(),
                            b.y.into(),
                            c.x.into(),
                            c.y.into(),
                        ],
                    ),
                }
                .map(|_| ());
            },
        );
        result?;
        self.env.call_method(&path, "close", "()V", &[])?;
        Ok(path)
    }

    pub fn draw_bitmap(
        &mut self,
        target: &JObject<'_>,
        source: &JObject<'_>,
        at: [f32; 4],
        rounded: bool,
    ) -> Result<()> {
        let clip = if rounded {
            self.rounded_path(at)?
        } else {
            JObject::null()
        };
        let [l, t, r, b] = at;
        self.call(
            "drawBitmap",
            "(Landroid/graphics/Bitmap;Landroid/graphics/Bitmap;FFFFLandroid/graphics/Path;)V",
            &[
                target.into(),
                source.into(),
                l.into(),
                t.into(),
                r.into(),
                b.into(),
                (&clip).into(),
            ],
        )?;
        Ok(())
    }

    pub fn linear(
        &mut self,
        bitmap: &JObject<'_>,
        [x0, y0, x1, y1]: [f32; 4],
        colors: [u32; 2],
    ) -> Result<()> {
        self.call(
            "linear",
            "(Landroid/graphics/Bitmap;FFFFII)V",
            &[
                bitmap.into(),
                x0.into(),
                y0.into(),
                x1.into(),
                y1.into(),
                (colors[0] as i32).into(),
                (colors[1] as i32).into(),
            ],
        )?;
        Ok(())
    }

    pub fn radial(
        &mut self,
        bitmap: &JObject<'_>,
        [x, y, radius]: [f32; 3],
        colors: [u32; 2],
    ) -> Result<()> {
        self.call(
            "radial",
            "(Landroid/graphics/Bitmap;FFFII)V",
            &[
                bitmap.into(),
                x.into(),
                y.into(),
                radius.into(),
                (colors[0] as i32).into(),
                (colors[1] as i32).into(),
            ],
        )?;
        Ok(())
    }

    pub fn mask(
        &mut self,
        bitmap: &JObject<'_>,
        [x0, y0, x1, y1]: [f32; 4],
        edge: f32,
    ) -> Result<()> {
        self.call(
            "mask",
            "(Landroid/graphics/Bitmap;FFFFF)V",
            &[
                bitmap.into(),
                x0.into(),
                y0.into(),
                x1.into(),
                y1.into(),
                edge.into(),
            ],
        )?;
        Ok(())
    }

    pub fn alpha(
        &mut self,
        bitmap: &JObject<'_>,
        threshold: i32,
        area: Bounds,
    ) -> Result<Option<Bounds>> {
        if let Some([l, t, r, b]) = bitmap::alpha_bounds(self.env, bitmap, threshold) {
            return Ok((r != 0).then_some(Bounds {
                left: l as usize,
                top: t as usize,
                right: r as usize,
                bottom: b as usize,
            }));
        }
        let pixels = self.pixels(bitmap, area)?;
        Ok(crate::pixels::bounds(
            &pixels,
            area.width(),
            area,
            threshold,
            crate::pixels::MatchMode::Alpha,
        ))
    }

    pub fn pixels(&mut self, bitmap: &JObject<'_>, area: Bounds) -> Result<Vec<u32>> {
        let w = area.width() as i32;
        let h = area.height() as i32;
        let data = self
            .env
            .new_int_array(w.checked_mul(h).ok_or("Tile is too large")?)?;
        self.env.call_method(
            bitmap,
            "getPixels",
            "([IIIIIII)V",
            &[
                (&data).into(),
                0.into(),
                w.into(),
                (area.left as i32).into(),
                (area.top as i32).into(),
                w.into(),
                h.into(),
            ],
        )?;
        let pixels = read_argb(self.env, &data)?;
        self.env.delete_local_ref(data)?;
        Ok(pixels)
    }

    pub fn pixel(&mut self, bitmap: &JObject<'_>, x: i32, y: i32) -> Result<u32> {
        Ok(self
            .env
            .call_method(bitmap, "getPixel", "(II)I", &[x.into(), y.into()])?
            .i()? as u32)
    }

    pub fn replace(
        &mut self,
        bitmap: &JObject<'_>,
        pixels: Vec<u32>,
        width: i32,
        height: i32,
    ) -> Result<()> {
        let data: JIntArray = self.env.new_int_array(pixels.len().try_into()?)?;
        write_argb(self.env, &data, pixels)?;
        self.env.call_method(
            bitmap,
            "setPixels",
            "([IIIIIII)V",
            &[
                (&data).into(),
                0.into(),
                width.into(),
                0.into(),
                0.into(),
                width.into(),
                height.into(),
            ],
        )?;
        self.env.delete_local_ref(data)?;
        Ok(())
    }

    pub fn decode(&mut self, bytes: &[u8]) -> Result<JObject<'local>> {
        let array = self.env.byte_array_from_slice(bytes)?;
        let bitmap = self
            .call(
                "decodePng",
                "([B)Landroid/graphics/Bitmap;",
                &[(&array).into()],
            )?
            .l()?;
        self.env.delete_local_ref(array)?;
        Ok(bitmap)
    }

    pub fn encode(&mut self, bitmap: &JObject<'_>) -> Result<Vec<u8>> {
        let array = JByteArray::from(
            self.call(
                "encodePng",
                "(Landroid/graphics/Bitmap;)[B",
                &[bitmap.into()],
            )?
            .l()?,
        );
        if array.is_null() {
            return Ok(Vec::new());
        }
        let bytes = self.env.convert_byte_array(&array)?;
        self.env.delete_local_ref(array)?;
        Ok(bytes)
    }

    pub fn tile(
        &mut self,
        back: &JObject<'_>,
        fore: &JObject<'_>,
        placement: [f32; 4],
    ) -> Result<Tile> {
        let back = self.env.new_global_ref(back)?;
        let fore = if fore.is_null() {
            None
        } else {
            Some(self.env.new_global_ref(fore)?)
        };
        Ok(Tile {
            back,
            fore,
            placement,
        })
    }
}
