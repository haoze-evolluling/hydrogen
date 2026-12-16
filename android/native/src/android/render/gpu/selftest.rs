//! Instrumented test entry points for the Phase 1 GPU infrastructure.
//! These run the real wgpu device on the MuMu emulator and return a compact
//! `RESULT=OK|FAIL` report that the Kotlin tests assert on.

use super::context::GpuContext;
use super::error::GpuErrorKind;
use super::frame::Frame;
use super::pipeline::BatchPipeline;
use super::shader;
use super::texture::TextureStore;
use super::uniform::{BatchUniform, UniformArena};
use crate::geometry::{Point, Rect, Size};
use jni::JNIEnv;
use jni::objects::JObject;

struct Checks {
    failures: Vec<String>,
    notes: Vec<String>,
}

impl Checks {
    fn new() -> Self {
        Self {
            failures: Vec::new(),
            notes: Vec::new(),
        }
    }

    fn that(&mut self, condition: bool, what: impl Into<String>) {
        if !condition {
            self.failures.push(what.into());
        }
    }

    fn note(&mut self, what: impl Into<String>) {
        self.notes.push(what.into());
    }

    fn finish(self) -> String {
        if self.failures.is_empty() {
            format!("RESULT=OK\n{}", self.notes.join(" | "))
        } else {
            format!(
                "RESULT=FAIL\n{}\nnotes: {}",
                self.failures.join(" | "),
                self.notes.join(" | ")
            )
        }
    }
}

/// Off-screen-only context checks: invalid sizes, full-limit device creation
/// and 50 create/destroy cycles.
pub fn context_self_test() -> String {
    let mut c = Checks::new();
    let invalid_zero = GpuContext::offscreen(0, 64);
    c.that(
        invalid_zero
            .as_ref()
            .is_err_and(|e| e.kind() == GpuErrorKind::InvalidSize),
        "offscreen(0,64) must fail with InvalidSize",
    );
    let invalid_neg = GpuContext::offscreen(64, -1);
    c.that(invalid_neg.is_err(), "offscreen(64,-1) must fail");

    match GpuContext::offscreen(64, 32) {
        Ok(ctx) => {
            c.that(
                ctx.size()
                    == Size {
                        width: 64,
                        height: 32,
                    },
                "offscreen size",
            );
            c.that(
                ctx.limits().max_texture_dimension_2d > 2048,
                "device limits must come from adapter.limits(), not downlevel_defaults",
            );
            c.note(format!(
                "adapter={:?} backend={:?} max_texture_dimension_2d={}",
                ctx.adapter_info().name,
                ctx.adapter_info().backend,
                ctx.max_texture_dimension_2d()
            ));
        }
        Err(e) => c.failures.push(format!("offscreen context failed: {e}")),
    }

    let mut created = 0usize;
    let mut failure = String::new();
    for i in 0..50 {
        match GpuContext::offscreen(32, 32) {
            Ok(ctx) => {
                if ctx.size()
                    == (Size {
                        width: 32,
                        height: 32,
                    })
                {
                    created += 1;
                }
            }
            Err(e) => {
                failure = format!("cycle {i}: {e}");
                break;
            }
        }
    }
    c.that(
        created == 50,
        format!("50 offscreen context cycles: created={created} {failure}"),
    );
    c.note("contextCycles=50");
    c.finish()
}

