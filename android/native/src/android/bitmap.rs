use jni::JNIEnv;
use jni::objects::JObject;
use jni::sys::{JNIEnv as RawEnv, jobject};
use std::ffi::{c_int, c_void};
use std::ptr;
use std::slice;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct BitmapInfo {
    width: u32,
    height: u32,
    stride: u32,
    format: i32,
    flags: u32,
}

#[link(name = "jnigraphics")]
unsafe extern "C" {
    fn AndroidBitmap_getInfo(env: *mut RawEnv, bitmap: jobject, info: *mut BitmapInfo) -> c_int;
    fn AndroidBitmap_lockPixels(env: *mut RawEnv, bitmap: jobject, data: *mut *mut c_void)
    -> c_int;
    fn AndroidBitmap_unlockPixels(env: *mut RawEnv, bitmap: jobject) -> c_int;
}

struct LockedBitmap {
    env: *mut RawEnv,
    bitmap: jobject,
}

impl Drop for LockedBitmap {
    fn drop(&mut self) {
        // The guard lives on the JNI thread for the duration of with_rgba.
        unsafe { AndroidBitmap_unlockPixels(self.env, self.bitmap) };
    }
}

pub(super) fn with_rgba<T>(
    env: &JNIEnv<'_>,
    bitmap: &JObject<'_>,
    work: impl FnOnce(usize, usize, usize, &[u8]) -> T,
) -> Option<T> {
    const RGBA_8888: i32 = 1;
    let env = env.get_raw();
    let bitmap = bitmap.as_raw();
    let mut info = BitmapInfo::default();
    let mut data = ptr::null_mut();
    // The bitmap is a live local/global reference on this JNI thread.
    if unsafe { AndroidBitmap_getInfo(env, bitmap, &mut info) } != 0 || info.format != RGBA_8888 {
        return None;
    }
    let width = info.width as usize;
    let height = info.height as usize;
    let stride = info.stride as usize;
    let length = stride.checked_mul(height)?;
    if stride == 0 || width.checked_mul(4)? > stride || length > isize::MAX as usize {
        return None;
    }
    if unsafe { AndroidBitmap_lockPixels(env, bitmap, &mut data) } != 0 {
        return None;
    }
    let _lock = LockedBitmap { env, bitmap };
    if data.is_null() {
        return None;
    }
    // Android keeps the stride-wide rows accessible until the lock is released.
    let rgba = unsafe { slice::from_raw_parts(data.cast::<u8>(), length) };
    Some(work(width, height, stride, rgba))
}

pub(super) fn alpha_bounds(
    env: &JNIEnv<'_>,
    bitmap: &JObject<'_>,
    threshold: i32,
) -> Option<[i32; 4]> {
    with_rgba(env, bitmap, |width, height, stride, rgba| {
        let mut bounds = [width as i32, height as i32, 0, 0];
        let matches = |&[_, _, _, alpha]: &[u8; 4]| i32::from(alpha) > threshold;
        for (y, row) in rgba.chunks_exact(stride).enumerate() {
            let (pixels, _) = row[..width * 4].as_chunks::<4>();
            if let Some(left) = pixels.iter().position(matches) {
                let right = pixels.iter().rposition(matches).unwrap_or(left) + 1;
                bounds[0] = bounds[0].min(left as i32);
                bounds[1] = bounds[1].min(y as i32);
                bounds[2] = bounds[2].max(right as i32);
                bounds[3] = (y + 1) as i32;
            }
        }
        bounds
    })
}
