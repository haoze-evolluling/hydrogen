//! Shared pipeline conventions and the wgpu 2D batch pipeline.
//!
//! Bind group 0 is the per-draw uniform (dynamic offset into `UniformArena`),
//! bind group 1 is the per-texture pair supplied by `TextureStore`.

use super::context::GpuContext;
use super::shader;
use super::uniform::{
    GlassBlurUniform, GlassCropUniform, GlassSurfaceUniform, TileUniform, uniform_bind_group_layout,
};
use std::mem;

/// One vertex of the 2D batch: screen position, texture coordinate, colour.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct BatchVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [f32; 4],
}

pub const BATCH_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 3] = wgpu::vertex_attr_array![
    0 => Float32x2,
    1 => Float32x2,
    2 => Float32x4,
];

pub const BATCH_VERTEX_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: mem::size_of::<BatchVertex>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &BATCH_VERTEX_ATTRIBUTES,
};

const _: () = {
    assert!(mem::size_of::<BatchVertex>() == 32);
    assert!(mem::offset_of!(BatchVertex, uv) == 8);
    assert!(mem::offset_of!(BatchVertex, color) == 16);
};

pub struct BatchPipeline {
    pipeline: wgpu::RenderPipeline,
    uniform_layout: wgpu::BindGroupLayout,
}

impl BatchPipeline {
    pub fn create(context: &GpuContext, texture_layout: &wgpu::BindGroupLayout) -> Option<Self> {
        let device = context.device();
        let module =
            shader::create_module(device, "2D batch", include_str!("../shaders/batch.wgsl"))?;
        let uniform_layout = uniform_bind_group_layout(device);
        let layout = context.with_error_scope("2D batch pipeline layout", || {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("hydrogen-batch-pipeline-layout"),
                bind_group_layouts: &[Some(&uniform_layout), Some(texture_layout)],
                immediate_size: 0,
            })
        })?;
        let pipeline = context.with_error_scope("2D batch pipeline", || {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("hydrogen-batch-pipeline"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[Some(BATCH_VERTEX_LAYOUT)],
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
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::One,
                                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: None,
            })
        })?;
        Some(Self {
            pipeline,
            uniform_layout,
        })
    }

    pub fn pipeline(&self) -> &wgpu::RenderPipeline {
        &self.pipeline
    }

    pub fn uniform_layout(&self) -> &wgpu::BindGroupLayout {
        &self.uniform_layout
    }
}

