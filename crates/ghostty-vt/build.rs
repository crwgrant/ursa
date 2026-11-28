use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let target = env::var("TARGET").expect("TARGET is set by Cargo");
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env_abi = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    let vendor = manifest_dir.join("vendor").join(&target);
    let lib_name = lib_filename(&os);
    let lib_path = vendor.join(lib_name);

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", vendor.display());
    println!("cargo:rerun-if-changed={}", lib_path.display());
    println!("cargo:rerun-if-changed={}", manifest_dir.join("vendor/VERSION").display());

    if !lib_path.is_file() {
        panic!(
            "missing libghostty-vt for {target}\n\
             expected: {lib_path}\n\
             copy the library into crates/ghostty-vt/vendor/{target}/\n\
             unix:    libghostty-vt.a\n\
             windows: ghostty-vt.lib (import library) and ghostty-vt.dll",
            lib_path = lib_path.display(),
        );
    }

    println!("cargo:rustc-link-search=native={}", vendor.display());
    if os == "windows" {
        let dll = vendor.join("ghostty-vt.dll");
        if !dll.is_file() {
            panic!(
                "missing ghostty-vt.dll for {target}\n\
                 expected: {dll}\n\
                 MSVC links the DLL import library, not ghostty-vt-static.lib",
                dll = dll.display(),
            );
        }
        println!("cargo:rerun-if-changed={}", dll.display());
        println!("cargo:rustc-link-lib=dylib=ghostty-vt");
        copy_windows_runtime(&vendor);
    } else {
        println!("cargo:rustc-link-lib=static=ghostty-vt");
    }
    emit_system_libs(&os, &env_abi);
}

fn lib_filename(os: &str) -> &'static str {
    if os == "windows" {
        "ghostty-vt.lib"
    } else {
        "libghostty-vt.a"
    }
}

fn copy_windows_runtime(vendor: &Path) {
    let dll = vendor.join("ghostty-vt.dll");
    let pdb = vendor.join("ghostty-vt.pdb");
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // OUT_DIR is target/[<triple>/]<profile>/build/<crate>-<hash>/out
    if let Some(profile_dir) = out_dir.ancestors().nth(3) {
        let _ = fs::create_dir_all(profile_dir);
        let _ = fs::copy(&dll, profile_dir.join("ghostty-vt.dll"));
        if pdb.is_file() {
            let _ = fs::copy(&pdb, profile_dir.join("ghostty-vt.pdb"));
        }
    }
}

fn emit_system_libs(os: &str, env_abi: &str) {
    match os {
        "windows" => {
            println!("cargo:rustc-link-lib=ntdll");
            println!("cargo:rustc-link-lib=kernel32");
            if env_abi == "msvc" {
                println!("cargo:rustc-link-lib=dylib=msvcrt");
            }
        }
        "macos" | "ios" => {
            println!("cargo:rustc-link-lib=c++");
        }
        "linux" | "freebsd" | "netbsd" | "openbsd" | "dragonfly" => {
            println!("cargo:rustc-link-lib=stdc++");
            println!("cargo:rustc-link-lib=m");
            println!("cargo:rustc-link-lib=pthread");
            println!("cargo:rustc-link-lib=dl");
        }
        _ => {}
    }
}