/// Surface-backed GpuContext checks: from_surface, config format, resize and
/// 50 create/destroy cycles plus invalid-size handling.
pub fn context_lifecycle(
    env: &JNIEnv<'_>,
    surface: &JObject<'_>,
    width: i32,
    height: i32,
) -> String {
    let mut c = Checks::new();
    let zero = GpuContext::from_surface(env, surface, 0, height);
    c.that(
        zero.as_ref()
            .is_err_and(|e| e.kind() == GpuErrorKind::InvalidSize),
        "from_surface width 0 must return InvalidSize",
    );

    match GpuContext::from_surface(env, surface, width, height) {
        Ok(mut ctx) => {
            c.that(ctx.size() == Size { width, height }, "initial size");
            match ctx.surface_config() {
                Some(config) => {
                    c.that(config.width == width as u32, "config width");
                    c.that(config.height == height as u32, "config height");
                    c.that(
                        !format!("{:?}", config.format).contains("Srgb"),
                        "non-sRGB surface format",
                    );
                    c.note(format!("format={:?}", config.format));
                }
                None => c.failures.push("surface_config missing".into()),
            }
            let nw = (width / 2).max(1);
            let nh = (height / 2).max(1);
            c.that(ctx.resize(nw, nh).is_ok(), "resize ok");
            c.that(
                ctx.surface_config()
                    .is_some_and(|cfg| cfg.width == nw as u32 && cfg.height == nh as u32),
                "resize updates SurfaceConfiguration",
            );
            c.that(
                ctx.size()
                    == (Size {
                        width: nw,
                        height: nh,
                    }),
                "resize updates size",
            );
            c.that(ctx.resize(width, height).is_ok(), "resize back ok");
            match ctx.acquire_frame() {
                Ok(texture) => {
                    ctx.queue().present(texture);
                    let _ = ctx.device().poll(wgpu::PollType::wait_indefinitely());
                    c.note("acquireFrame=ok");
                }
                Err(e) => c.failures.push(format!("acquire_frame: {e}")),
            }
            c.that(!ctx.is_device_lost(), "device not lost after lifecycle");
            c.that(
                super::error::GpuError::surface_outdated("test").is_retryable(),
                "Outdated must be retryable",
            );
            c.that(
                super::error::GpuError::surface_lost("test").needs_surface_recreate(),
                "Lost must request a surface recreate",
            );
            c.note(format!("limits={}", ctx.max_texture_dimension_2d()));
        }
        Err(e) => c.failures.push(format!("from_surface failed: {e}")),
    }

    let mut created = 0usize;
    let mut first_failure = None;
    for i in 0..50 {
        match GpuContext::from_surface(env, surface, width, height) {
            Ok(ctx) => {
                created += 1;
                drop(ctx);
            }
            Err(e) => {
                first_failure = Some(format!("cycle {i}: {e}"));
                break;
            }
        }
    }
    c.that(
        created == 50,
        format!(
            "50 surface context cycles: created={created} {:?}",
            first_failure
        ),
    );
    c.note("surfaceContextCycles=50");
    c.finish()
}

pub fn shader_self_test() -> String {
    let mut c = Checks::new();
    let ctx = match GpuContext::offscreen(8, 8) {
        Ok(ctx) => ctx,
        Err(e) => return format!("RESULT=FAIL\ncontext: {e}"),
    };
    let good_source = "@vertex fn vs() -> @builtin(position) vec4<f32> { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }\n@fragment fn fs() -> @location(0) vec4<f32> { return vec4<f32>(1.0, 0.5, 0.25, 1.0); }";
    let good = shader::create_module(ctx.device(), "selftest good shader", good_source);
    c.that(good.is_some(), "valid WGSL must create a ShaderModule");
    let bad = shader::create_module(
        ctx.device(),
        "selftest broken shader",
        "this is not wgsl {{{",
    );
    c.that(
        bad.is_none(),
        "broken WGSL must return None (with label, no panic)",
    );

    let consts = super::shader::wgsl_consts(&[("TEST_FLOAT", 0.5)], &[("TEST_COLOR", 0x336699)]);
    let with = super::shader::with_consts(&consts, good_source);
    c.that(
        shader::validate_wgsl(&with).is_ok(),
        "generated const text parses as WGSL",
    );
    let themed = shader::create_themed_module(
        ctx.device(),
        "selftest themed",
        good_source,
        &[("TEST_FLOAT", 0.5)],
        &[("TEST_COLOR", 0x336699)],
    );
    c.that(themed.is_some(), "themed module creates");
    c.that(
        std::mem::size_of::<BatchUniform>() == 64,
        "BatchUniform size 64",
    );
    c.that(
        std::mem::align_of::<BatchUniform>() == 16,
        "BatchUniform align 16",
    );
    c.that(
        std::mem::offset_of!(BatchUniform, clip_rect) == 32,
        "clip_rect offset 32",
    );
    c.note(format!("constantBytes={}", consts.len()));
    c.finish()
}

fn rgba_pixels(w: u32, h: u32) -> Vec<u8> {
    let mut pixels = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            pixels[i] = (x * 17 + y * 5) as u8;
            pixels[i + 1] = (y * 23 + 3) as u8;
            pixels[i + 2] = (x * 7 + y * 31) as u8;
            pixels[i + 3] = 255 - (x * 3 + y) as u8;
        }
    }
    pixels
}

