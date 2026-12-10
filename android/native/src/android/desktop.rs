use super::{Result, call, call_with_exception, java_strings, read_strings, string, text_field};
use crate::desktop::{self, DesktopConfig, SCENES, archive, invalid};
use jni::JNIEnv;
use jni::objects::{JObject, JObjectArray, JString};
use jni::sys::{jboolean, jintArray, jlong, jobject, jobjectArray, jstring};
use std::collections::BTreeMap;
use std::path::Path;
use std::ptr::null_mut;

const STATE: &str = "com/hydrogen/launcher/data/DesktopFields";
const INVALID: &str = "java/lang/IllegalArgumentException";

fn field_array(env: &mut JNIEnv<'_>, value: &JObject<'_>, name: &str) -> Result<Vec<String>> {
    let field = JObjectArray::from(env.get_field(value, name, "[Ljava/lang/String;")?.l()?);
    read_strings(env, &field)
}

fn input(env: &mut JNIEnv<'_>, value: &JObject<'_>) -> Result<DesktopConfig> {
    let mut docks = BTreeMap::new();
    for scene in SCENES {
        let slots = field_array(env, value, scene)?;
        if !slots.is_empty() {
            docks.insert(scene.to_owned(), slots);
        }
    }
    let packages = field_array(env, value, "coverPackages")?;
    let ids = field_array(env, value, "coverIds")?;
    if packages.len() != ids.len() {
        return Err(invalid("Mismatched cover ids").into());
    }
    Ok(DesktopConfig {
        wallpaper: text_field(env, value, "wallpaper")?,
        bing_auto_update: env.get_field(value, "bingAutoUpdate", "Z")?.z()?,
        idle_seconds: env.get_field(value, "idleSeconds", "I")?.i()?,
        dark_clock: env.get_field(value, "darkClock", "Z")?.z()?,
        hidden: field_array(env, value, "hidden")?.into_iter().collect(),
        recent_first: env.get_field(value, "recentFirst", "Z")?.z()?,
        scene: text_field(env, value, "scene")?,
        docks,
        covers: packages.into_iter().zip(ids).collect(),
        blur_mode: env.get_field(value, "blurMode", "I")?.i()?.try_into()?,
        ..DesktopConfig::default()
    })
}

