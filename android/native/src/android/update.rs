use super::{call, string};
use crate::update::{ReleaseLookup, parse_latest};
use jni::JNIEnv;
use jni::objects::{JObject, JString};
use jni::sys::jobject;
use std::ptr::null_mut;

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_data_updater_ReleaseDocument_parseLatestRelease(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    payload: JString<'_>,
    version: JString<'_>,
) -> jobject {
    call(&mut env, null_mut(), |env| {
        let payload = string(env, &payload)?;
        let version = string(env, &version)?;
        let result =
            match parse_latest(&payload, &version) {
                ReleaseLookup::Available(info) => {
                    let version = env.new_string(info.version)?;
                    let url = env.new_string(info.download_url)?;
                    let name = env.new_string(info.file_name)?;
                    let notes = env.new_string(info.release_notes)?;
                    let info = env.new_object("com/hydrogen/launcher/data/updater/UpdateInfo",
                    "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)V",
                    &[(&version).into(), (&url).into(), (&name).into(), (&notes).into()])?;
                    env.new_object(
                        "com/hydrogen/launcher/data/updater/ReleaseLookup$Available",
                        "(Lcom/hydrogen/launcher/data/updater/UpdateInfo;)V",
                        &[(&info).into()],
                    )?
                }
                ReleaseLookup::UpToDate => env
                    .get_static_field(
                        "com/hydrogen/launcher/data/updater/ReleaseLookup$UpToDate",
                        "INSTANCE",
                        "Lcom/hydrogen/launcher/data/updater/ReleaseLookup$UpToDate;",
                    )?
                    .l()?,
                ReleaseLookup::Failed(reason) => {
                    let reason = env.new_string(reason)?;
                    env.new_object(
                        "com/hydrogen/launcher/data/updater/ReleaseLookup$Failed",
                        "(Ljava/lang/String;)V",
                        &[(&reason).into()],
                    )?
                }
            };
        Ok(result.into_raw())
    })
}
