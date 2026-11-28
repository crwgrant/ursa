use std::env;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let target = env::var("TARGET").expect("TARGET is set by Cargo");
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env_abi = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    let vendor = manifest_dir.join("vendor").join(&target);
    let lib_name = static_lib_filename(&os, &env_abi);
    let lib_path = vendor.join(lib_name);

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", vendor.display());
    println!("cargo:rerun-if-changed={}", lib_path.display());

    if !lib_path.is_file() {
        panic!(
            "missing libghostty-vt static library for {target}\n\
             expected: {lib_path}\n\
             copy the library into crates/ghostty-vt/vendor/{target}/\n\
             unix:    libghostty-vt.a\n\
             windows: ghostty-vt-static.lib",
            lib_path = lib_path.display(),
        );
    }

    println!("cargo:rustc-link-search=native={}", vendor.display());
    println!("cargo:rustc-link-lib=static={}", static_lib_link_name(&os));
    emit_system_libs(&os, &env_abi);
}

fn static_lib_filename(os: &str, _env_abi: &str) -> &'static str {
    if os == "windows" {
        "ghostty-vt-static.lib"
    } else {
        "libghostty-vt.a"
    }
}

fn static_lib_link_name(os: &str) -> &'static str {
    if os == "windows" {
        "ghostty-vt-static"
    } else {
        "ghostty-vt"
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
