mod bitmap;
pub(crate) mod data;
mod desktop;
mod render;
mod theme;
mod update;

use jni::JNIEnv;
use jni::objects::{JIntArray, JObject, JObjectArray, JString};
use jni::sys::jint;
use std::panic::{AssertUnwindSafe, catch_unwind};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn string(env: &mut JNIEnv<'_>, value: &JString<'_>) -> Result<String> {
    if value.is_null() {
        return Ok(String::new());
    }
    Ok(env.get_string(value)?.into())
}

fn text_field(env: &mut JNIEnv<'_>, object: &JObject<'_>, name: &str) -> Result<String> {
    let value = JString::from(env.get_field(object, name, "Ljava/lang/String;")?.l()?);
    string(env, &value)
}

fn string_at(env: &mut JNIEnv<'_>, values: &JObjectArray<'_>, i: i32) -> Result<String> {
    let value = JString::from(env.get_object_array_element(values, i)?);
    let value = env.auto_local(value);
    string(env, value.as_ref())
}

fn read_strings(env: &mut JNIEnv<'_>, array: &JObjectArray<'_>) -> Result<Vec<String>> {
    let count = env.get_array_length(array)?;
    (0..count).map(|i| string_at(env, array, i)).collect()
}

fn java_strings<'local, 'a>(
    env: &mut JNIEnv<'local>,
    values: impl ExactSizeIterator<Item = &'a str>,
) -> Result<JObjectArray<'local>> {
    let array = env.new_object_array(
        values.len().try_into()?,
        "java/lang/String",
        JObject::null(),
    )?;
    for (i, value) in values.enumerate() {
        let value = env.new_string(value)?;
        let value = env.auto_local(value);
        env.set_object_array_element(&array, i as i32, &*value)?;
    }
    Ok(array)
}

/// Translate failures at the JVM boundary. An exception raised by a Java call stays pending.
fn call<'local, T>(
    env: &mut JNIEnv<'local>,
    default: T,
    work: impl FnOnce(&mut JNIEnv<'local>) -> Result<T>,
) -> T {
    call_with_exception(env, default, "java/lang/IllegalStateException", work)
}

fn call_with_exception<'local, T>(
    env: &mut JNIEnv<'local>,
    default: T,
    exception: &str,
    work: impl FnOnce(&mut JNIEnv<'local>) -> Result<T>,
) -> T {
    let message = match catch_unwind(AssertUnwindSafe(|| work(env))) {
        Ok(Ok(value)) => return value,
        Ok(Err(error)) => error.to_string(),
        Err(_) => "Hydrogen native code panicked".to_owned(),
    };
    if matches!(env.exception_check(), Ok(false)) {
        let _ = env.throw_new(exception, message);
    }
    default
}

fn read_argb(env: &JNIEnv<'_>, array: &JIntArray<'_>) -> Result<Vec<u32>> {
    let mut pixels = vec![0; env.get_array_length(array)? as usize];
    env.get_int_array_region(array, 0, &mut pixels)?;
    Ok(pixels.into_iter().map(|pixel| pixel as u32).collect())
}

fn write_argb(env: &JNIEnv<'_>, array: &JIntArray<'_>, pixels: Vec<u32>) -> Result<()> {
    let values: Vec<jint> = pixels.into_iter().map(|pixel| pixel as jint).collect();
    env.set_int_array_region(array, 0, &values)?;
    Ok(())
}
