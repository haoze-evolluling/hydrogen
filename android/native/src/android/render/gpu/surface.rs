#[cfg(debug_assertions)]
use super::{install_panic_hook, log};
use jni::JNIEnv;
use jni::objects::JObject;
use std::ffi::c_void;
use std::future::Future;
#[cfg(debug_assertions)]
use std::ptr::NonNull;
use std::sync::Arc;
#[cfg(debug_assertions)]
use std::sync::Mutex;
use std::task::{Context, Poll, Wake, Waker};
#[cfg(debug_assertions)]
use wgpu::rwh::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};

#[link(name = "android")]
unsafe extern "C" {
    fn ANativeWindow_fromSurface(
        env: *mut jni::sys::JNIEnv,
        surface: jni::sys::jobject,
    ) -> *mut c_void;
    fn ANativeWindow_release(window: *mut c_void);
}

/// Owns the ANativeWindow reference returned by ANativeWindow_fromSurface.
pub(super) struct NativeWindow(*mut c_void);

// SAFETY: the pointer is only touched while the owning Mutex<Option<Session>> is locked.
unsafe impl Send for NativeWindow {}

impl NativeWindow {
    pub(super) fn from_surface(env: &JNIEnv<'_>, surface: &JObject<'_>) -> Result<Self, String> {
        // SAFETY: JNIEnv and the Surface local reference are valid for this call.
        let ptr =
            unsafe { ANativeWindow_fromSurface(env.get_native_interface(), surface.as_raw()) };
        if ptr.is_null() {
            Err("ANativeWindow_fromSurface returned null".to_owned())
        } else {
            Ok(Self(ptr))
        }
    }

    pub(super) fn as_raw(&self) -> *mut c_void {
        self.0
    }
}

impl Drop for NativeWindow {
    fn drop(&mut self) {
        // SAFETY: `self.0` came from ANativeWindow_fromSurface and is released once.
        unsafe { ANativeWindow_release(self.0) }
    }
}

pub(super) fn block_on<F: Future>(future: F) -> F::Output {
    struct ThreadWaker(std::thread::Thread);
    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(ThreadWaker(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}

#[cfg(debug_assertions)]
struct Session {
    _instance: wgpu::Instance,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    adapter_info: wgpu::AdapterInfo,
    // Declared last: Rust drops struct fields in declaration order, so the
    // wgpu Surface goes away before the ANativeWindow reference is released.
    _window: NativeWindow,
}

#[cfg(debug_assertions)]
fn create_session(
    env: &JNIEnv<'_>,
    surface_object: &JObject<'_>,
    width: i32,
    height: i32,
    backends: wgpu::Backends,
) -> Result<Session, String> {
    if width <= 0 || height <= 0 {
        return Err(format!("invalid size {width}x{height}"));
    }
    let window = NativeWindow::from_surface(env, surface_object)?;
    let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
    descriptor.backends = backends;
    let instance = wgpu::Instance::new(descriptor);
    let handle = AndroidNdkWindowHandle::new(
        NonNull::new(window.0).ok_or_else(|| "ANativeWindow is null".to_owned())?,
    );
    let target = wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_window_handle: RawWindowHandle::AndroidNdk(handle),
        raw_display_handle: Some(RawDisplayHandle::Android(AndroidDisplayHandle::new())),
    };
    // SAFETY: the Java Surface and its ANativeWindow outlive the Surface; the
    // session keeps the window reference alive after the wgpu Surface.
    let surface = unsafe { instance.create_surface_unsafe(target) }
        .map_err(|error| format!("create_surface: {error}"))?;

    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::default(),
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
        ..Default::default()
    }))
    .map_err(|error| format!("request_adapter: {error}"))?;
    let info = adapter.get_info();
    log(&format!(
        "SurfaceProbe adapter name={:?} vendor=0x{:x} device=0x{:x} type={:?} driver={:?} driver_info={:?} backend={:?}",
        info.name,
        info.vendor,
        info.device,
        info.device_type,
        info.driver,
        info.driver_info,
        info.backend
    ));
    let capabilities = surface.get_capabilities(&adapter);
    log(&format!(
        "SurfaceProbe capabilities formats={:?} present_modes={:?} alpha_modes={:?} usages={:?}",
        capabilities.formats,
        capabilities.present_modes,
        capabilities.alpha_modes,
        capabilities.usages
    ));
    if capabilities.formats.is_empty() {
        return Err(format!(
            "surface incompatible with adapter (formats empty), info={info:?}"
        ));
    }
    let format = capabilities
        .formats
        .iter()
        .copied()
        .find(|format| !format!("{format:?}").contains("Srgb"))
        .unwrap_or(capabilities.formats[0]);
    let mut config = surface
        .get_default_config(&adapter, width as u32, height as u32)
        .ok_or_else(|| "get_default_config returned None".to_owned())?;
    config.format = format;
    config.present_mode = wgpu::PresentMode::Fifo;
    config.usage = wgpu::TextureUsages::RENDER_ATTACHMENT;

    let mut device_descriptor = wgpu::DeviceDescriptor::default();
    device_descriptor.label = Some("hydrogen-surface-probe");
    device_descriptor.required_limits = wgpu::Limits::downlevel_defaults();
    log("SurfaceProbe request_device begin");
    let (device, queue) = block_on(adapter.request_device(&device_descriptor))
        .map_err(|error| format!("request_device: {error}"))?;
    log("SurfaceProbe request_device done");

    let session = Session {
        _instance: instance,
        surface,
        device,
        queue,
        config,
        adapter_info: info,
        _window: window,
    };
    session.surface.configure(&session.device, &session.config);
    log(&format!(
        "SurfaceProbe configured format={:?} present_mode={:?} size={}x{} limits=downlevel_defaults",
        format,
        wgpu::PresentMode::Fifo,
        width,
        height
    ));
    Ok(session)
}