fn output<'local>(env: &mut JNIEnv<'local>, value: &DesktopConfig) -> Result<JObject<'local>> {
    let wallpaper = env.new_string(&value.wallpaper)?;
    let scene = env.new_string(&value.scene)?;
    let hidden = java_strings(env, value.hidden.iter().map(String::as_str))?;
    let mut slots = |name| {
        let values = value.docks.get(name).map(Vec::as_slice).unwrap_or_default();
        java_strings(env, values.iter().map(String::as_str))
    };
    let family = slots("family")?;
    let movies = slots("movies")?;
    let games = slots("games")?;
    let cover_packages = java_strings(env, value.covers.keys().map(String::as_str))?;
    let cover_ids = java_strings(env, value.covers.values().map(String::as_str))?;
    Ok(env.new_object(STATE,
        "(Ljava/lang/String;IZ[Ljava/lang/String;ZLjava/lang/String;[Ljava/lang/String;[Ljava/lang/String;[Ljava/lang/String;[Ljava/lang/String;[Ljava/lang/String;IZ)V",
        &[(&wallpaper).into(), value.idle_seconds.into(), value.dark_clock.into(), (&hidden).into(),
            value.recent_first.into(), (&scene).into(), (&family).into(), (&movies).into(), (&games).into(),
            (&cover_packages).into(), (&cover_ids).into(), (value.blur_mode as i32).into(),
            value.bing_auto_update.into()])?)
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_encode(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    value: JObject<'_>,
) -> jstring {
    call_with_exception(&mut env, null_mut(), INVALID, |env| {
        let config = input(env, &value)?;
        Ok(env.new_string(config.encode()?)?.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_decode(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    json: JString<'_>,
) -> jobject {
    call_with_exception(&mut env, null_mut(), INVALID, |env| {
        let config = DesktopConfig::decode(&string(env, &json)?)?;
        Ok(output(env, &config)?.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_dock(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    value: JObject<'_>,
    installed: JObjectArray<'_>,
    fallback: JObjectArray<'_>,
) -> jobjectArray {
    call(&mut env, null_mut(), |env| {
        let config = input(env, &value)?;
        let installed = read_strings(env, &installed)?;
        let fallback = read_strings(env, &fallback)?;
        let slots = config.dock(&installed, fallback);
        Ok(java_strings(env, slots.iter().map(String::as_str))?.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_library(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    value: JObject<'_>,
    apps: JObjectArray<'_>,
    recent: JObjectArray<'_>,
) -> jintArray {
    call(&mut env, null_mut(), |env| {
        let config = input(env, &value)?;
        let apps = read_strings(env, &apps)?;
        let recent = read_strings(env, &recent)?;
        let order: Vec<_> = config
            .library(&apps, &recent)
            .into_iter()
            .map(|i| i as i32)
            .collect();
        let array = env.new_int_array(order.len().try_into()?)?;
        env.set_int_array_region(&array, 0, &order)?;
        Ok(array.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_artworkIds(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    value: JObject<'_>,
) -> jobjectArray {
    call(&mut env, null_mut(), |env| {
        let config = input(env, &value)?;
        Ok(java_strings(env, config.artwork_ids().into_iter())?.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_referencedApps(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    value: JObject<'_>,
) -> jobjectArray {
    call(&mut env, null_mut(), |env| {
        let config = input(env, &value)?;
        Ok(java_strings(env, config.referenced_apps().into_iter())?.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_remapArtwork(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    value: JObject<'_>,
    old: JObjectArray<'_>,
    new: JObjectArray<'_>,
) -> jobject {
    call_with_exception(&mut env, null_mut(), INVALID, |env| {
        let mut config = input(env, &value)?;
        let old = read_strings(env, &old)?;
        let new = read_strings(env, &new)?;
        if old.len() != new.len() {
            return Err(invalid("Mismatched artwork ids").into());
        }
        let replacements: BTreeMap<_, _> = old.into_iter().zip(new).collect();
        config.remap_artwork(|id| replacements.get(id).cloned())?;
        Ok(output(env, &config)?.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_recordLaunch(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    name: JString<'_>,
    recent: JObjectArray<'_>,
) -> jobjectArray {
    call(&mut env, null_mut(), |env| {
        let name = string(env, &name)?;
        let recent = read_strings(env, &recent)?;
        let updated = desktop::record_launch(name, recent);
        Ok(java_strings(env, updated.iter().map(String::as_str))?.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_isArtworkId(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    id: JString<'_>,
) -> jboolean {
    call(&mut env, 0, |env| {
        Ok(desktop::is_artwork_id(&string(env, &id)?).into())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_idleChoices(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
) -> jintArray {
    call(&mut env, null_mut(), |env| {
        let choices = desktop::IDLE_CHOICES;
        let array = env.new_int_array(choices.len() as i32)?;
        env.set_int_array_region(&array, 0, &choices)?;
        Ok(array.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_archiveLimit(
    _: JNIEnv<'_>,
    _: JObject<'_>,
) -> jlong {
    archive::ARCHIVE_LIMIT as jlong
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_exportBackup(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    value: JObject<'_>,
    destination: JString<'_>,
    artwork: JString<'_>,
) {
    call_with_exception(&mut env, (), INVALID, |env| {
        let config = input(env, &value)?;
        let destination = string(env, &destination)?;
        let artwork = string(env, &artwork)?;
        Ok(archive::export(
            Path::new(&destination),
            Path::new(&artwork),
            &config,
        )?)
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_NativeDesktop_restoreBackup(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    source: JString<'_>,
    staging: JString<'_>,
) -> jobject {
    call_with_exception(&mut env, null_mut(), INVALID, |env| {
        let source = string(env, &source)?;
        let staging = string(env, &staging)?;
        let config = archive::extract(Path::new(&source), Path::new(&staging))?;
        Ok(output(env, &config)?.into_raw())
    })
}
