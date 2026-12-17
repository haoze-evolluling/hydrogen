mod anim;
mod artwork;
mod batch;
mod chrome;
mod glass;
mod gpu;
mod grid;
mod home;
mod icons;
mod panels;
mod scene;
mod text;
mod tile;

use super::{Result, bitmap, call, string};
use crate::desktop::BlurMode;
use crate::geometry::Size;
use chrome::ClockText;
use home::Page;
use jni::JNIEnv;
use jni::objects::{JObject, JString};
#[cfg(debug_assertions)]
use jni::sys::jbyteArray;
use jni::sys::{jboolean, jfloat, jint, jlong, jobjectArray};
use scene::Scene;
use std::cell::RefCell;
use std::ptr::null_mut;
use text::{TextCache, TextMode, TextPainter};

// The renderer state belongs to a single dedicated render thread.
thread_local! {
    static RENDER: RefCell<(Scene, TextCache)> = RefCell::new((Scene::default(), TextCache::default()));
}

fn with_render<T>(work: impl FnOnce(&mut Scene, &mut TextCache) -> T) -> T {
    RENDER.with_borrow_mut(|(scene, cache)| work(scene, cache))
}

fn with_scene<T>(work: impl FnOnce(&mut Scene) -> T) -> T {
    with_render(|scene, _| work(scene))
}

#[cfg(debug_assertions)]
#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_surfaceCreated(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    wallpaper: JObject<'_>,
    sdk: jint,
) -> jboolean {
    call(&mut env, 0, |env| {
        Ok(bitmap::with_rgba(env, &wallpaper, |w, h, stride, rgba| {
            with_render(|scene, text| {
                // The previous cache belongs to the old GPU context.
                *text = TextCache::default();
                scene.init(
                    Size {
                        width: w as i32,
                        height: h as i32,
                    },
                    stride,
                    rgba,
                    sdk,
                )
            })
        })
        .unwrap_or(false)
        .into())
    })
}

