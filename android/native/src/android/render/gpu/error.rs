use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GpuErrorKind {
    InvalidSize,
    InvalidHandle,
    SurfaceLost,
    SurfaceOutdated,
    SurfaceTimeout,
    SurfaceOccluded,
    SurfaceValidation,
    OutOfMemory,
    DeviceCreation,
    Validation,
    Unsupported,
    #[cfg(debug_assertions)]
    Other,
}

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

    pub fn is_retryable(&self) -> bool {
        matches!(
            self.kind,
            GpuErrorKind::SurfaceOutdated
                | GpuErrorKind::SurfaceTimeout
                | GpuErrorKind::SurfaceOccluded
        )
    }

    #[cfg(debug_assertions)]
    pub fn needs_surface_recreate(&self) -> bool {
        matches!(self.kind, GpuErrorKind::SurfaceLost)
    }

    pub fn is_surface_skip(&self) -> bool {
        self.is_retryable() || matches!(self.kind, GpuErrorKind::SurfaceLost)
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameOutcome {
    Presented,
    Skipped,
    Failed,
}

impl FrameOutcome {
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