pub fn texture_self_test() -> String {
    let mut c = Checks::new();
    let ctx = match GpuContext::offscreen(64, 64) {
        Ok(ctx) => ctx,
        Err(e) => return format!("RESULT=FAIL\ncontext: {e}"),
    };
    let mut store = TextureStore::new(&ctx);
    c.that(store.memory_bytes() == 0, "initial memory 0");
    c.that(
        store.max_texture_dimension_2d() == ctx.max_texture_dimension_2d(),
        "max dimension from adapter limits",
    );

    // 3x2 at stride 16 (width*4=12, padded to 256 for the copy).
    let mut padded = vec![0u8; 16 * 2];
    let values = [
        10u8, 20, 30, 255, 40, 50, 60, 200, 70, 80, 90, 128, 101, 102, 103, 104, 105, 106, 107,
        108, 109, 110, 111, 112,
    ];
    padded[..12].copy_from_slice(&values[..12]);
    padded[16..28].copy_from_slice(&values[12..24]);
    match store.create_rgba(
        Size {
            width: 3,
            height: 2,
        },
        16,
        &padded,
    ) {
        Ok(handle) => {
            let got = store.read_pixels(handle).unwrap_or_default();
            let expected: Vec<u8> = values.to_vec();
            c.that(
                got == expected,
                format!("3x2 stride16 roundtrip: got {} bytes", got.len()),
            );
            c.that(store.memory_bytes() == 3 * 2 * 4, "memory after 3x2 = 24");
            c.that(store.delete(&[handle]) == 1, "delete returns 1");
            c.that(store.memory_bytes() == 0, "memory after delete = 0");
            c.that(!store.contains(handle), "deleted handle no longer contains");
            c.that(
                store.read_pixels(handle).is_err(),
                "deleted handle cannot read",
            );
            c.that(store.delete(&[handle]) == 0, "delete twice is a no-op");
        }
        Err(e) => c.failures.push(format!("create_rgba 3x2: {e}")),
    }

    // 5x3 at a non-aligned natural stride.
    let pixels = rgba_pixels(5, 3);
    match store.create_rgba(
        Size {
            width: 5,
            height: 3,
        },
        20,
        &pixels,
    ) {
        Ok(handle) => {
            c.that(
                store.read_pixels(handle).ok() == Some(pixels.clone()),
                "5x3 roundtrip",
            );
            c.that(store.memory_bytes() == 5 * 3 * 4, "memory 5x3 = 60");
            store.delete(&[handle]);
        }
        Err(e) => c.failures.push(format!("create_rgba 5x3: {e}")),
    }

    // create_target as color attachment, then sample it from a second pass.
    let target = match store.create_target(Size {
        width: 8,
        height: 8,
    }) {
        Ok(handle) => handle,
        Err(e) => return format!("RESULT=FAIL\ncreate_target: {e}"),
    };
    let cleared = (|| -> Result<(), String> {
        let entry = store.entry(target).ok_or("target missing")?;
        let mut encoder = ctx.device().create_command_encoder(&Default::default());
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("selftest clear target"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &entry.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.25,
                            g: 0.5,
                            b: 0.75,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        }
        ctx.queue().submit(std::iter::once(encoder.finish()));
        let _ = ctx.device().poll(wgpu::PollType::wait_indefinitely());
        Ok(())
    })();
    if let Err(e) = cleared {
        c.failures.push(e);
    }

    let px = store.read_pixels(target).unwrap_or_default();
    c.that(px.len() == 8 * 8 * 4, "target readback length");
    c.that(
        (px[0] as i32 - 64).abs() <= 2
            && (px[1] as i32 - 128).abs() <= 2
            && (px[2] as i32 - 191).abs() <= 2,
        "target clear colour readable",
    );

    // Sample the target from a new pipeline in a later render pass.
    let dest = match store.create_target(Size {
        width: 8,
        height: 8,
    }) {
        Ok(h) => h,
        Err(e) => return format!("RESULT=FAIL\ndest: {e}"),
    };
    let blit_source = "\
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
struct VOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs(@builtin(vertex_index) i: u32) -> VOut {
    var p = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    var o: VOut;
    o.pos = vec4<f32>(p[i], 0.0, 1.0);
    o.uv = p[i] * vec2<f32>(0.5, -0.5) + vec2<f32>(0.5, 0.5);
    return o;
}
@fragment fn fs(in: VOut) -> @location(0) vec4<f32> {
    return textureSampleLevel(src, samp, in.uv, 0.0);
}";
    let blit = (|| -> Result<(), String> {
        let module = shader::create_module(ctx.device(), "selftest blit", blit_source)
            .ok_or("blit module failed")?;
        let layout = ctx
            .device()
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("selftest blit layout"),
                bind_group_layouts: &[Some(store.layout())],
                immediate_size: 0,
            });
        let pipeline = ctx
            .with_error_scope("selftest blit pipeline", || {
                ctx.device()
                    .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                        label: Some("selftest blit pipeline"),
                        layout: Some(&layout),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: None,
                        multisample: wgpu::MultisampleState::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some("fs"),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: super::texture::TEXTURE_FORMAT,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: None,
                    })
            })
            .ok_or("blit pipeline failed")?;
        let dest_entry = store.entry(dest).ok_or("dest missing")?;
        let source_entry = store.entry(target).ok_or("target missing")?;
        let mut encoder = ctx.device().create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("selftest blit pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dest_entry.view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &source_entry.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        ctx.queue().submit(std::iter::once(encoder.finish()));
        let _ = ctx.device().poll(wgpu::PollType::wait_indefinitely());
        Ok(())
    })();
    if let Err(e) = blit {
        c.failures.push(e);
    } else {
        let sampled = store.read_pixels(dest).unwrap_or_default();
        c.that(
            sampled.len() == dest_len(&store, dest),
            "sampled readback length",
        );
        c.that(
            sampled.len() >= 4
                && (sampled[0] as i32 - 64).abs() <= 3
                && (sampled[1] as i32 - 128).abs() <= 3,
            "target sampled in later pass",
        );
    }

    // Oversize rejection: exactly one over max_texture_dimension_2d.
    let too_wide = ctx.max_texture_dimension_2d() + 1;
    let before = store.memory_bytes();
    match store.create_rgba(
        Size {
            width: too_wide as i32,
            height: 1,
        },
        too_wide as usize * 4,
        &[],
    ) {
        Err(e) => c.that(
            e.kind() == GpuErrorKind::InvalidSize,
            "oversize error is InvalidSize",
        ),
        Ok(_) => c.failures.push("oversize texture was accepted".into()),
    }
    c.that(
        store.memory_bytes() == before,
        "oversize rejection leaves memory unchanged",
    );

    let before_delete = store.memory_bytes();
    let removed = store.delete(&[target, dest]);
    c.that(
        removed == 2 && before_delete - store.memory_bytes() == 8 * 8 * 4 * 2,
        "delete target memory exact",
    );
    c.that(
        store.memory_bytes() == 0,
        "store memory back to zero at end",
    );
    c.note("3x2stride16=ok 5x3=ok targetSample=ok oversizeRejected=ok deleteReuse=ok");
    c.note(format!("memoryFinal={}", store.memory_bytes()));
    c.finish()
}

