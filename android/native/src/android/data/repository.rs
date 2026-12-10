use super::{
    Result, cache,
    canvas::{Canvas, Tile},
    catalog, painter, platform, string, text_method,
};
use jni::JNIEnv;
use jni::objects::{GlobalRef, JObject, JObjectArray, JString};
use std::path::{Path, PathBuf};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
use std::thread;

const ITEM: &str = "com/hydrogen/launcher/data/AppItem";

static REPOSITORY_LOAD: Mutex<()> = Mutex::new(());

fn interrupted(env: &mut JNIEnv<'_>, caller: &JObject<'_>) -> Result<bool> {
    Ok(env.call_method(caller, "isInterrupted", "()Z", &[])?.z()?)
}

struct ArtJob<'a> {
    android: GlobalRef,
    caller: GlobalRef,
    graphics: GlobalRef,
    apps: &'a [catalog::App],
    directory: &'a Path,
    resources: &'a str,
    width: i32,
    next: AtomicUsize,
}

struct Entry {
    index: usize,
    tile: Arc<Tile>,
    created: Option<PathBuf>,
}

impl ArtJob<'_> {
    fn work(&self, env: &mut JNIEnv<'_>) -> Result<Vec<Entry>> {
        let mut results = Vec::new();
        while !interrupted(env, self.caller.as_obj())? {
            let index = self.next.fetch_add(1, Ordering::Relaxed);
            let Some(app) = self.apps.get(index) else {
                break;
            };
            let entry = env.with_local_frame(96, |env| -> Result<Option<Entry>> {
                let path = cache::path(
                    self.directory,
                    &app.row.package,
                    &app.row.revision,
                    self.width,
                    self.resources,
                );
                if let Some(tile) = cache::lookup(&mut Canvas::new(env, &self.graphics), &path) {
                    return Ok(Some(Entry {
                        index,
                        tile,
                        created: None,
                    }));
                }
                let art = painter::build(
                    env,
                    self.android.as_obj(),
                    &self.graphics,
                    app.info.as_obj(),
                    &app.row.package,
                    self.width,
                )?;
                Ok(art.map(|tile| {
                    let tile = Arc::new(tile);
                    cache::remember(path.clone(), tile.clone());
                    Entry {
                        index,
                        tile,
                        created: Some(path),
                    }
                }))
            });
            match entry {
                Ok(Some(entry)) => results.push(entry),
                Ok(None) => {}
                Err(_) => {
                    let _ = env.exception_clear();
                }
            }
        }
        Ok(results)
    }
}

fn load_art(
    env: &mut JNIEnv<'_>,
    android: &JObject<'_>,
    caller: &JObject<'_>,
    apps: &[catalog::App],
    width: i32,
    resources: &str,
) -> Result<Vec<Option<Arc<Tile>>>> {
    let mut artwork = vec![None; apps.len()];
    if apps.is_empty() {
        return Ok(artwork);
    }
    let directory = PathBuf::from(text_method(env, android, "getCachePath")?).join("tileart");
    let vm = env.get_java_vm()?;
    let job = ArtJob {
        android: env.new_global_ref(android)?,
        caller: env.new_global_ref(caller)?,
        graphics: Canvas::binding(env)?,
        apps,
        directory: &directory,
        resources,
        width,
        next: AtomicUsize::new(0),
    };

    let results = thread::scope(|scope| -> Result<Vec<Entry>> {
        let mut workers = Vec::new();
        for _ in 0..2.min(apps.len() - 1) {
            if let Ok(worker) = thread::Builder::new()
                .name("hydrogen-tile".into())
                .spawn_scoped(scope, || {
                    let Ok(mut worker) = vm.attach_current_thread() else {
                        return Vec::new();
                    };
                    match job.work(&mut worker) {
                        Ok(entries) => entries,
                        Err(_) => {
                            let _ = worker.exception_clear();
                            Vec::new()
                        }
                    }
                })
            {
                workers.push(worker);
            }
        }
        let caller_entries = job.work(env);
        let mut worker_entries = Vec::new();
        for worker in workers {
            if let Ok(entries) = worker.join() {
                worker_entries.extend(entries);
            }
        }
        worker_entries.extend(caller_entries?);
        Ok(worker_entries)
    })?;

    let mut writes = Vec::new();
    for entry in results {
        if let Some(path) = entry.created {
            writes.push((path, entry.tile.clone()));
        }
        artwork[entry.index] = Some(entry.tile);
    }
    cache::persist(env, directory, writes)?;
    Ok(artwork)
}

pub fn load<'local>(
    env: &mut JNIEnv<'local>,
    android: &JObject<'_>,
    width: i32,
    resources: JString<'_>,
    refresh: bool,
    caller: &JObject<'_>,
) -> Result<JObjectArray<'local>> {
    let _scan = REPOSITORY_LOAD.lock().unwrap_or_else(|e| e.into_inner());
    if interrupted(env, caller)? {
        return Ok(env.new_object_array(0, ITEM, JObject::null())?);
    }
    let resources = string(env, &resources)?;
    let apps = catalog::load(env, android, &resources, refresh)?;
    let tiles = load_art(env, android, caller, &apps, width, &resources)?;
    if interrupted(env, caller)? {
        return Ok(env.new_object_array(0, ITEM, JObject::null())?);
    }

    let items = env.new_object_array(apps.len().try_into()?, ITEM, JObject::null())?;
    for (i, (app, tile)) in apps.into_iter().zip(tiles).enumerate() {
        env.with_local_frame(16, |env| -> Result<()> {
            let label = env.new_string(&app.row.label)?;
            let pkg = env.new_string(&app.row.package)?;
            let intent = platform::launch_intent(env, android, &app.row.package, &app.activity, app.category)?;
            let art = match tile {
                Some(art) => art.java(env)?,
                None => JObject::null(),
            };
            let item = env.new_object(ITEM,
                "(Ljava/lang/String;Ljava/lang/String;Landroid/content/Intent;Lcom/hydrogen/launcher/data/TileArt;)V",
                &[(&label).into(), (&pkg).into(), (&intent).into(), (&art).into()])?;
            env.set_object_array_element(&items, i as i32, item)?;
            Ok(())
        })?;
    }
    Ok(items)
}
