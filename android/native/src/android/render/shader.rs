#![allow(dead_code)]

use super::gl;
use crate::geometry::Size;
use jni::JNIEnv;
use jni::objects::JObject;
use std::ffi::{CString, c_char, c_int};
use std::ptr;

unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, message: *const c_char) -> c_int;
    pub(super) fn erff(x: f32) -> f32;
}

pub fn log(error: bool, message: &str) {
    if let Ok(message) = CString::new(message) {
        // The Android logger copies the supplied C strings before returning.
        unsafe {
            __android_log_write(
                if error { 6 } else { 4 },
                c"HydrogenGL".as_ptr(),
                message.as_ptr(),
            )
        };
    }
}

fn compile(name: &str, kind: u32, source: &str, defines: &str) -> Option<u32> {
    let source = CString::new(format!("#version 300 es\n{defines}{source}")).ok()?;
    unsafe {
        let shader = gl::CreateShader(kind);
        gl::ShaderSource(shader, 1, &source.as_ptr(), ptr::null());
        gl::CompileShader(shader);
        let mut ok = 0;
        gl::GetShaderiv(shader, gl::COMPILE_STATUS, &mut ok);
        if ok != 0 {
            return Some(shader);
        }
        let mut info = [0u8; 2048];
        let mut length = 0;
        gl::GetShaderInfoLog(
            shader,
            info.len() as i32,
            &mut length,
            info.as_mut_ptr().cast(),
        );
        log(
            true,
            &format!(
                "{name} shader: {}",
                String::from_utf8_lossy(&info[..length as usize])
            ),
        );
        gl::DeleteShader(shader);
    }
    None
}

pub fn program(name: &str, vertex: &str, fragment: &str, defines: &str) -> Option<u32> {
    let vs = compile(name, gl::VERTEX_SHADER, vertex, defines)?;
    let Some(fs) = compile(name, gl::FRAGMENT_SHADER, fragment, defines) else {
        unsafe { gl::DeleteShader(vs) };
        return None;
    };
    unsafe {
        let program = gl::CreateProgram();
        gl::AttachShader(program, vs);
        gl::AttachShader(program, fs);
        gl::LinkProgram(program);
        gl::DeleteShader(vs);
        gl::DeleteShader(fs);
        let mut ok = 0;
        gl::GetProgramiv(program, gl::LINK_STATUS, &mut ok);
        if ok != 0 {
            return Some(program);
        }
        let mut info = [0u8; 2048];
        let mut length = 0;
        gl::GetProgramInfoLog(
            program,
            info.len() as i32,
            &mut length,
            info.as_mut_ptr().cast(),
        );
        log(
            true,
            &format!(
                "{name} link: {}",
                String::from_utf8_lossy(&info[..length as usize])
            ),
        );
        gl::DeleteProgram(program);
    }
    None
}

pub fn style_defines(floats: &[(&str, f32)], colors: &[(&str, u32)]) -> String {
    use std::fmt::Write;
    let mut defines = String::new();
    for &(name, value) in floats {
        writeln!(defines, "#define {name} {value:?}").expect("write shader source");
    }
    for &(name, rgb) in colors {
        let [r, g, b] = [16, 8, 0].map(|shift| (rgb >> shift) & 255);
        writeln!(
            defines,
            "#define {name} (vec3({r}.0, {g}.0, {b}.0) / 255.0)"
        )
        .expect("write shader source");
    }
    defines
}

pub fn uniform(program: u32, name: &std::ffi::CStr) -> i32 {
    unsafe { gl::GetUniformLocation(program, name.as_ptr()) }
}

pub fn new_texture() -> u32 {
    let mut texture = 0;
    unsafe {
        gl::GenTextures(1, &mut texture);
        gl::BindTexture(gl::TEXTURE_2D, texture);
        for (key, value) in [
            (gl::TEXTURE_MIN_FILTER, gl::LINEAR),
            (gl::TEXTURE_MAG_FILTER, gl::LINEAR),
            (gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE),
            (gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE),
        ] {
            gl::TexParameteri(gl::TEXTURE_2D, key, value as i32);
        }
    }
    texture
}

pub fn delete_textures(ids: &[u32]) {
    unsafe { gl::DeleteTextures(ids.len() as i32, ids.as_ptr()) };
}

pub fn check(operation: &str) -> bool {
    let error = unsafe { gl::GetError() };
    if error == gl::NO_ERROR {
        return true;
    }
    log(true, &format!("{operation}: GL error 0x{error:x}"));
    false
}

pub fn texture_rgba(size: Size, stride: usize, pixels: &[u8]) -> u32 {
    let id = new_texture();
    unsafe {
        gl::PixelStorei(gl::UNPACK_ROW_LENGTH, (stride / 4) as i32);
        gl::TexImage2D(
            gl::TEXTURE_2D,
            0,
            gl::RGBA8 as i32,
            size.width,
            size.height,
            0,
            gl::RGBA,
            gl::UNSIGNED_BYTE,
            pixels.as_ptr().cast(),
        );
        gl::PixelStorei(gl::UNPACK_ROW_LENGTH, 0);
    }
    id
}

pub fn upload_bitmap(env: &JNIEnv<'_>, bitmap: &JObject<'_>) -> u32 {
    if bitmap.is_null() {
        return 0;
    }
    super::super::bitmap::with_rgba(env, bitmap, |w, h, stride, pixels| {
        texture_rgba(
            Size {
                width: w as i32,
                height: h as i32,
            },
            stride,
            pixels,
        )
    })
    .unwrap_or(0)
}

pub const PANEL_VERTEX: &str = include_str!("shaders/panel.vert");
