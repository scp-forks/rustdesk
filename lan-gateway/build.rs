use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn main() -> Result<(), Box<dyn Error>> {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return Ok(());
    }

    let manifest_directory =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").ok_or("CARGO_MANIFEST_DIR is not set")?);
    let output_directory = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?);
    let source = manifest_directory.join("macos/RustDeskLANMenu.m");
    let object = output_directory.join("RustDeskLANMenu.o");
    let archive = output_directory.join("librustdesk_lan_menu.a");
    let module_cache = output_directory.join("clang-module-cache");
    fs::create_dir_all(&module_cache)?;

    let target_architecture = match env::var("CARGO_CFG_TARGET_ARCH")?.as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        architecture => {
            return Err(format!("unsupported macOS architecture: {architecture}").into())
        }
    };

    let compile_status = Command::new("xcrun")
        .args([
            "clang",
            "-fobjc-arc",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-arch",
            target_architecture,
            "-c",
        ])
        .arg(&source)
        .arg("-o")
        .arg(&object)
        .env("CLANG_MODULE_CACHE_PATH", &module_cache)
        .status()?;
    if !compile_status.success() {
        return Err("failed to compile the native menu-bar controller".into());
    }

    let archive_status = Command::new("xcrun")
        .args(["ar", "crs"])
        .arg(&archive)
        .arg(&object)
        .status()?;
    if !archive_status.success() {
        return Err("failed to archive the native menu-bar controller".into());
    }

    println!("cargo:rerun-if-changed={}", source.display());
    println!(
        "cargo:rustc-link-search=native={}",
        output_directory.display()
    );
    println!("cargo:rustc-link-lib=static=rustdesk_lan_menu");
    println!("cargo:rustc-link-lib=framework=AppKit");
    Ok(())
}
