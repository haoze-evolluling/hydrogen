//! WGSL shader assembly: labelled modules, error-scope capture and the
//! replacement for the old GLSL `style_defines` preprocessor text.

use super::log_error;
use super::surface::block_on;

pub use crate::wgsl::{wgsl_consts, with_consts};

/// Create a WGSL shader module under a validation error scope. A broken
/// shader is logged with its label and returns None (never panics).
pub fn create_module(
    device: &wgpu::Device,
    label: &str,
    source: &str,
) -> Option<wgpu::ShaderModule> {
    let guard = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.to_owned().into()),
    });
    let error = block_on(guard.pop());
    if let Some(error) = error {
        log_error(&format!("shader {label}: {error}"));
        let info = block_on(module.get_compilation_info());
        for message in &info.messages {
            log_error(&format!("shader {label}: {}", message.message));
        }
        return None;
    }
    let info = block_on(module.get_compilation_info());
    let mut has_error = false;
    for message in &info.messages {
        if message.message_type == wgpu::CompilationMessageType::Error {
            has_error = true;
            log_error(&format!("shader {label}: {}", message.message));
        } else {
            super::log(&format!("shader {label}: {}", message.message));
        }
    }
    if has_error {
        return None;
    }
    Some(module)
}

/// Assemble a body with the generated theme constants and create its module.
#[cfg(debug_assertions)]
pub fn create_themed_module(
    device: &wgpu::Device,
    label: &str,
    source: &str,
    floats: &[(&str, f32)],
    colors: &[(&str, u32)],
) -> Option<wgpu::ShaderModule> {
    let consts = wgsl_consts(floats, colors);
    create_module(device, label, &with_consts(&consts, source))
}

/// Convenience for tests: parse generated WGSL with naga (the same parser wgpu
/// uses) without needing a device.
#[cfg(debug_assertions)]
pub fn validate_wgsl(source: &str) -> Result<(), String> {
    wgpu::naga::front::wgsl::parse_str(source)
        .map(|_| ())
        .map_err(|error| error.emit_to_string(source))
}
