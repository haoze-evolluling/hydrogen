//! `GpuContext` owns the wgpu instance/adapter/device/queue stack and, when it
//! is attached to a Java Surface, the wgpu surface and its configuration.
//!
//! Creation rarely fails on the accepted MuMu device (wgpu's GL backend is
//! the only accepted backend); every failure is returned as a `GpuError` and
//! logged with the `HydrogenRender` tag, never via a panic across JNI.

use super::error::{GpuError, GpuErrorKind};
use super::surface::{NativeWindow, block_on};
use super::{log, log_error};
use crate::geometry::Size;
use jni::JNIEnv;
use jni::objects::JObject;
use std::cell::RefCell;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex};
use wgpu::rwh::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};

/// The only accepted backend on the MuMu Android 12 API 32 x86_64 device.
pub const BACKENDS: wgpu::Backends = wgpu::Backends::GL;

thread_local! {
    static VALIDATION_SCOPES: RefCell<Vec<wgpu::ErrorScopeGuard>> = const { RefCell::new(Vec::new()) };
}

pub struct GpuContext {
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: Option<wgpu::Surface<'static>>,
    config: Option<wgpu::SurfaceConfiguration>,
    size: Size,
    limits: wgpu::Limits,
    info: wgpu::AdapterInfo,
    device_lost: Arc<Mutex<Option<String>>>,
    // Must be declared after `surface`: Rust drops fields in declaration order,
    // so the wgpu Surface is released before the ANativeWindow reference.
    window: Option<NativeWindow>,
}

fn new_instance() -> wgpu::Instance {
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = BACKENDS;
    // wgpu's build-config default turns on backend validation/debug output in
    // debug builds (extra driver round trips on the GL path). The wgpu-core
    // validation and our labelled error scopes stay enabled; only the backend
    // debug hooks are turned off for a steady per-frame cost.
    descriptor.flags = wgpu::InstanceFlags::empty();
    wgpu::Instance::new(descriptor)
}

fn describe_adapter(info: &wgpu::AdapterInfo) -> String {
    format!(
        "name={:?} vendor=0x{:x} device=0x{:x} device_type={:?} driver={:?} driver_info={:?} backend={:?}",
        info.name,
        info.vendor,
        info.device,
        info.device_type,
        info.driver,
        info.driver_info,
        info.backend
    )
}

fn log_limits(limits: &wgpu::Limits) {
    log(&format!(
        "GpuContext limits max_texture_dimension_2d={} max_buffer_size={} max_uniform_buffer_binding_size={} min_uniform_buffer_offset_alignment={}",
        limits.max_texture_dimension_2d,
        limits.max_buffer_size,
        limits.max_uniform_buffer_binding_size,
        limits.min_uniform_buffer_offset_alignment
    ));
}

fn validate_size(width: i32, height: i32, max: u32) -> Result<Size, GpuError> {
    if width <= 0 || height <= 0 {
        return Err(GpuError::invalid_size(width, height));
    }
    if width as u32 > max || height as u32 > max {
        return Err(GpuError::new(
            GpuErrorKind::InvalidSize,
            "validate size",
            format!("size {width}x{height} exceeds max_texture_dimension_2d {max}"),
        ));
    }
    Ok(Size { width, height })
}

/// Prefer a non-sRGB format: the legacy GL path does no sRGB decode on
/// read and every wgpu attachment must keep that blend behaviour.
pub fn choose_surface_format(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    formats
        .iter()
        .copied()
        .find(|format| !format!("{format:?}").contains("Srgb"))
}

fn request_device(
    adapter: &wgpu::Adapter,
    lost: Arc<Mutex<Option<String>>>,
) -> Result<(wgpu::Device, wgpu::Queue), String> {
    let mut descriptor = wgpu::DeviceDescriptor::default();
    descriptor.label = Some("hydrogen-gpu");
    // Do not use Limits::downlevel_defaults() here: its max_texture_dimension_2d
    // is 2048 and rejects 3000x2120 surfaces. Ask for exactly what the adapter
    // advertises.
    descriptor.required_limits = adapter.limits();
    let (device, queue) = block_on(adapter.request_device(&descriptor))
        .map_err(|error| format!("request_device: {error}"))?;

    let lost_callback = Arc::clone(&lost);
    device.set_device_lost_callback(move |reason, message| {
        let detail = format!("{reason:?}: {message}");
        log_error(&format!("GpuContext device lost: {detail}"));
        *lost_callback.lock().unwrap_or_else(|e| e.into_inner()) = Some(detail);
    });
    device.on_uncaptured_error(Arc::new(|error| {
        log_error(&format!("wgpu validation error: {error}"));
    }));
    Ok((device, queue))
}

