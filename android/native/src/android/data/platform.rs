use super::{Result, string};
use jni::JNIEnv;
use jni::objects::{JObject, JObjectArray, JString, JValue};

pub fn label(
    env: &mut JNIEnv<'_>,
    android: &JObject<'_>,
    info: &JObject<'_>,
) -> Result<Option<String>> {
    let value = JString::from(
        env.call_method(
            android,
            "label",
            "(Landroid/content/pm/ApplicationInfo;)Ljava/lang/String;",
            &[info.into()],
        )?
        .l()?,
    );
    if value.is_null() {
        return Ok(None);
    }
    Ok(Some(string(env, &value)?))
}

pub fn lower_key(env: &mut JNIEnv<'_>, android: &JObject<'_>, label: &str) -> Result<Vec<u16>> {
    let label = env.new_string(label)?;
    let key = JString::from(
        env.call_method(
            android,
            "lowercase",
            "(Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(&label)],
        )?
        .l()?,
    );
    let text = string(env, &key)?;
    Ok(text.encode_utf16().collect())
}

pub fn read_atomic(env: &mut JNIEnv<'_>, android: &JObject<'_>, name: &str) -> Result<String> {
    let name = env.new_string(name)?;
    let value = JString::from(
        env.call_method(
            android,
            "readAtomic",
            "(Ljava/lang/String;)Ljava/lang/String;",
            &[JValue::Object(&name)],
        )?
        .l()?,
    );
    string(env, &value)
}

pub fn write_atomic(
    env: &mut JNIEnv<'_>,
    android: &JObject<'_>,
    name: &str,
    value: &str,
) -> Result<()> {
    let name = env.new_string(name)?;
    let value = env.new_string(value)?;
    env.call_method(
        android,
        "writeAtomic",
        "(Ljava/lang/String;Ljava/lang/String;)V",
        &[JValue::Object(&name), JValue::Object(&value)],
    )?;
    Ok(())
}

pub fn activities<'local>(
    env: &mut JNIEnv<'local>,
    android: &JObject<'_>,
    category: &str,
) -> Result<JObjectArray<'local>> {
    let category = env.new_string(category)?;
    Ok(env
        .call_method(
            android,
            "query",
            "(Ljava/lang/String;)[Landroid/content/pm/ResolveInfo;",
            &[JValue::Object(&category)],
        )?
        .l()?
        .into())
}

pub fn launch_intent<'local>(
    env: &mut JNIEnv<'local>,
    android: &JObject<'_>,
    package: &str,
    activity: &str,
    category: &str,
) -> Result<JObject<'local>> {
    let package = env.new_string(package)?;
    let activity = env.new_string(activity)?;
    let category = env.new_string(category)?;
    Ok(env
        .call_method(
            android,
            "launchIntent",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            &[
                JValue::Object(&package),
                JValue::Object(&activity),
                JValue::Object(&category),
            ],
        )?
        .l()?)
}

pub fn has_package(env: &mut JNIEnv<'_>, android: &JObject<'_>, package: &str) -> Result<bool> {
    let package = env.new_string(package)?;
    Ok(env
        .call_method(
            android,
            "hasPackage",
            "(Ljava/lang/String;)Z",
            &[JValue::Object(&package)],
        )?
        .z()?)
}

pub fn drawable<'local>(
    env: &mut JNIEnv<'local>,
    android: &JObject<'_>,
    info: &JObject<'_>,
    name: &str,
) -> Result<JObject<'local>> {
    Ok(env
        .call_method(
            android,
            name,
            "(Landroid/content/pm/ApplicationInfo;)Landroid/graphics/drawable/Drawable;",
            &[info.into()],
        )?
        .l()?)
}
