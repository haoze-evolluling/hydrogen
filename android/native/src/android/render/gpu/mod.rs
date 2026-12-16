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
mod selftest;
mod shader;
mod surface;
mod texture;
mod uniform;

pub use context::GpuContext;
pub use error::{GpuError, GpuErrorKind};
pub use frame::{BatchDraw, BatchRun, Frame, FrameCommand};
pub use pipeline::{BatchPipeline, BatchVertex};
pub use texture::{TextureHandle, TextureStore};
pub use uniform::{BatchUniform, UniformArena};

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
