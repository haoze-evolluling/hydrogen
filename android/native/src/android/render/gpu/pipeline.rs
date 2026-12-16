//! Shared pipeline conventions and the wgpu 2D batch pipeline.
//!
//! Bind group 0 is the per-draw uniform (dynamic offset into `UniformArena`),
//! bind group 1 is the per-texture pair supplied by `TextureStore`.

use super::context::GpuContext;
use super::shader;
use super::uniform::uniform_bind_group_layout;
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