fn dest_len(store: &TextureStore, handle: u32) -> usize {
    store.entry(handle).map(|e| e.bytes).unwrap_or(0)
}

// ---- Batch parity: a deterministic composition using the real CPU builder ----

const PARITY_W: i32 = 240;
const PARITY_H: i32 = 160;

fn parity_texture(kind: u8) -> (Size, Vec<u8>) {
    let size = Size {
        width: 8,
        height: 8,
    };
    let mut data = vec![0u8; 8 * 8 * 4];
    for y in 0..8u32 {
        for x in 0..8u32 {
            let i = ((y * 8 + x) * 4) as usize;
            let (r, g, b, a) = match kind {
                0 => {
                    if (x + y) % 2 == 0 {
                        (230, 40, 40, 255)
                    } else {
                        (30, 160, 230, 255)
                    }
                }
                1 => ((x * 32) as u8, (y * 32) as u8, 200, 230),
                _ => (
                    10,
                    (x * 31) as u8,
                    (y * 31) as u8,
                    if x == 0 { 128 } else { 255 },
                ),
            };
            data[i] = r;
            data[i + 1] = g;
            data[i + 2] = b;
            data[i + 3] = a;
        }
    }
    (size, data)
}

fn add_parity_main(
    b: &mut crate::android::render::batch::Batch,
    tex_a: u32,
    tex_b: u32,
    tex_c: u32,
) {
    use crate::android::render::batch::Color;
    // Vertical gradient covers the whole frame first.
    b.gradient(
        Rect::new(0.0, 0.0, PARITY_W as f32, PARITY_H as f32),
        true,
        &[
            (0.0, Color::rgb(0x203050, 1.0)),
            (0.55, Color::rgb(0x806040, 0.8)),
            (1.0, Color::rgb(0xd0a040, 0.35)),
        ],
    );
    // Horizontal gradient with three stops.
    b.gradient(
        Rect::new(10.0, 110.0, 100.0, 30.0),
        false,
        &[
            (0.0, Color::rgb(0xff0000, 0.8)),
            (0.5, Color::rgb(0x00ff00, 0.4)),
            (1.0, Color::rgb(0x0000ff, 0.9)),
        ],
    );
    // Rounded shape plus a band around its outline.
    let rounded = Rect::new(24.0, 20.0, 90.0, 70.0);
    let outline = crate::geometry::smooth_rect(rounded, 16.0, 0.0);
    b.shape(rounded, &outline, Color::rgb(0xffeecc, 0.9), 0);
    b.band(
        &outline,
        Point::new(1.0, 2.0),
        [0.0, 6.0],
        |p| Color::rgb(0x3366ff, 0.4 + 0.4 * (p.x / PARITY_W as f32)),
        [1.0, 0.0],
    );
    // Texture with a UV crop.
    b.rect_uv(
        Rect::new(130.0, 20.0, 64.0, 64.0),
        Color::texture(1.0),
        tex_c,
        Rect::new(0.25, 0.125, 0.5, 0.5),
    );
    // Three alternating textures: exercises run splitting and re-binding.
    b.rect(
        Rect::new(130.0, 90.0, 30.0, 30.0),
        Color::texture(0.8),
        tex_a,
    );
    b.rect(
        Rect::new(165.0, 90.0, 30.0, 30.0),
        Color::texture(1.0),
        tex_b,
    );
    b.rect(
        Rect::new(200.0, 90.0, 30.0, 30.0),
        Color::texture(0.7),
        tex_a,
    );
    b.fill(
        Rect::new(20.0, 120.0, 50.0, 25.0),
        Color::rgb(0x00ffaa, 0.5),
    );
}