/// Build a fullscreen-triangle render pipeline: `fullscreen.wgsl` vertex
/// stage, the supplied fragment module, no vertex buffer and no blending.
fn fullscreen_pipeline(
    context: &GpuContext,
    label: &str,
    fragment: &wgpu::ShaderModule,
    vertex: &wgpu::ShaderModule,
    layouts: &[&wgpu::BindGroupLayout],
) -> Option<wgpu::RenderPipeline> {
    let device = context.device();
    let optional: Vec<Option<&wgpu::BindGroupLayout>> = layouts.iter().copied().map(Some).collect();
    let layout = context.with_error_scope(&format!("{label} pipeline layout"), || {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &optional,
            immediate_size: 0,
        })
    })?;
    context.with_error_scope(&format!("{label} pipeline"), || {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: vertex,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: fragment,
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
}

fn fullscreen_vertex_module(device: &wgpu::Device) -> Option<wgpu::ShaderModule> {
    shader::create_module(
        device,
        "fullscreen vertex",
        include_str!("../shaders/fullscreen.wgsl"),
    )
}

/// Dock tile bake pipeline (Task 8): uniform + back texture + fore texture.
pub struct TilePipeline {
    pipeline: wgpu::RenderPipeline,
}

impl TilePipeline {
    pub fn create(context: &GpuContext, texture_layout: &wgpu::BindGroupLayout) -> Option<Self> {
        use crate::android::theme::{color, effects::tile as spec, layout::top_bar as top, motion};
        let floats = [
            ("GLYPH_SIZE_RATIO", spec::GLYPH_SIZE_RATIO),
            ("SLIDER_KNOB_ALPHA", spec::SLIDER_KNOB_ALPHA),
            ("LIBRARY_CELL_ALPHA", spec::LIBRARY_CELL_ALPHA),
            ("LIBRARY_CELL_SIZE", spec::LIBRARY_CELL_SIZE),
            ("LIBRARY_CELL_STRIDE", spec::LIBRARY_CELL_STRIDE),
            ("LIBRARY_CELL_RADIUS", spec::LIBRARY_CELL_RADIUS),
            ("GLOW_ALPHA", spec::GLOW_ALPHA),
            ("GLOW_LIFT", spec::GLOW_LIFT),
            ("TOP_LIGHT_ALPHA", spec::TOP_LIGHT_ALPHA),
            ("TOP_LIGHT_STOP", spec::TOP_LIGHT_STOP),
            ("SHADE_ALPHA", spec::SHADE_ALPHA),
            ("GLINT_ALPHA", spec::GLINT_ALPHA),
            ("GLINT_RADIUS", spec::GLINT_RADIUS),
            ("GLINT_ORIGIN_X", spec::GLINT_ORIGIN_X),
            ("GLINT_ORIGIN_Y", spec::GLINT_ORIGIN_Y),
            ("GLINT_LEAN", spec::GLINT_LEAN),
            ("SWEEP_ALPHA", spec::SWEEP_ALPHA),
            ("SWEEP_SPAN", spec::SWEEP_SPAN),
            ("SWEEP_TRAVEL", spec::SWEEP_TRAVEL),
            ("TILE_LEAN_REFERENCE", motion::TILE_LEAN_REFERENCE),
            ("TILE_BACKGROUND_ZOOM", motion::TILE_BACKGROUND_ZOOM),
            ("TILE_GLYPH_SHIFT_DP", motion::TILE_GLYPH_SHIFT_DP),
            ("TILE_GLYPH_ZOOM", motion::TILE_GLYPH_ZOOM),
            ("TILE_LOGO_LEAN", motion::TILE_LOGO_LEAN),
            ("TILE_LOGO_SHIFT", motion::TILE_LOGO_SHIFT),
            ("TILE_LOGO_ZOOM", motion::TILE_LOGO_ZOOM),
            ("SLIDER_RAIL_RADIUS", top::SLIDER_RAIL_RADIUS),
            ("SLIDER_KNOB_RADIUS", top::SLIDER_KNOB_RADIUS),
            ("SLIDER_RAIL_ALPHA", color::SLIDER_RAIL_ALPHA),
            ("SLIDER_RAIL_CENTER_INSET", top::SLIDER_RAIL_CENTER_INSET),
        ];
        let colors = [
            ("LIBRARY_START", color::LIBRARY_TILE[0]),
            ("LIBRARY_END", color::LIBRARY_TILE[1]),
            ("SETTINGS_START", color::SETTINGS_TILE[0]),
            ("SETTINGS_END", color::SETTINGS_TILE[1]),
            ("FALLBACK_START", color::FALLBACK_TILE[0]),
            ("FALLBACK_END", color::FALLBACK_TILE[1]),
            ("TILE_ACCENT", color::ACCENT),
            ("TILE_HIGHLIGHT", color::WHITE),
        ];
        let mut consts = shader::wgsl_consts(&floats, &colors);
        let [(x0, y0), (x1, y1), (x2, y2)] = top::SETTINGS_SLIDERS;
        consts.push_str(&format!(
            "const SLIDER_X: vec3<f32> = vec3<f32>({x0:?}, {x1:?}, {x2:?});\nconst SLIDER_Y: vec3<f32> = vec3<f32>({y0:?}, {y1:?}, {y2:?});\n"
        ));
        let source = shader::with_consts(&consts, include_str!("../shaders/tile.wgsl"));
        let device = context.device();
        let fragment = shader::create_module(device, "Dock tile", &source)?;
        let vertex = fullscreen_vertex_module(device)?;
        let uniform_layout = super::uniform::uniform_bind_group_layout_for::<TileUniform>(device);
        let pipeline = fullscreen_pipeline(
            context,
            "hydrogen-tile-pipeline",
            &fragment,
            &vertex,
            &[&uniform_layout, texture_layout, texture_layout],
        )?;
        Some(Self { pipeline })
    }

    pub fn pipeline(&self) -> &wgpu::RenderPipeline {
        &self.pipeline
    }
}

/// The glass pipeline family (Task 9): crop, optional blur (sdk >= 31) and
/// the surface variant (liquid lens only for sdk >= 33).
pub struct GlassPipelines {
    pub crop: wgpu::RenderPipeline,
    pub blur: Option<wgpu::RenderPipeline>,
    pub surface: wgpu::RenderPipeline,
    pub lens: Option<wgpu::RenderPipeline>,
}

pub type SurfaceConsts = (Vec<(&'static str, f32)>, Vec<(&'static str, u32)>);

pub fn surface_floats_colors() -> SurfaceConsts {
    use crate::android::theme::{color, effects::glass as spec};
    (
        vec![
            ("LENS_DISPERSION", spec::LENS_DISPERSION),
            ("LENS_CORNER_GRADIENT", spec::LENS_CORNER_GRADIENT),
            ("TINT_GRADIENT", spec::TINT_GRADIENT),
            ("TINT_PRESS", spec::TINT_PRESS),
            ("SHEEN_HEIGHT", spec::SHEEN_HEIGHT),
            ("SHEEN_TOP", spec::SHEEN_TOP),
            ("SHEEN_MIDDLE", spec::SHEEN_MIDDLE),
            ("SHEEN_BOTTOM", spec::SHEEN_BOTTOM),
            ("SHEEN_PRESS", spec::SHEEN_PRESS),
            ("LIGHT_RADIUS", spec::LIGHT_RADIUS),
            ("LIGHT_CORE", spec::LIGHT_CORE),
            ("LIGHT_CENTER", spec::LIGHT_CENTER),
            ("LIGHT_EDGE", spec::LIGHT_EDGE),
            ("LIGHT_PRESS", spec::LIGHT_PRESS),
            ("SHADE_START", spec::SHADE_START),
            ("SHADE_ALPHA", spec::SHADE_ALPHA),
            ("SHADE_PRESS", spec::SHADE_PRESS),
        ],
        vec![
            ("GLASS_TINT", color::GLASS_TINT),
            ("GLASS_LIGHT", color::ACCENT),
            ("GLASS_SHEEN", color::WHITE),
        ],
    )
}

impl GlassPipelines {
    pub fn create(
        context: &GpuContext,
        texture_layout: &wgpu::BindGroupLayout,
        sdk: i32,
    ) -> Option<Self> {
        use crate::android::theme::effects::glass as spec;
        let device = context.device();
        let vertex = fullscreen_vertex_module(device)?;

        let crop_consts = shader::wgsl_consts(
            &[
                ("GLASS_SATURATION", spec::SATURATION),
                ("GLASS_CONTRAST", spec::CONTRAST),
            ],
            &[],
        );
        let crop_source =
            shader::with_consts(&crop_consts, include_str!("../shaders/glass-crop.wgsl"));
        let crop_module = shader::create_module(device, "wallpaper slice", &crop_source)?;
        let crop_layout = super::uniform::uniform_bind_group_layout_for::<GlassCropUniform>(device);
        let crop = fullscreen_pipeline(
            context,
            "hydrogen-glass-crop-pipeline",
            &crop_module,
            &vertex,
            &[&crop_layout, texture_layout, texture_layout],
        )?;

        let blur = if sdk >= 31 {
            let module = shader::create_module(
                device,
                "glass blur",
                include_str!("../shaders/glass-blur.wgsl"),
            )?;
            let layout = super::uniform::uniform_bind_group_layout_for::<GlassBlurUniform>(device);
            Some(fullscreen_pipeline(
                context,
                "hydrogen-glass-blur-pipeline",
                &module,
                &vertex,
                &[&layout, texture_layout],
            )?)
        } else {
            None
        };

        let (floats, colors) = surface_floats_colors();
        let consts = shader::wgsl_consts(&floats, &colors);
        let surface_source =
            shader::with_consts(&consts, include_str!("../shaders/glass-surface.wgsl"));
        let surface_module = shader::create_module(device, "glass surface", &surface_source)?;
        let surface_layout =
            super::uniform::uniform_bind_group_layout_for::<GlassSurfaceUniform>(device);
        let surface = fullscreen_pipeline(
            context,
            "hydrogen-glass-surface-pipeline",
            &surface_module,
            &vertex,
            &[&surface_layout, texture_layout],
        )?;

        let lens = if sdk >= 33 && blur.is_some() {
            let lens_source =
                shader::with_consts(&consts, include_str!("../shaders/glass-surface-lens.wgsl"));
            let module = shader::create_module(device, "glass lens", &lens_source)?;
            let layout2 =
                super::uniform::uniform_bind_group_layout_for::<GlassSurfaceUniform>(device);
            Some(fullscreen_pipeline(
                context,
                "hydrogen-glass-lens-pipeline",
                &module,
                &vertex,
                &[&layout2, texture_layout],
            )?)
        } else {
            None
        };

        Some(Self {
            crop,
            blur,
            surface,
            lens,
        })
    }
}
