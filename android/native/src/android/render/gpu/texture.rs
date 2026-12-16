//! GPU texture storage: opaque `u32` handles map to a texture, its view and
//! the shared-sampler bind group used by every pipeline.

use super::context::GpuContext;
use super::error::{GpuError, GpuErrorKind};
use crate::geometry::Size;
use std::collections::HashMap;

pub type TextureHandle = u32;

pub const TEXTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const ROW_ALIGNMENT: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

pub struct TextureEntry {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub bind_group: wgpu::BindGroup,
    pub size: Size,
    pub bytes: usize,
}

/// The only sampler used by the whole renderer: linear filter, clamped edges,
/// no mipmaps (all textures are single level and sampled with an explicit
/// level in WGSL).
pub fn create_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("hydrogen-sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..Default::default()
    })
}

/// Bind group layout shared by every texture-consuming pipeline:
/// 0 = sampled 2D texture, 1 = shared sampler.
pub fn texture_bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("hydrogen-texture-layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

fn align_up(value: usize, alignment: usize) -> usize {
    value.div_ceil(alignment) * alignment
}

pub struct TextureStore {
    device: wgpu::Device,
    queue: wgpu::Queue,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    entries: HashMap<TextureHandle, TextureEntry>,
    next_id: TextureHandle,
    memory_bytes: usize,
    max_dimension: u32,
}

impl TextureStore {
    pub fn new(context: &GpuContext) -> Self {
        Self::from_device(
            context.device(),
            context.queue(),
            context.max_texture_dimension_2d(),
        )
    }

    pub fn from_device(device: &wgpu::Device, queue: &wgpu::Queue, max_dimension: u32) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            layout: texture_bind_group_layout(device),
            sampler: create_sampler(device),
            entries: HashMap::new(),
            next_id: 1,
            memory_bytes: 0,
            max_dimension,
        }
    }

    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    pub fn max_texture_dimension_2d(&self) -> u32 {
        self.max_dimension
    }

    pub fn memory_bytes(&self) -> usize {
        self.memory_bytes
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains(&self, handle: TextureHandle) -> bool {
        self.entries.contains_key(&handle)
    }

    pub fn entry(&self, handle: TextureHandle) -> Option<&TextureEntry> {
        self.entries.get(&handle)
    }

    fn validate_size(&self, size: Size, operation: &str) -> Result<(), GpuError> {
        if size.width <= 0 || size.height <= 0 {
            return Err(GpuError::new(
                GpuErrorKind::InvalidSize,
                operation,
                format!("invalid texture size {}x{}", size.width, size.height),
            ));
        }
        if size.width as u32 > self.max_dimension || size.height as u32 > self.max_dimension {
            return Err(GpuError::new(
                GpuErrorKind::InvalidSize,
                operation,
                format!(
                    "texture {}x{} exceeds max_texture_dimension_2d {}",
                    size.width, size.height, self.max_dimension
                ),
            ));
        }
        Ok(())
    }

    fn insert(&mut self, texture: wgpu::Texture, size: Size) -> TextureHandle {
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hydrogen-texture-group"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let handle = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let bytes = size.width as usize * size.height as usize * 4;
        self.memory_bytes += bytes;
        self.entries.insert(
            handle,
            TextureEntry {
                texture,
                view,
                bind_group,
                size,
                bytes,
            },
        );
        handle
    }

    /// Upload tightly-or-strided RGBA8 pixels. Rows shorter than
    /// COPY_BYTES_PER_ROW_ALIGNMENT are padded for the GPU copy; `stride` may
    /// be any value >= width*4 (width does not have to be a multiple of 4).
    pub fn create_rgba(
        &mut self,
        size: Size,
        stride: usize,
        pixels: &[u8],
    ) -> Result<TextureHandle, GpuError> {
        self.validate_size(size, "create_rgba")?;
        let row_bytes = size.width as usize * 4;
        if stride < row_bytes {
            return Err(GpuError::new(
                GpuErrorKind::Validation,
                "create_rgba",
                format!("stride {stride} is smaller than row bytes {row_bytes}"),
            ));
        }
        let needed = (size.height as usize - 1) * stride + row_bytes;
        if pixels.len() < needed {
            return Err(GpuError::new(
                GpuErrorKind::Validation,
                "create_rgba",
                format!(
                    "pixel buffer {} bytes is smaller than {needed}",
                    pixels.len()
                ),
            ));
        }
        let padded_row = align_up(row_bytes, ROW_ALIGNMENT as usize);
        let mut upload = vec![0u8; padded_row * size.height as usize];
        for row in 0..size.height as usize {
            upload[row * padded_row..row * padded_row + row_bytes]
                .copy_from_slice(&pixels[row * stride..row * stride + row_bytes]);
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hydrogen-texture-rgba"),
            size: wgpu::Extent3d {
                width: size.width as u32,
                height: size.height as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &upload,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row as u32),
                rows_per_image: Some(size.height as u32),
            },
            wgpu::Extent3d {
                width: size.width as u32,
                height: size.height as u32,
                depth_or_array_layers: 1,
            },
        );
        Ok(self.insert(texture, size))
    }

    /// A renderable texture: color attachment, sampleable in later passes and
    /// readable with `read_pixels`.
    pub fn create_target(&mut self, size: Size) -> Result<TextureHandle, GpuError> {
        self.validate_size(size, "create_target")?;
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("hydrogen-texture-target"),
            size: wgpu::Extent3d {
                width: size.width as u32,
                height: size.height as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TEXTURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Ok(self.insert(texture, size))
    }

    /// Shadow masks are Rgba8Unorm too: the old R8+swizzle layout becomes
    /// (0, 0, 0, mask) so the 2D batch multiplies colour by alpha the same way.
    pub fn create_mask(&mut self, size: Size) -> Result<TextureHandle, GpuError> {
        self.create_target(size)
    }

    /// Copy a texture back to CPU memory, top-down RGBA8 with no padding.
    pub fn read_pixels(&self, handle: TextureHandle) -> Result<Vec<u8>, GpuError> {
        let entry = self.entries.get(&handle).ok_or_else(|| {
            GpuError::new(
                GpuErrorKind::InvalidHandle,
                "read_pixels",
                format!("unknown texture handle {handle}"),
            )
        })?;
        let size = entry.size;
        let row_bytes = size.width as usize * 4;
        let padded_row = align_up(row_bytes, ROW_ALIGNMENT as usize);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("hydrogen-texture-readback"),
            size: (padded_row * size.height as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("hydrogen-texture-readback"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &entry.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row as u32),
                    rows_per_image: Some(size.height as u32),
                },
            },
            wgpu::Extent3d {
                width: size.width as u32,
                height: size.height as u32,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(std::iter::once(encoder.finish()));
        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        receiver
            .recv()
            .map_err(|error| GpuError::new(GpuErrorKind::Other, "read_pixels", error.to_string()))?
            .map_err(|error| {
                GpuError::new(GpuErrorKind::Other, "read_pixels", error.to_string())
            })?;
        let mapped = slice.get_mapped_range().map_err(|error| {
            GpuError::new(GpuErrorKind::Other, "read_pixels", error.to_string())
        })?;
        let mut out = vec![0u8; row_bytes * size.height as usize];
        for row in 0..size.height as usize {
            out[row * row_bytes..(row + 1) * row_bytes]
                .copy_from_slice(&mapped[row * padded_row..row * padded_row + row_bytes]);
        }
        drop(mapped);
        buffer.unmap();
        Ok(out)
    }

    /// Drop textures immediately. Returns how many handles were removed.
    pub fn delete(&mut self, handles: &[u32]) -> usize {
        let mut removed = 0;
        for handle in handles {
            if let Some(entry) = self.entries.remove(handle) {
                self.memory_bytes -= entry.bytes;
                removed += 1;
            }
        }
        removed
    }
}
