use super::{Result, platform, string, text_field, text_method};
use jni::JNIEnv;
use jni::objects::{GlobalRef, JObject, JObjectArray, JString, JValue};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

const INDEX: &str = "launcher-apps.json";
const INFO: &str = "android.intent.category.INFO";
const LAUNCHER: &str = "android.intent.category.LAUNCHER";
const LEANBACK: &str = "android.intent.category.LEANBACK_LAUNCHER";

#[derive(Clone, Serialize, Deserialize)]
pub struct Row {
    pub package: String,
    pub revision: String,
    pub label: String,
    system: bool,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    resources: String,
    apps: Vec<Row>,
}

pub struct App {
    pub row: Row,
    pub activity: String,
    pub category: &'static str,
    pub info: GlobalRef,
}

fn each_activity(
    env: &mut JNIEnv<'_>,
    android: &JObject<'_>,
    category: &str,
    mut visit: impl FnMut(&mut JNIEnv<'_>, String, JObject<'_>) -> Result<()>,
) -> Result<()> {
    let items = platform::activities(env, android, category)?;
    for i in 0..env.get_array_length(&items)? {
        env.with_local_frame(24, |env| {
            let resolved = env.get_object_array_element(&items, i)?;
            let activity = env
                .get_field(
                    resolved,
                    "activityInfo",
                    "Landroid/content/pm/ActivityInfo;",
                )?
                .l()?;
            if !activity.is_null() {
                let package = text_field(env, &activity, "packageName")?;
                visit(env, package, activity)?;
            }
            Ok::<(), Box<dyn std::error::Error>>(())
        })?;
    }
    Ok(())
}

fn app_info<'local>(env: &mut JNIEnv<'local>, activity: &JObject<'_>) -> Result<JObject<'local>> {
    Ok(env
        .get_field(
            activity,
            "applicationInfo",
            "Landroid/content/pm/ApplicationInfo;",
        )?
        .l()?)
}

fn revision(env: &mut JNIEnv<'_>, android: &JObject<'_>, info: &JObject<'_>) -> Result<String> {
    // Resource changes on split APKs also invalidate the cached label and tile.
    let mut result = String::new();
    let base = JString::from(
        env.get_field(info, "publicSourceDir", "Ljava/lang/String;")?
            .l()?,
    );
    let splits = JObjectArray::from(
        env.get_field(info, "splitPublicSourceDirs", "[Ljava/lang/String;")?
            .l()?,
    );
    let mut append = |env: &mut JNIEnv<'_>, path: &JString<'_>| -> Result<()> {
        let name = string(env, path)?;
        let stamp = env
            .call_method(
                android,
                "lastModified",
                "(Ljava/lang/String;)J",
                &[JValue::Object(path)],
            )?
            .j()?;
        write!(&mut result, "{name}@{stamp}|")?;
        Ok(())
    };
    append(env, &base)?;
    if !splits.is_null() {
        for i in 0..env.get_array_length(&splits)? {
            let path = env.get_object_array_element(&splits, i)?;
            let path = env.auto_local(path);
            append(env, <&JString>::from(path.as_ref()))?;
        }
    }
    Ok(result)
}

pub fn load(
    env: &mut JNIEnv<'_>,
    android: &JObject<'_>,
    resources: &str,
    refresh: bool,
) -> Result<Vec<App>> {
    let own = text_method(env, android, "getPackageName")?;
    let previous = serde_json::from_str::<Index>(&platform::read_atomic(env, android, INDEX)?)
        .ok()
        .filter(|index| index.resources == resources)
        .unwrap_or_default();
    let rows: HashMap<_, _> = previous
        .apps
        .iter()
        .enumerate()
        .map(|(i, row)| (row.package.as_str(), (i, row)))
        .collect();

    let mut info = HashMap::new();
    each_activity(env, android, INFO, |env, package, activity| {
        if let std::collections::hash_map::Entry::Vacant(entry) = info.entry(package) {
            entry.insert(env.new_global_ref(activity)?);
        }
        Ok(())
    })?;

    let mut changed = refresh;
    let mut found = HashSet::new();
    let mut apps = Vec::new();
    for category in [LAUNCHER, LEANBACK] {
        each_activity(env, android, category, |env, package, activity| {
            if package == own || !found.insert(package.clone()) {
                return Ok(());
            }
            let mut app = app_info(env, &activity)?;
            let revision = revision(env, android, &app)?;
            let cached = rows
                .get(package.as_str())
                .map(|(_, row)| *row)
                .filter(|row| !refresh && row.revision == revision);
            let label = match cached {
                Some(row) => row.label.clone(),
                None => platform::label(env, android, &app)?.unwrap_or_else(|| package.clone()),
            };
            let (front, category) = if let Some(front) = info.get(&package) {
                app = app_info(env, front.as_obj())?;
                (front.as_obj(), INFO)
            } else {
                (&activity, category)
            };
            let system = env.get_field(&app, "flags", "I")?.i()? & 1 != 0;
            changed |= cached.is_none_or(|row| row.system != system);
            let activity = text_field(env, front, "name")?;
            let row = Row {
                package,
                revision,
                label,
                system,
            };
            apps.push(App {
                row,
                activity,
                category,
                info: env.new_global_ref(app)?,
            });
            Ok(())
        })?;
    }

    if !changed && apps.len() == previous.apps.len() && rows.len() == apps.len() {
        apps.sort_by_key(|app| rows[app.row.package.as_str()].0);
        return Ok(apps);
    }

    let mut ordered = Vec::with_capacity(apps.len());
    for app in apps {
        let key =
            env.with_local_frame(4, |env| platform::lower_key(env, android, &app.row.label))?;
        ordered.push(((app.row.system, key), app));
    }
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    let apps: Vec<_> = ordered.into_iter().map(|(_, app)| app).collect();
    let index = Index {
        resources: resources.to_owned(),
        apps: apps.iter().map(|app| app.row.clone()).collect(),
    };
    platform::write_atomic(env, android, INDEX, &serde_json::to_string(&index)?)?;
    Ok(apps)
}
