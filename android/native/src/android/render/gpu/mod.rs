//! wgpu GPU infrastructure: device context, texture store, WGSL shaders,
//! uniform arena, pipeline conventions and the recorded frame command list.
//! The Phase 0 surface probe still lives in `surface.rs` and is kept as the
//! feasibility baseline it proved.
#![allow(dead_code, unused_imports)]

mod batch;
mod context;
mod error;
mod frame;
mod pipeline;
mod runtime;
mod selftest;
mod shader;
mod surface;
mod target;
mod texture;
mod uniform;

pub use batch::{record_batch_current, record_batch_scissored_current};
pub use context::GpuContext;
pub use error::{GpuError, GpuErrorKind};
pub use frame::{
    BatchDraw, BatchRun, Frame, FrameCommand, FrameDevices, GlassBlurDraw, GlassCropDraw,
    GlassSurfaceDraw, TileBakeDraw,
};
pub use pipeline::{BatchPipeline, BatchVertex, GlassPipelines, TilePipeline};
pub use runtime::GpuRuntime;
pub use runtime::{
    begin_frame, discard_frame, install_offscreen, install_surface, is_available, is_offscreen,
    read_offscreen_pixels, resize, shutdown, submit_frame, with_runtime,
};
pub use target::RenderTarget;
pub use texture::{TextureHandle, TextureStore};
pub use uniform::{
    BatchUniform, GlassBlurUniform, GlassCropUniform, GlassSurfaceUniform, TileUniform,
    UniformArena,
};

use crate::android::call;
use jni::JNIEnv;
use jni::objects::JObject;
use jni::sys::{jboolean, jbyteArray, jint, jstring};
use std::ffi::c_char;

unsafe extern "C" {
    fn __android_log_write(priority: i32, tag: *const c_char, message: *const c_char) -> i32;
}

pub(super) fn log(message: &str) {
    if let Ok(message) = std::ffi::CString::new(message) {
        // SAFETY: both pointers are valid for the duration of the call; the
        // Android logger copies the supplied C strings before returning.
        unsafe {
            __android_log_write(4, c"HydrogenRender".as_ptr(), message.as_ptr());
        }
    }
}

pub(super) fn log_error(message: &str) {
    if let Ok(message) = std::ffi::CString::new(message) {
        // SAFETY: both pointers are valid for the duration of the call; the
        // Android logger copies the supplied C strings before returning.
        unsafe {
            __android_log_write(6, c"HydrogenRender".as_ptr(), message.as_ptr());
        }
    }
}

pub(super) fn install_panic_hook() {
    use std::sync::Once;
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            log(&format!("SurfaceProbe panic: {info}"));
            previous(info);
        }));
    });
}

/// Upload RGBA8 pixels to the current thread's `TextureStore`. Returns the
/// opaque handle or 0 (after logging) when no runtime exists or the upload
/// fails. The u32 handle contract is unchanged from the legacy GL path.
pub fn texture_rgba(size: crate::geometry::Size, stride: usize, pixels: &[u8]) -> u32 {
    match runtime::with_runtime(|runtime| runtime.textures.create_rgba(size, stride, pixels)) {
        Some(Ok(handle)) => handle,
        Some(Err(error)) => {
            log_error(&format!("texture_rgba: {error}"));
            0
        }
        None => 0,
    }
}

pub fn delete_textures(handles: &[u32]) {
    runtime::with_runtime(|runtime| {
        let live: Vec<u32> = handles.iter().copied().filter(|h| *h != 0).collect();
        runtime.textures.delete(&live);
    });
}

pub fn upload_bitmap(env: &JNIEnv<'_>, bitmap: &JObject<'_>) -> u32 {
    if bitmap.is_null() {
        return 0;
    }
    super::super::bitmap::with_rgba(env, bitmap, |w, h, stride, pixels| {
        texture_rgba(
            crate::geometry::Size {
                width: w as i32,
                height: h as i32,
            },
            stride,
            pixels,
        )
    })
    .unwrap_or(0)
}

pub fn white_texture() -> u32 {
    runtime::with_runtime(|runtime| runtime.white).unwrap_or(0)
}

/// (blur available, liquid lens available) for the current runtime's sdk tier.
pub fn glass_capabilities() -> (bool, bool) {
    runtime::with_runtime(|runtime| (runtime.has_blur(), runtime.has_lens()))
        .unwrap_or((false, false))
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_SurfaceProbeNative_nativeProbeAll<'local>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
    surface: JObject<'local>,
    width: jint,
    height: jint,
) -> jstring {
    install_panic_hook();
    call(&mut env, std::ptr::null_mut(), |env| {
        Ok(env
            .new_string(surface::probe_all(env, &surface, width, height))?
            .into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_SurfaceProbeNative_nativeLifecycleAttach<
    'local,
>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
    surface: JObject<'local>,
    width: jint,
    height: jint,
) -> jboolean {
    call(&mut env, 0, |env| {
        Ok(surface::lifecycle_attach(env, &surface, width, height) as jboolean)
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_SurfaceProbeNative_nativeLifecycleDetach(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
) {
    call(&mut env, (), |_| {
        surface::lifecycle_detach();
        Ok(())
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_SurfaceProbeNative_nativeLifecycleState<
    'local,
>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
) -> jstring {
    install_panic_hook();
    call(&mut env, std::ptr::null_mut(), |env| {
        Ok(env.new_string(surface::lifecycle_state())?.into_raw())
    })
}

fn report_string(env: &mut JNIEnv<'_>, report: String) -> jstring {
    env.new_string(report)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_GpuPhaseOneNative_nativeContextSelfTest<
    'local,
>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
) -> jstring {
    install_panic_hook();
    call(&mut env, std::ptr::null_mut(), |env| {
        Ok(report_string(env, selftest::context_self_test()))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_GpuPhaseOneNative_nativeContextLifecycle<
    'local,
>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
    surface: JObject<'local>,
    width: jint,
    height: jint,
) -> jstring {
    install_panic_hook();
    call(&mut env, std::ptr::null_mut(), |env| {
        Ok(report_string(
            env,
            selftest::context_lifecycle(env, &surface, width, height),
        ))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_GpuPhaseOneNative_nativeShaderSelfTest<
    'local,
>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
) -> jstring {
    install_panic_hook();
    call(&mut env, std::ptr::null_mut(), |env| {
        Ok(report_string(env, selftest::shader_self_test()))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_GpuPhaseOneNative_nativeTextureSelfTest<
    'local,
>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
) -> jstring {
    install_panic_hook();
    call(&mut env, std::ptr::null_mut(), |env| {
        Ok(report_string(env, selftest::texture_self_test()))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_GpuPhaseOneNative_nativeBatchReference<
    'local,
>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
    width: jint,
    height: jint,
) -> jbyteArray {
    install_panic_hook();
    call(
        &mut env,
        std::ptr::null_mut(),
        |env| match selftest::batch_reference(width, height) {
            Some(bytes) => Ok(env.byte_array_from_slice(&bytes)?.into_raw()),
            None => Ok(std::ptr::null_mut()),
        },
    )
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_GpuPhaseOneNative_nativeBatchWgpu<'local>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
    width: jint,
    height: jint,
) -> jbyteArray {
    install_panic_hook();
    call(
        &mut env,
        std::ptr::null_mut(),
        |env| match selftest::batch_wgpu(width, height) {
            Some(bytes) => Ok(env.byte_array_from_slice(&bytes)?.into_raw()),
            None => Ok(std::ptr::null_mut()),
        },
    )
}
