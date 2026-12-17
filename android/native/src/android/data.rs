pub(crate) mod cache;
mod canvas;
mod catalog;
mod painter;
mod platform;
mod repository;
mod usage;

use super::theme::layout;
use super::{Result, call, java_strings, string, text_field};
use crate::geometry::Size;
use jni::JNIEnv;
use jni::objects::{JObject, JObjectArray, JString};
use jni::sys::{jboolean, jfloat, jint, jobject, jobjectArray};
use std::ptr::null_mut;

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeData_artworkWidthForViewport(
    _: JNIEnv<'_>,
    _: JObject<'_>,
    width: jint,
    height: jint,
    density: jfloat,
) -> jint {
    layout::artwork_width(Size { width, height }, density)
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeData_load<'local>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
    android: JObject<'local>,
    width: jint,
    resources: JString<'local>,
    refresh: jboolean,
    caller: JObject<'local>,
) -> jobjectArray {
    call(&mut env, null_mut(), |env| {
        Ok(repository::load(env, &android, width, resources, refresh != 0, &caller)?.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeData_launch(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    android: JObject<'_>,
    app: JObject<'_>,
) -> jboolean {
    call(&mut env, 0, |env| {
        Ok(usage::launch(env, &android, &app)?.into())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeData_defaultDock<'local>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
    android: JObject<'local>,
    apps: JObjectArray<'local>,
) -> jobjectArray {
    call(&mut env, null_mut(), |env| {
        let slots = usage::default_dock(env, &android, &apps)?;
        Ok(java_strings(env, slots.iter().map(String::as_str))?.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeData_asset(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    android: JObject<'_>,
    name: JString<'_>,
) -> jobject {
    call(&mut env, null_mut(), |env| {
        Ok(cache::asset(env, &android, &name)?.into_raw())
    })
}

fn text_method(env: &mut JNIEnv<'_>, object: &JObject<'_>, name: &str) -> Result<String> {
    let value = JString::from(
        env.call_method(object, name, "()Ljava/lang/String;", &[])?
            .l()?,
    );
    string(env, &value)
}