/// Production surface path: a Java `Surface` becomes the wgpu swap chain.
#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_surfaceCreatedSurface<'local>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
    surface: JObject<'local>,
    width: jint,
    height: jint,
    sdk: jint,
) -> jboolean {
    call(&mut env, 0, |env| {
        if !gpu::install_surface(env, &surface, width, height, sdk) {
            return Ok(0);
        }
        Ok(with_render(|scene, text| {
            *text = TextCache::default();
            scene.reset_context(width, height)
        }) as jboolean)
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_surfaceChanged(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    width: jint,
    height: jint,
) -> jboolean {
    call(&mut env, 0, |_| Ok(gpu::resize(width, height) as jboolean))
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_surfaceDestroyed(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
) {
    call(&mut env, (), |_| {
        gpu::shutdown();
        Ok(())
    });
}

/// Off-screen wgpu test entry: installs an off-screen runtime (no Surface).
#[cfg(debug_assertions)]
#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_createOffscreen(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    width: jint,
    height: jint,
    sdk: jint,
) -> jboolean {
    call(&mut env, 0, |_| {
        Ok(gpu::install_offscreen(width, height, sdk) as jboolean)
    })
}

/// Test-only: drop input state left by the previous instrumented test so each
/// off-screen scene sequence starts from the same state as a fresh process.
#[cfg(debug_assertions)]
#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_resetSceneState<'local>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
) {
    call(&mut env, (), |_| {
        with_render(|scene, text| {
            *scene = Scene::default();
            *text = TextCache::default();
        });
        Ok(())
    });
}

/// Read back the off-screen target, top-left origin, same coordinate
/// convention as the rest of the renderer (RGBA8, no padding).
#[cfg(debug_assertions)]
#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_readPixels(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    x: jint,
    y: jint,
    width: jint,
    height: jint,
) -> jbyteArray {
    call(
        &mut env,
        std::ptr::null_mut(),
        |env| match gpu::read_offscreen_pixels(x, y, width, height) {
            Some(bytes) => Ok(env.byte_array_from_slice(&bytes)?.into_raw()),
            None => Ok(std::ptr::null_mut()),
        },
    )
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_wallpaper(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    wallpaper: JObject<'_>,
    crossfade: jboolean,
) -> jboolean {
    call(&mut env, 0, |env| {
        Ok(bitmap::with_rgba(env, &wallpaper, |w, h, stride, rgba| {
            with_scene(|scene| {
                scene.wallpaper(
                    Size {
                        width: w as i32,
                        height: h as i32,
                    },
                    stride,
                    rgba,
                    crossfade != 0,
                )
            })
        })
        .unwrap_or(false)
        .into())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_ambient(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    seconds: jint,
    dark: jboolean,
) {
    call(&mut env, (), |_| {
        with_scene(|scene| scene.ambient(seconds, dark != 0));
        Ok(())
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_frame<'local>(
    mut env: JNIEnv<'local>,
    _: JObject<'local>,
    rasterizer: JObject<'local>,
    width: jint,
    height: jint,
    density: jfloat,
    blur_mode: jint,
    hint: jboolean,
    now: jlong,
) -> jint {
    gpu::install_panic_hook();
    call(&mut env, -1, |env| {
        Ok(with_render(|scene, cache| {
            let action = scene.tick(now);
            let mut text = TextPainter {
                env,
                rasterizer: &rasterizer,
                cache,
                ui_scale: 1.0,
                max_width: width,
                mode: TextMode::Default,
            };
            let outcome = scene.frame(
                &mut text,
                Size { width, height },
                density,
                BlurMode::try_from(blur_mode).unwrap_or(BlurMode::Approximate),
                hint != 0,
                now,
            );
            if outcome.is_fatal() {
                -1
            } else {
                scene.frame_reply(action)
            }
        }))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_currentPage(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
) -> jint {
    call(&mut env, 0, |_| {
        Ok(with_scene(|scene| scene.home.page as jint))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_layoutVersion(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
) -> jint {
    call(&mut env, 0, |_| {
        Ok(with_scene(|scene| scene.layout_version))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_accessibilityNodes(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
) -> jobjectArray {
    call(&mut env, null_mut(), |env| {
        let nodes = with_scene(|scene| scene.nodes());
        let class = env.find_class("com/hydrogen/launcher/render/HomeNode")?;
        let result = env.new_object_array(nodes.len().try_into()?, &class, JObject::null())?;
        for (i, node) in nodes.into_iter().enumerate() {
            env.with_local_frame(8, |env| -> Result<()> {
                let label = env.new_string(node.label)?;
                let r = node.bounds;
                let item = env.new_object(
                    &class,
                    "(ILjava/lang/String;IIIIZZZ)V",
                    &[
                        node.id.into(),
                        (&label).into(),
                        (r.x as jint).into(),
                        (r.y as jint).into(),
                        (r.right() as jint).into(),
                        (r.bottom() as jint).into(),
                        node.clickable.into(),
                        node.editable.into(),
                        node.selected.into(),
                    ],
                )?;
                env.set_object_array_element(&result, i as jint, item)?;
                Ok(())
            })?;
        }
        Ok(result.into_raw())
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_click(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    x: jfloat,
    y: jfloat,
    held: jboolean,
    now: jlong,
) -> jint {
    call(&mut env, 0, |_| {
        Ok(with_scene(|scene| {
            let action = scene.click(x, y, held != 0, now);
            scene.reply(action)
        }))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_key(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    code: jint,
    action: jint,
    now: jlong,
) -> jint {
    call(&mut env, 0, |_| {
        Ok(with_scene(|scene| {
            let action = scene.key(code, action, now);
            scene.reply(action)
        }))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_touch(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    action: jint,
    x: jfloat,
    y: jfloat,
    now: jlong,
) -> jint {
    call(&mut env, 0, |_| {
        Ok(with_scene(|scene| {
            let action = scene.touch(action, x, y, now);
            scene.reply(action)
        }))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_page(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    page: jint,
    landing: jint,
    now: jlong,
) {
    call(&mut env, (), |_| {
        if let Some(page) = Page::from_index(page) {
            with_scene(|scene| scene.set_page(page, landing, now));
        }
        Ok(())
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_reset(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    now: jlong,
) -> jint {
    call(&mut env, 0, |_| {
        Ok(with_scene(|scene| {
            let action = scene.reset(now);
            scene.reply(action)
        }))
    })
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_resume(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    now: jlong,
) {
    call(&mut env, (), |_| {
        with_scene(|scene| scene.resume(now));
        Ok(())
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_changedText(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    rtl: jboolean,
) {
    call(&mut env, (), |_| {
        with_render(|scene, text| {
            scene.changed_text(rtl != 0);
            text.clear();
        });
        Ok(())
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_com_hydrogen_launcher_render_NativeBridge_clock(
    mut env: JNIEnv<'_>,
    _: JObject<'_>,
    hour: jint,
    period: JString<'_>,
    time: JString<'_>,
    date: JString<'_>,
    top: JString<'_>,
) {
    call(&mut env, (), |env| {
        let clock = ClockText {
            hour,
            period: string(env, &period)?,
            time: string(env, &time)?,
            date: string(env, &date)?,
            top: string(env, &top)?,
        };
        with_scene(|scene| {
            scene.clock = clock;
            scene.dirty = true;
        });
        Ok(())
    });
}
