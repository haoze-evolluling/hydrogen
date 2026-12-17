use super::super::{Result, call, string, string_at, text_field};
use super::{
    gpu,
    grid::{GridItem, upload_cover},
    panels::{OptionRow, SettingsData},
    tile::{Attached, Tile, TileKind},
    with_scene,
};
use crate::geometry::Rect;
use jni::JNIEnv;
use jni::objects::{JBooleanArray, JObject, JObjectArray, JString};
use jni::sys::{jboolean, jfloat, jint};

fn read_tile(env: &mut JNIEnv<'_>, entry: &JObject<'_>) -> Result<Tile> {
    let kind = match env.get_field(entry, "kind", "I")?.i()? {
        0 => TileKind::Library,
        1 => TileKind::Settings,
        _ => TileKind::App,
    };
    let label = text_field(env, entry, "label")?;
    let initials = text_field(env, entry, "initials")?;
    Ok(Tile::new(kind, label, initials, 0, 0, Rect::default()))
}

fn dock_tile(env: &mut JNIEnv<'_>, entry: &JObject<'_>) -> Result<Option<Tile>> {
    let mut tile = read_tile(env, entry)?;
    let cover = text_field(env, entry, "coverPath")?;
    tile.back = upload_cover(env, &cover)?;
    if tile.back == 0 {
        let art = text_field(env, entry, "tilePath")?;
        match tile.attach_art(env, &art) {
            Attached::Yes | Attached::Missing => {}
            Attached::Retry => {
                tile.release();
                return Ok(None);
            }
        }
    }
    Ok(Some(tile))
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_dock(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    entries: JObjectArray<'_>,
) -> jboolean {
    call(&mut env, 0, |env| {
        let count = env.get_array_length(&entries)?;
        let mut tiles = Vec::with_capacity(count as usize);
        for i in 0..count {
            let result = env.with_local_frame(20, |env| {
                let entry = env.get_object_array_element(&entries, i)?;
                dock_tile(env, &entry)
            });
            match result {
                Ok(Some(tile)) => tiles.push(tile),
                result => {
                    for tile in &mut tiles {
                        tile.release();
                    }
                    return result.map(|_| 0);
                }
            }
        }
        with_scene(|scene| scene.set_tiles(tiles));
        Ok(1)
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_grid(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    entries: JObjectArray<'_>,
    picker: jboolean,
    loaded: jboolean,
) -> jboolean {
    call(&mut env, 0, |env| {
        let count = env.get_array_length(&entries)?;
        let mut items = Vec::with_capacity(count as usize);
        for i in 0..count {
            items.push(env.with_local_frame(20, |env| -> Result<GridItem> {
                let entry = env.get_object_array_element(&entries, i)?;
                Ok(GridItem::new(
                    read_tile(env, &entry)?,
                    text_field(env, &entry, "key")?,
                    text_field(env, &entry, "coverPath")?,
                    text_field(env, &entry, "tilePath")?,
                ))
            })?);
        }
        with_scene(|scene| {
            let grid = if picker != 0 {
                &mut scene.picker_grid
            } else {
                &mut scene.library_grid
            };
            grid.replace(items);
            grid.loaded = loaded != 0;
            scene.dirty = true;
        });
        Ok(1)
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_settings(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    strings: JObjectArray<'_>,
    stage: jint,
    progress: jfloat,
) {
    call(&mut env, (), |env| {
        let count = env.get_array_length(&strings)?;
        let mut read = |i| {
            if i < count {
                string_at(env, &strings, i)
            } else {
                Ok(String::new())
            }
        };
        let data = SettingsData {
            version: read(0)?,
            subtitles: [
                read(1)?,
                read(2)?,
                read(3)?,
                read(4)?,
                read(5)?,
                read(9)?,
                read(10)?,
                read(11)?,
            ],
            detail: read(6)?,
            message: read(7)?,
            note: read(8)?,
            stage,
            progress,
        };
        with_scene(|scene| {
            scene.quick.data = data;
            scene.dirty = true;
        });
        Ok(())
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_options(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    title: JString<'_>,
    labels: JObjectArray<'_>,
    details: JObjectArray<'_>,
    enabled: JBooleanArray<'_>,
    library: jboolean,
    wallpaper_preview: jboolean,
    cover: JObject<'_>,
    settings_depth: jint,
    landing: jint,
    replace: jboolean,
) {
    call(&mut env, (), |env| {
        let title = string(env, &title)?;
        let count = env.get_array_length(&labels)?;
        let mut flags = vec![0; count as usize];
        env.get_boolean_array_region(&enabled, 0, &mut flags)?;
        let mut rows = Vec::with_capacity(count as usize);
        for (i, flag) in flags.into_iter().enumerate() {
            rows.push(OptionRow {
                label: string_at(env, &labels, i as i32)?,
                detail: string_at(env, &details, i as i32)?,
                enabled: flag != 0,
            });
        }
        let mut panel = super::panels::OptionsPanel::default();
        panel.title = title;
        panel.library = library != 0;
        panel.wallpaper_preview = wallpaper_preview != 0;
        panel.settings_depth = settings_depth.max(0) as usize;
        panel.rows = rows;
        panel.cover = gpu::upload_bitmap(env, &cover);
        with_scene(|scene| {
            scene.load_options(panel, landing, replace != 0);
        });
        Ok(())
    });
}
