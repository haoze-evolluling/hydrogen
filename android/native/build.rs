use gl_generator::{Api, Fallbacks, Profile, Registry, StaticGenerator};
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }
    let path =
        PathBuf::from(env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR")).join("gles.rs");
    let mut bindings = Vec::new();
    Registry::new(Api::Gles2, (3, 0), Profile::Core, Fallbacks::None, [])
        .write_bindings(StaticGenerator, &mut bindings)
        .expect("generate GLES 3.0 bindings");
    // gl_generator predates Rust 2024's requirement for unsafe extern blocks.
    let bindings = String::from_utf8(bindings).expect("GLES bindings are UTF-8");
    let bindings = bindings.replace("extern \"system\" {", "unsafe extern \"system\" {");
    fs::write(path, bindings).expect("write GLES bindings");
    println!("cargo:rustc-link-lib=GLESv3");
    println!("cargo:rustc-link-lib=log");
}
