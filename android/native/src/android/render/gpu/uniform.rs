//! Per-draw uniform data and the dynamic-offset arena that feeds it.
//!
//! Every struct is `#[repr(C)]` + bytemuck, with a layout that matches the
//! WGSL struct byte for byte (16-byte vector alignment asserted below).

use bytemuck::{Pod, Zeroable};

/// Dynamic uniform offsets must be a multiple of this value.
pub const UNIFORM_ALIGNMENT: usize = 256;

/// Uniform block for the 2D batch pipeline (shared by all batch draws).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct BatchUniform {
    /// viewport size in physical pixels
    pub viewport: [f32; 2],
    /// vertical shift applied to screen positions
    pub shift_y: f32,
    /// opacity multiplier applied to vertex tint
    pub opacity: f32,
    /// texture coordinate crop: xy origin, zw scale
    pub crop: [f32; 4],
    /// rounded clip rectangle (x, y, w, h); radius < 0 disables clipping
    pub clip_rect: [f32; 4],
    pub clip_radius: f32,
    pub _pad: [f32; 3],
}

const _: () = {
    assert!(std::mem::size_of::<BatchUniform>() == 64);
    assert!(std::mem::align_of::<BatchUniform>() == 16);
    assert!(std::mem::offset_of!(BatchUniform, viewport) == 0);
    assert!(std::mem::offset_of!(BatchUniform, shift_y) == 8);
    assert!(std::mem::offset_of!(BatchUniform, opacity) == 12);
    assert!(std::mem::offset_of!(BatchUniform, crop) == 16);
    assert!(std::mem::offset_of!(BatchUniform, clip_rect) == 32);
    assert!(std::mem::offset_of!(BatchUniform, clip_radius) == 48);
};

pub fn uniform_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("hydrogen-uniform-layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: std::num::NonZeroU64::new(
                    std::mem::size_of::<BatchUniform>() as u64
                ),
            },
            count: None,
        }],
    })
}

fn align_up(value: usize, alignment: usize) -> usize {
    value.div_ceil(alignment) * alignment
}

/// A quadratically growing slice of a single dynamic-uniform buffer. One
/// buffer is created per context and reset per frame; `push` returns the
/// 256-byte-aligned dynamic offset passed to `set_bind_group`.
pub struct UniformArena {
    buffer: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    layout: wgpu::BindGroupLayout,
    data: Vec<u8>,
    capacity: usize,
}

impl UniformArena {
    pub fn new(device: &wgpu::Device) -> Self {
        const CAPACITY: usize = 256 * 1024;
        let layout = uniform_bind_group_layout(device);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hydrogen-uniform-arena"),
            size: CAPACITY as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hydrogen-uniform-arena"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: std::num::NonZeroU64::new(std::mem::size_of::<BatchUniform>() as u64),
                }),
            }],
        });
        Self {
            buffer,
            bind_group,
            layout,
            data: Vec::new(),
            capacity: CAPACITY,
        }
    }

    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }

    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    pub fn used_bytes(&self) -> usize {
        self.data.len()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn clear(&mut self) {
        self.data.clear();
    }

    /// Reserve a 256-byte-aligned slot and copy `value` into it. Returns the
    /// dynamic offset, or None when the arena is full.
    pub fn push<T: Pod>(&mut self, value: &T) -> Option<u32> {
        let offset = align_up(self.data.len(), UNIFORM_ALIGNMENT);
        let end = offset.checked_add(std::mem::size_of::<T>())?;
        if end > self.capacity {
            return None;
        }
        self.data.resize(end, 0);
        self.data[offset..end].copy_from_slice(bytemuck::bytes_of(value));
        Some(offset as u32)
    }

    /// Upload the recorded slots to the GPU buffer before encoding.
    pub fn flush(&self, queue: &wgpu::Queue) {
        if !self.data.is_empty() {
            queue.write_buffer(&self.buffer, 0, &self.data);
        }
    }
}