fn build_parity_main(tex_a: u32, tex_b: u32, tex_c: u32) -> crate::android::render::batch::Batch {
    let mut b = crate::android::render::batch::Batch::default();
    add_parity_main(&mut b, tex_a, tex_b, tex_c);
    b
}

fn add_parity_clip(b: &mut crate::android::render::batch::Batch, tex_a: u32) {
    use crate::android::render::batch::Color;
    b.fill(
        Rect::new(34.0, 62.0, 130.0, 78.0),
        Color::rgb(0xaa22cc, 0.85),
    );
    b.rect_uv(
        Rect::new(40.0, 70.0, 110.0, 60.0),
        Color::texture(0.7),
        tex_a,
        Rect::new(0.0, 0.0, 1.0, 1.0),
    );
}

fn build_parity_clip(tex_a: u32) -> crate::android::render::batch::Batch {
    let mut b = crate::android::render::batch::Batch::default();
    add_parity_clip(&mut b, tex_a);
    b
}

const PARITY_CLIP: (f32, f32, f32, f32) = (50.0, 78.0, 96.0, 52.0);
const PARITY_CLIP_RADIUS: f32 = 18.0;
const PARITY_CLIP_OPACITY: f32 = 0.8;

/// GLES baseline for the composition. Must be called with an EGL GLES3 context
/// current (the Kotlin `withPBuffer` harness).
pub fn batch_reference(width: i32, height: i32) -> Option<Vec<u8>> {
    use crate::android::render::batch::Batch;
    use crate::android::render::{gl, shader};
    let (size_a, data_a) = parity_texture(0);
    let (size_b, data_b) = parity_texture(1);
    let (size_c, data_c) = parity_texture(2);
    let tex_a = shader::texture_rgba(size_a, 32, &data_a);
    let tex_b = shader::texture_rgba(size_b, 32, &data_b);
    let tex_c = shader::texture_rgba(size_c, 32, &data_c);
    if tex_a == 0 || tex_b == 0 || tex_c == 0 {
        return None;
    }
    let view = Size { width, height };
    let mut main = Batch::default();
    if !main.init(None) {
        return None;
    }
    add_parity_main(&mut main, tex_a, tex_b, tex_c);
    main.upload();
    main.draw(view, tex_c, Rect::new(0.25, 0.125, 0.5, 0.5), 0.0, 1.0);
    main.draw(view, 0, Rect::new(0.0, 0.0, 1.0, 1.0), 6.0, 0.5);
    let mut clip = Batch::default();
    if !clip.init(Some(&main)) {
        return None;
    }
    add_parity_clip(&mut clip, tex_a);
    clip.upload();
    clip.draw_clipped(
        view,
        Rect::new(PARITY_CLIP.0, PARITY_CLIP.1, PARITY_CLIP.2, PARITY_CLIP.3),
        PARITY_CLIP_RADIUS,
        PARITY_CLIP_OPACITY,
    );
    unsafe {
        gl::Finish();
    }
    if !shader::check("batch gles reference") {
        return None;
    }
    let mut bottom_up = vec![0u8; (width * height * 4) as usize];
    unsafe {
        gl::PixelStorei(gl::PACK_ALIGNMENT, 1);
        gl::ReadPixels(
            0,
            0,
            width,
            height,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            bottom_up.as_mut_ptr().cast(),
        );
    }
    if !shader::check("batch gles readpixels") {
        return None;
    }
    shader::delete_textures(&[tex_a, tex_b, tex_c]);
    let row = width as usize * 4;
    let mut top_down = vec![0u8; bottom_up.len()];
    for y in 0..height as usize {
        top_down[y * row..(y + 1) * row].copy_from_slice(
            &bottom_up[(height as usize - 1 - y) * row..(height as usize - y) * row],
        );
    }
    Some(top_down)
}