#[cfg(debug_assertions)]
const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.0,
    g: 0.0,
    b: 1.0,
    a: 1.0,
};

#[cfg(debug_assertions)]
fn clear_frame(session: &Session) -> Result<(), String> {
    let mut reconfigured = false;
    let frame = loop {
        match session.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture)
            | wgpu::CurrentSurfaceTexture::Suboptimal(texture) => break texture,
            wgpu::CurrentSurfaceTexture::Outdated => {
                if reconfigured {
                    return Err("get_current_texture: Outdated after reconfigure".to_owned());
                }
                reconfigured = true;
                log("SurfaceProbe surface Outdated: reconfigure and retry");
                session.surface.configure(&session.device, &session.config);
            }
            wgpu::CurrentSurfaceTexture::Lost => {
                return Err(
                    "get_current_texture: Lost: recreate surface via SurfaceHolder".to_owned(),
                );
            }
            wgpu::CurrentSurfaceTexture::Timeout => {
                return Err("get_current_texture: Timeout".to_owned());
            }
            wgpu::CurrentSurfaceTexture::Occluded => {
                return Err("get_current_texture: Occluded".to_owned());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("get_current_texture: Validation".to_owned());
            }
        }
    };
    let view = frame
        .texture
        .create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = session
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("hydrogen-surface-probe-encoder"),
        });
    {
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("hydrogen-surface-probe-clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(CLEAR),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
    }
    session.queue.submit(std::iter::once(encoder.finish()));
    session.queue.present(frame);
    let _ = session.device.poll(wgpu::PollType::wait_indefinitely());
    Ok(())
}

#[cfg(debug_assertions)]
fn probe_one(
    env: &JNIEnv<'_>,
    surface: &JObject<'_>,
    width: i32,
    height: i32,
    backends: wgpu::Backends,
) -> Result<String, String> {
    let session = create_session(env, surface, width, height, backends)?;
    clear_frame(&session)?;
    let info = &session.adapter_info;
    let info = format!(
        "status=OK adapter={:?} vendor=0x{:x} device=0x{:x} device_type={:?} driver={:?} driver_info={:?} backend={:?} format={:?}",
        info.name,
        info.vendor,
        info.device,
        info.device_type,
        info.driver,
        info.driver_info,
        info.backend,
        session.config.format
    );
    Ok(info)
}