impl GpuContext {
    /// Create a context from a Java Surface (the production path). Reuses the
    /// ANativeWindow -> wgpu::Surface handshake proven by the Phase 0 probe.
    pub fn from_surface(
        env: &JNIEnv<'_>,
        surface_object: &JObject<'_>,
        width: i32,
        height: i32,
    ) -> Result<Self, GpuError> {
        if width <= 0 || height <= 0 {
            return Err(GpuError::invalid_size(width, height));
        }
        let window = NativeWindow::from_surface(env, surface_object).map_err(|message| {
            GpuError::new(
                GpuErrorKind::DeviceCreation,
                "ANativeWindow_fromSurface",
                message,
            )
        })?;
        let instance = new_instance();
        let handle =
            AndroidNdkWindowHandle::new(NonNull::new(window.as_raw()).ok_or_else(|| {
                GpuError::new(
                    GpuErrorKind::DeviceCreation,
                    "ANativeWindow_fromSurface",
                    "null window",
                )
            })?);
        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_window_handle: RawWindowHandle::AndroidNdk(handle),
            raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
        };
        // SAFETY: the Java Surface outlives the GpuContext; the window reference
        // is held in `window` and dropped after the surface.
        let surface = unsafe { instance.create_surface_unsafe(target) }.map_err(|error| {
            GpuError::new(
                GpuErrorKind::DeviceCreation,
                "create_surface",
                error.to_string(),
            )
        })?;
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::default(),
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .map_err(|error| {
            GpuError::new(
                GpuErrorKind::DeviceCreation,
                "request_adapter",
                error.to_string(),
            )
        })?;
        let info = adapter.get_info();
        log(&format!("GpuContext adapter {}", describe_adapter(&info)));
        let limits = adapter.limits();
        log_limits(&limits);
        let size = validate_size(width, height, limits.max_texture_dimension_2d)?;

        let capabilities = surface.get_capabilities(&adapter);
        let format = choose_surface_format(&capabilities.formats).ok_or_else(|| {
            GpuError::new(
                GpuErrorKind::Unsupported,
                "surface capabilities",
                "no non-sRGB surface format offered",
            )
        })?;
        let mut config = surface
            .get_default_config(&adapter, size.width as u32, size.height as u32)
            .ok_or_else(|| {
                GpuError::new(
                    GpuErrorKind::Unsupported,
                    "get_default_config",
                    "surface incompatible",
                )
            })?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::Fifo;
        config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT;

