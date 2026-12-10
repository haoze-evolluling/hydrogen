use super::{Result, platform, string, text_method};
use jni::JNIEnv;
use jni::objects::{JObject, JObjectArray, JString, JValue};
use std::sync::Mutex;

static COUNT_WRITES: Mutex<()> = Mutex::new(());

fn launch_stats<'local>(
    env: &mut JNIEnv<'local>,
    android: &JObject<'_>,
) -> Result<JObject<'local>> {
    let name = env.new_string("launch_stats")?;
    Ok(env
        .call_method(
            android,
            "preferences",
            "(Ljava/lang/String;)Landroid/content/SharedPreferences;",
            &[(&name).into()],
        )?
        .l()?)
}

fn package_name<'local>(env: &mut JNIEnv<'local>, app: &JObject<'_>) -> Result<JString<'local>> {
    Ok(env
        .call_method(app, "getPackageName", "()Ljava/lang/String;", &[])?
        .l()?
        .into())
}

fn count(env: &mut JNIEnv<'_>, counts: &JObject<'_>, package: &JString<'_>) -> Result<i32> {
    let value = env
        .call_method(
            counts,
            "get",
            "(Ljava/lang/Object;)Ljava/lang/Object;",
            &[package.into()],
        )?
        .l()?;
    if value.is_null() || !env.is_instance_of(&value, "java/lang/Integer")? {
        return Ok(0);
    }
    Ok(env.call_method(value, "intValue", "()I", &[])?.i()?)
}

pub fn default_dock(
    env: &mut JNIEnv<'_>,
    android: &JObject<'_>,
    apps: &JObjectArray<'_>,
) -> Result<Vec<String>> {
    let stats = launch_stats(env, android)?;
    let counts = env
        .call_method(stats, "getAll", "()Ljava/util/Map;", &[])?
        .l()?;
    let mut ranked = Vec::new();
    for i in 0..env.get_array_length(apps)? {
        env.with_local_frame(12, |env| -> Result<()> {
            let app = env.get_object_array_element(apps, i)?;
            let key = package_name(env, &app)?;
            let package = string(env, &key)?;
            if package != "com.android.settings" {
                let label = text_method(env, &app, "getLabel")?;
                ranked.push((
                    count(env, &counts, &key)?,
                    platform::lower_key(env, android, &label)?,
                    package,
                ));
            }
            Ok(())
        })?;
    }
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut slots = vec!["library".into()];
    slots.extend(
        ranked
            .into_iter()
            .take(5)
            .map(|(_, _, package)| format!("app:{package}")),
    );
    slots.push("settings".into());
    Ok(slots)
}

pub fn launch(env: &mut JNIEnv<'_>, android: &JObject<'_>, app: &JObject<'_>) -> Result<bool> {
    let intent = env
        .call_method(app, "getLaunchIntent", "()Landroid/content/Intent;", &[])?
        .l()?;
    if !env
        .call_method(
            android,
            "launch",
            "(Landroid/content/Intent;)Z",
            &[(&intent).into()],
        )?
        .z()?
    {
        return Ok(false);
    }
    let _lock = COUNT_WRITES.lock().unwrap_or_else(|e| e.into_inner());
    let stats = launch_stats(env, android)?;
    let key = package_name(env, app)?;
    let count = env
        .call_method(
            &stats,
            "getInt",
            "(Ljava/lang/String;I)I",
            &[(&key).into(), JValue::Int(0)],
        )?
        .i()?;
    let editor = env
        .call_method(
            stats,
            "edit",
            "()Landroid/content/SharedPreferences$Editor;",
            &[],
        )?
        .l()?;
    env.call_method(
        &editor,
        "putInt",
        "(Ljava/lang/String;I)Landroid/content/SharedPreferences$Editor;",
        &[(&key).into(), JValue::Int(count.wrapping_add(1))],
    )?;
    env.call_method(editor, "apply", "()V", &[])?;
    Ok(true)
}