#[cfg(debug_assertions)]
static SELECTED: Mutex<Option<u32>> = Mutex::new(None);

#[cfg(debug_assertions)]
pub(super) fn probe_all(
    env: &JNIEnv<'_>,
    surface: &JObject<'_>,
    width: i32,
    height: i32,
) -> String {
    install_panic_hook();
    let mut lines = Vec::new();
    let mut selected: Option<&str> = None;
    for (name, backends) in [
        ("VULKAN", wgpu::Backends::VULKAN),
        ("GL", wgpu::Backends::GL),
    ] {
        let line = match probe_one(env, surface, width, height, backends) {
            Ok(info) => {
                if selected.is_none() {
                    selected = Some(name);
                    *SELECTED.lock().unwrap_or_else(|e| e.into_inner()) = Some(backends.bits());
                }
                format!("backend={name} {info}")
            }
            Err(error) => format!("backend={name} status=FAIL reason={error}"),
        };
        log(&format!("SurfaceProbe {line}"));
        lines.push(line);
    }
    let choice = selected.unwrap_or("none");
    let line = format!("SurfaceProbe selected backend={choice}");
    log(&line);
    lines.push(line);
    lines.join("\n")
}

#[cfg(debug_assertions)]
struct LifecycleStats {
    attaches: u32,
    detaches: u32,
    failures: u32,
}

#[cfg(debug_assertions)]
static LIFECYCLE: Mutex<Option<Session>> = Mutex::new(None);
#[cfg(debug_assertions)]
static STATS: Mutex<LifecycleStats> = Mutex::new(LifecycleStats {
    attaches: 0,
    detaches: 0,
    failures: 0,
});

#[cfg(debug_assertions)]
fn chosen_backends() -> wgpu::Backends {
    SELECTED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .map(wgpu::Backends::from_bits_truncate)
        .unwrap_or(wgpu::Backends::VULKAN | wgpu::Backends::GL)
}

#[cfg(debug_assertions)]
pub(super) fn lifecycle_attach(
    env: &JNIEnv<'_>,
    surface: &JObject<'_>,
    width: i32,
    height: i32,
) -> bool {
    install_panic_hook();
    if LIFECYCLE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some()
    {
        log("SurfaceProbe lifecycle attach rejected: previous surface is still attached");
        return false;
    }
    match create_session(env, surface, width, height, chosen_backends()) {
        Ok(session) => match clear_frame(&session) {
            Ok(()) => {
                let mut stats = STATS.lock().unwrap_or_else(|e| e.into_inner());
                stats.attaches += 1;
                let count = stats.attaches;
                drop(stats);
                log(&format!(
                    "SurfaceProbe lifecycle attach #{count} OK size={width}x{height}"
                ));
                *LIFECYCLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(session);
                true
            }
            Err(error) => {
                STATS.lock().unwrap_or_else(|e| e.into_inner()).failures += 1;
                log(&format!("SurfaceProbe lifecycle clear FAIL reason={error}"));
                false
            }
        },
        Err(error) => {
            STATS.lock().unwrap_or_else(|e| e.into_inner()).failures += 1;
            log(&format!(
                "SurfaceProbe lifecycle attach FAIL reason={error}"
            ));
            false
        }
    }
}

#[cfg(debug_assertions)]
pub(super) fn lifecycle_detach() {
    let previous = LIFECYCLE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(session) = previous {
        // Drop the wgpu Surface and its device before releasing the window.
        drop(session);
        let mut stats = STATS.lock().unwrap_or_else(|e| e.into_inner());
        stats.detaches += 1;
        let count = stats.detaches;
        drop(stats);
        log(&format!(
            "SurfaceProbe lifecycle detach #{count} OK surface dropped window released"
        ));
    } else {
        log("SurfaceProbe lifecycle detach ignored: no attached surface");
    }
}

#[cfg(debug_assertions)]
pub(super) fn lifecycle_state() -> String {
    let stats = STATS.lock().unwrap_or_else(|e| e.into_inner());
    format!(
        "attaches={} detaches={} failures={} active={}",
        stats.attaches,
        stats.detaches,
        stats.failures,
        LIFECYCLE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    )
}