        let lost = Arc::new(Mutex::new(None));
        let (device, queue) = request_device(&adapter, Arc::clone(&lost)).map_err(|message| {
            GpuError::new(GpuErrorKind::DeviceCreation, "request_device", message)
        })?;
        surface.configure(&device, &config);
        log(&format!(
            "GpuContext configured size={}x{} format={:?} present_mode={:?}",
            size.width,
            size.height,
            format,
            wgpu::PresentMode::Fifo
        ));

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            surface: Some(surface),
            config: Some(config),
            size,
            limits,
            info,
            device_lost: lost,
            window: Some(window),
        })
    }

    /// Off-screen context for tests and frame baking. No surface is involved;
    /// the same adapter/device limits path as the production context is used.
    pub fn offscreen(width: i32, height: i32) -> Result<Self, GpuError> {
        if width <= 0 || height <= 0 {
            return Err(GpuError::invalid_size(width, height));
        }
        let instance = new_instance();
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::default(),
            compatible_surface: None,
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .map_err(|error| {
            GpuError::new(
                GpuErrorKind::DeviceCreation,
                "request_adapter",
                error.to_string(),
            )
        })?;
        let info = adapter.get_info();
        log(&format!(
            "GpuContext (offscreen) adapter {}",
            describe_adapter(&info)
        ));
        let limits = adapter.limits();
        log_limits(&limits);
        let size = validate_size(width, height, limits.max_texture_dimension_2d)?;
        let lost = Arc::new(Mutex::new(None));
        let (device, queue) = request_device(&adapter, Arc::clone(&lost)).map_err(|message| {
            GpuError::new(GpuErrorKind::DeviceCreation, "request_device", message)
        })?;
        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            surface: None,
            config: None,
            size,
            limits,
            info,
            device_lost: lost,
            window: None,
        })
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn adapter(&self) -> &wgpu::Adapter {
        &self.adapter
    }

    pub fn adapter_info(&self) -> &wgpu::AdapterInfo {
        &self.info
    }

    pub fn limits(&self) -> &wgpu::Limits {
        &self.limits
    }

    pub fn max_texture_dimension_2d(&self) -> u32 {
        self.limits.max_texture_dimension_2d
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn surface_config(&self) -> Option<&wgpu::SurfaceConfiguration> {
        self.config.as_ref()
    }

    pub fn has_surface(&self) -> bool {
        self.surface.is_some()
    }

    pub fn is_device_lost(&self) -> bool {
        self.device_lost
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }

    pub fn device_lost_message(&self) -> Option<String> {
        self.device_lost
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Apply a new pixel size. A surface-backed context reconfigures the
    /// swap chain immediately; an off-screen context only records its size.
    pub fn resize(&mut self, width: i32, height: i32) -> Result<(), GpuError> {
        let size = validate_size(width, height, self.limits.max_texture_dimension_2d)?;
        self.size = size;
        if let (Some(surface), Some(config)) = (self.surface.as_ref(), self.config.as_mut()) {
            config.width = width as u32;
            config.height = height as u32;
            surface.configure(&self.device, config);
            log(&format!("GpuContext resize {}x{}", width, height));
        }
        Ok(())
    }

    /// Re-apply the current `SurfaceConfiguration` after an Outdated result.
    pub fn reconfigure(&mut self) -> Result<(), GpuError> {
        let (Some(surface), Some(config)) = (self.surface.as_ref(), self.config.as_ref()) else {
            return Err(GpuError::new(
                GpuErrorKind::Unsupported,
                "reconfigure",
                "context has no surface",
            ));
        };
        surface.configure(&self.device, config);
        Ok(())
    }

    /// Acquire the next surface texture. Lost/Outdated/Timeout never panic:
    /// they come back as a typed, retryable error for the render loop.
    pub fn acquire_frame(&mut self) -> Result<wgpu::SurfaceTexture, GpuError> {
        let Some(surface) = self.surface.as_ref() else {
            return Err(GpuError::new(
                GpuErrorKind::Unsupported,
                "get_current_texture",
                "context has no surface",
            ));
        };
        let status = surface.get_current_texture();
        match status {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => Ok(texture),
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.reconfigure()?;
                Err(GpuError::surface_outdated("get_current_texture"))
            }
            wgpu::CurrentSurfaceTexture::Lost => Err(GpuError::surface_lost("get_current_texture")),
            wgpu::CurrentSurfaceTexture::Timeout => {
                Err(GpuError::surface_timeout("get_current_texture"))
            }
            wgpu::CurrentSurfaceTexture::Occluded => Err(GpuError::new(
                GpuErrorKind::SurfaceOccluded,
                "get_current_texture",
                "surface occluded; skip frame",
            )),
            wgpu::CurrentSurfaceTexture::Validation => Err(GpuError::new(
                GpuErrorKind::SurfaceValidation,
                "get_current_texture",
                "validation error acquiring surface texture",
            )),
        }
    }

    /// Open a validation error scope whose result is read by `check(operation)`.
    pub fn begin_error_scope(&self) {
        VALIDATION_SCOPES.with(|scopes| {
            scopes
                .borrow_mut()
                .push(self.device.push_error_scope(wgpu::ErrorFilter::Validation));
        });
    }

    /// Pop the innermost error scope and log every captured error with the
    /// operation name. This is the wgpu replacement for `shader::check`'s
    /// boolean/logging convention: true means no validation error.
    pub fn check(&self, operation: &str) -> bool {
        let guard = VALIDATION_SCOPES.with(|scopes| scopes.borrow_mut().pop());
        let Some(guard) = guard else {
            log_error(&format!("{operation}: check without an open error scope"));
            return false;
        };
        match block_on(guard.pop()) {
            None => true,
            Some(error) => {
                self.report_error(operation, &error);
                false
            }
        }
    }

    /// Run `work` inside a fresh wgpu validation error scope and report any
    /// error with its operation name through the `HydrogenRender` tag.
    pub fn with_error_scope<T>(&self, operation: &str, work: impl FnOnce() -> T) -> Option<T> {
        let guard = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let value = work();
        let error = block_on(guard.pop());
        match error {
            None => Some(value),
            Some(error) => {
                self.report_error(operation, &error);
                None
            }
        }
    }

    /// Report a wgpu error with the operation name (and optional pipeline
    /// label already included by the caller).
    pub fn report_error(&self, operation: &str, error: &wgpu::Error) {
        log_error(&format!("{operation}: {error}"));
    }
}

impl std::fmt::Debug for GpuContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GpuContext")
            .field("size", &self.size)
            .field("adapter", &self.info.name)
            .field("backend", &self.info.backend)
            .field("has_surface", &self.surface.is_some())
            .finish()
    }
}