/// wgpu rendering of the same composition, off-screen.
pub fn batch_wgpu(width: i32, height: i32) -> Option<Vec<u8>> {
    match batch_wgpu_result(width, height) {
        Ok(bytes) => Some(bytes),
        Err(message) => {
            super::log_error(&format!("batch_wgpu selftest: {message}"));
            None
        }
    }
}

fn batch_wgpu_result(width: i32, height: i32) -> Result<Vec<u8>, String> {
    let ctx = GpuContext::offscreen(width, height).map_err(|e| format!("context: {e}"))?;
    let mut store = TextureStore::new(&ctx);
    let (size_a, data_a) = parity_texture(0);
    let (size_b, data_b) = parity_texture(1);
    let (size_c, data_c) = parity_texture(2);
    let tex_a = store
        .create_rgba(size_a, 32, &data_a)
        .map_err(|e| format!("create tex_a: {e}"))?;
    let tex_b = store
        .create_rgba(size_b, 32, &data_b)
        .map_err(|e| format!("create tex_b: {e}"))?;
    let tex_c = store
        .create_rgba(size_c, 32, &data_c)
        .map_err(|e| format!("create tex_c: {e}"))?;
    let white = store
        .create_rgba(
            Size {
                width: 1,
                height: 1,
            },
            4,
            &[255, 255, 255, 255],
        )
        .map_err(|e| format!("create white: {e}"))?;
    let target = store
        .create_target(Size { width, height })
        .map_err(|e| format!("create target: {e}"))?;
    let pipeline =
        BatchPipeline::create(&ctx, store.layout()).ok_or("batch pipeline create failed")?;
    let mut arena = UniformArena::new(ctx.device());
    let view = Size { width, height };
    let mut frame = Frame::new();
    frame.set_target(target);
    // Match the GLES pbuffer's initial transparent black destination so the
    // alpha channel goes through the same one-minus-src-alpha accumulation.
    frame.clear([0.0, 0.0, 0.0, 0.0]);
    let main = build_parity_main(tex_a, tex_b, tex_c);
    super::batch::record_batch(
        &mut frame,
        &main,
        view,
        white,
        tex_c,
        Rect::new(0.25, 0.125, 0.5, 0.5),
        0.0,
        1.0,
        None,
    );
    super::batch::record_batch(
        &mut frame,
        &main,
        view,
        white,
        0,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        6.0,
        0.5,
        None,
    );
    let clip = build_parity_clip(tex_a);
    super::batch::record_batch(
        &mut frame,
        &clip,
        view,
        white,
        0,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        0.0,
        PARITY_CLIP_OPACITY,
        Some((
            Rect::new(PARITY_CLIP.0, PARITY_CLIP.1, PARITY_CLIP.2, PARITY_CLIP.3),
            PARITY_CLIP_RADIUS,
        )),
    );
    let empty = crate::android::render::batch::Batch::default();
    super::batch::record_batch(
        &mut frame,
        &empty,
        view,
        white,
        0,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        0.0,
        1.0,
        None,
    );
    if frame.batch_draw_count() != 3 || frame.command_count() != 4 {
        return Err(format!(
            "empty batch must not add a draw: batch_draw_count={} command_count={}",
            frame.batch_draw_count(),
            frame.command_count()
        ));
    }
    frame
        .submit(&ctx, &store, &pipeline, &mut arena)
        .map_err(|e| format!("submit: {e}"))?;
    store
        .read_pixels(target)
        .map_err(|e| format!("read_pixels: {e}"))
}
