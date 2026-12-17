use std::fmt;

/// Classification for a failed GPU operation. The kind tells the caller
/// whether the frame can simply be attempted again, whether the surface has to
/// be rebuilt by its owner, or whether the device itself is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuErrorKind {
    /// A width or height of zero (or a dimension beyond the adapter limit).
    InvalidSize,
    /// A texture handle is unknown or was already deleted.
    InvalidHandle,
    /// The wgpu surface was lost; recreate it from SurfaceHolder callbacks.
    SurfaceLost,
    /// The surface configuration is stale; reconfigure and try again.
    SurfaceOutdated,
    /// The surface did not become available in time; skip this frame.
    SurfaceTimeout,
    /// The surface is occluded; skip this frame.
    SurfaceOccluded,
    /// get_current_texture() reported a validation error.
    SurfaceValidation,
    /// The GPU (or a memory allocation) is out of memory.
    OutOfMemory,
    /// The wgpu device was lost and every resource belongs to it.
    DeviceLost,
    /// Creating the instance, adapter or device failed.
    DeviceCreation,
    /// A wgpu validation error was caught by an error scope.
    Validation,
    /// The requested operation is not supported by this context.
    Unsupported,
    /// Anything else; the message carries the detail.
    Other,
}

/// A GPU failure that always carries the operation name so logs read
/// "operation: reason". Failures never unwind across a JNI boundary: the
/// native bridge turns them into `renderFailed()`/`null` results.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GpuError {
    kind: GpuErrorKind,
    operation: String,
    message: String,
}

impl GpuError {
    pub fn new(
        kind: GpuErrorKind,
        operation: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            operation: operation.into(),
            message: message.into(),
        }
    }

    pub fn kind(&self) -> GpuErrorKind {
        self.kind
    }

    pub fn operation(&self) -> &str {
        &self.operation
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    /// A frame can be retried after reconfiguring or skipping it.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self.kind,
            GpuErrorKind::SurfaceOutdated
                | GpuErrorKind::SurfaceTimeout
                | GpuErrorKind::SurfaceOccluded
        )
    }

    /// The caller must recreate the surface (or the whole context for a lost
    /// device) before drawing again.
    pub fn needs_surface_recreate(&self) -> bool {
        matches!(self.kind, GpuErrorKind::SurfaceLost)
    }

    /// The surface is temporarily unavailable: drop this frame and let the
    /// next one present once the surface comes back. Never fatal for the
    /// renderer; `SurfaceLost` recovers from the next `SurfaceHolder` callback.
    pub fn is_surface_skip(&self) -> bool {
        self.is_retryable() || self.needs_surface_recreate()
    }

    pub fn is_device_lost(&self) -> bool {
        matches!(self.kind, GpuErrorKind::DeviceLost)
    }

    pub fn invalid_size(width: i32, height: i32) -> Self {
        Self::new(
            GpuErrorKind::InvalidSize,
            "validate size",
            format!("invalid size {width}x{height}"),
        )
    }

    pub fn surface_lost(operation: &str) -> Self {
        Self::new(
            GpuErrorKind::SurfaceLost,
            operation,
            "surface lost; recreate the wgpu surface from SurfaceHolder",
        )
    }

    pub fn surface_outdated(operation: &str) -> Self {
        Self::new(
            GpuErrorKind::SurfaceOutdated,
            operation,
            "surface outdated; reconfigure and retry",
        )
    }

    pub fn surface_timeout(operation: &str) -> Self {
        Self::new(
            GpuErrorKind::SurfaceTimeout,
            operation,
            "surface timeout; skip frame",
        )
    }
}

/// Result of submitting one recorded frame.
///
/// `Skipped` means the surface was temporarily unavailable (outdated after its
/// retry, timeout, occluded or lost): the frame's commands are dropped, but the
/// renderer stays healthy and the caller still answers with a frame reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    Presented,
    Skipped,
    Failed,
}

impl FrameOutcome {
    /// True when the frame was presented or intentionally skipped; only
    /// [`FrameOutcome::Failed`] must tear the renderer down.
    pub fn is_fatal(self) -> bool {
        matches!(self, FrameOutcome::Failed)
    }
}

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.operation, self.message)
    }
}

impl std::error::Error for GpuError {}
