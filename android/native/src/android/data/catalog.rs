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
const ACTIVITY_FRAME_CAPACITY: i32 = 24;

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
        env.with_local_frame(ACTIVITY_FRAME_CAPACITY, |env| {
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

    let mut info_activities = HashMap::new();
    let mut info_order = Vec::new();
    each_activity(env, android, INFO, |env, package, activity| {
        if package != own
            && let std::collections::hash_map::Entry::Vacant(entry) = info_activities.entry(package)
        {
            let activity = env.new_global_ref(activity)?;
            info_order.push(entry.key().clone());
            entry.insert(activity);
        }
        Ok(())
    })?;

    let mut changed = refresh;
    let mut apps = Vec::new();
    let mut add_app =
        |env: &mut JNIEnv<'_>, package: String, activity: &JObject<'_>, category: &'static str| {
            let scanned_info = app_info(env, activity)?;
            let revision = revision(env, android, &scanned_info)?;
            let cached = rows
                .get(package.as_str())
                .map(|(_, row)| *row)
                .filter(|row| !refresh && row.revision == revision);
            let label = match cached {
                Some(row) => row.label.clone(),
                None => {
                    platform::label(env, android, &scanned_info)?.unwrap_or_else(|| package.clone())
                }
            };
            let (launch_activity, launch_category, launch_info) = if category != INFO
                && let Some(front) = info_activities.get(&package)
            {
                let front = front.as_obj();
                (front, INFO, app_info(env, front)?)
            } else {
                (activity, category, scanned_info)
            };
            let system = env.get_field(&launch_info, "flags", "I")?.i()? & 1 != 0;
            changed |= cached.is_none_or(|row| row.system != system);
            let activity = text_field(env, launch_activity, "name")?;
            let row = Row {
                package,
                revision,
                label,
                system,
            };
            apps.push(App {
                row,
                activity,
                category: launch_category,
                info: env.new_global_ref(launch_info)?,
            });
            Ok::<(), Box<dyn std::error::Error>>(())
        };

    let mut found = HashSet::new();
    for category in [LAUNCHER, LEANBACK] {
        each_activity(env, android, category, |env, package, activity| {
            if package == own || !found.insert(package.clone()) {
                return Ok(());
            }
            add_app(env, package, &activity, category)
        })?;
    }
    for package in info_order {
        if found.contains(&package) {
            continue;
        }
        let activity = info_activities[&package].as_obj();
        env.with_local_frame(ACTIVITY_FRAME_CAPACITY, |env| {
            add_app(env, package, activity, INFO)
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
