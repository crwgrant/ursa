use core::ffi::CStr;

use crate::error::from_result;
use crate::ffi;

/// Full library version, such as `"1.0.2"`. Never includes a `-dev` suffix on a release build.
pub fn version() -> &'static str {
    unsafe {
        let ptr = ffi::ghostty_version();
        if ptr.is_null() {
            return "unknown";
        }
        CStr::from_ptr(ptr).to_str().unwrap_or("unknown")
    }
}

pub fn version_major() -> usize {
    query_usize(ffi::BUILD_INFO_VERSION_MAJOR)
}

pub fn version_minor() -> usize {
    query_usize(ffi::BUILD_INFO_VERSION_MINOR)
}

pub fn version_patch() -> usize {
    query_usize(ffi::BUILD_INFO_VERSION_PATCH)
}

/// Pre-release label such as `"dev"`. Empty on a release.
pub fn version_pre() -> &'static str {
    query_string(ffi::BUILD_INFO_VERSION_PRE)
}

fn query_usize(kind: i32) -> usize {
    let mut out = 0usize;
    match from_result(unsafe { ffi::ghostty_build_info(kind, core::ptr::from_mut(&mut out).cast()) }) {
        Ok(()) => out,
        Err(_) => 0,
    }
}

fn query_string(kind: i32) -> &'static str {
    let mut out = ffi::GhosttyString::default();
    if from_result(unsafe { ffi::ghostty_build_info(kind, core::ptr::from_mut(&mut out).cast()) }).is_err() {
        return "";
    }
    if out.ptr.is_null() || out.len == 0 {
        return "";
    }
    unsafe { core::str::from_utf8(core::slice::from_raw_parts(out.ptr, out.len)).unwrap_or("") }
}
