//! Phase 0 surface feasibility probe. Nothing here is wired into the production
//! renderer; it only exercises ANativeWindow -> wgpu::Surface on the device.

mod surface;

use crate::android::call;
use jni::JNIEnv;
use jni::objects::JObject;
use jni::sys::{jboolean, jint, jstring};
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
    call(&mut env, std::ptr::null_mut(), |env| {
        Ok(env.new_string(surface::lifecycle_state())?.into_raw())
    })
}
