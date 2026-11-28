//! Manual `libghostty-vt` C ABI.
//!
//! Layouts follow the public headers (`<ghostty/vt.h>`). Opaque handles are
//! zero-sized and `!Send` / `!Sync` because a terminal is not safe to share or
//! move across threads while in use.

use core::ffi::c_void;
use core::marker::{PhantomData, PhantomPinned};
use core::mem::{self, MaybeUninit};
use core::ptr;

/// Result codes from libghostty-vt. Errors are negative.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Result {
    Success = 0,
    OutOfMemory = -1,
    InvalidValue = -2,
    OutOfSpace = -3,
    NoValue = -4,
    IoError = -5,
    LimitExceeded = -6,
    Rejected = -7,
    Unsupported = -8,
}

impl Result {
    #[inline]
    pub const fn is_ok(self) -> bool {
        matches!(self, Self::Success)
    }
}

/// Opaque terminal object. Never constructed in Rust.
#[repr(C)]
pub struct TerminalImpl {
    _data: [u8; 0],
    _marker: PhantomData<(*mut u8, PhantomPinned)>,
}

/// Opaque handle: `struct GhosttyTerminalImpl *`.
pub type Terminal = *mut TerminalImpl;

/// Function table for a custom allocator. `alloc` and `free` are required.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AllocatorVtable {
    pub alloc: Option<unsafe extern "C" fn(ctx: *mut c_void, len: usize, alignment: u8, ret_addr: usize) -> *mut c_void>,
    pub resize: Option<
        unsafe extern "C" fn(
            ctx: *mut c_void,
            memory: *mut c_void,
            memory_len: usize,
            alignment: u8,
            new_len: usize,
            ret_addr: usize,
        ) -> bool,
    >,
    pub remap: Option<
        unsafe extern "C" fn(
            ctx: *mut c_void,
            memory: *mut c_void,
            memory_len: usize,
            alignment: u8,
            new_len: usize,
            ret_addr: usize,
        ) -> *mut c_void,
    >,
    pub free:
        Option<unsafe extern "C" fn(ctx: *mut c_void, memory: *mut c_void, memory_len: usize, alignment: u8, ret_addr: usize)>,
    pub reserved: [*mut c_void; 4],
}

/// Custom allocator. Pass null to `ghostty_terminal_new` for the default.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Allocator {
    pub ctx: *mut c_void,
    pub vtable: *const AllocatorVtable,
}

/// ABI-versioned memory-usage query (`GhosttyTerminalMemoryUsage`).
///
/// Set [`Self::size`] to `size_of::<Self>()` before passing this to the C API.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct MemoryUsage {
    pub size: usize,
    pub compression_supported: bool,
    pub primary_pages: u64,
    pub primary_virtual_bytes: u64,
    pub primary_resident_bytes: u64,
    pub primary_compressed_pages: u64,
    pub primary_compressed_bytes: u64,
    pub primary_image_bytes: u64,
    pub alternate_pages: u64,
    pub alternate_virtual_bytes: u64,
    pub alternate_resident_bytes: u64,
    pub alternate_compressed_pages: u64,
    pub alternate_compressed_bytes: u64,
    pub alternate_image_bytes: u64,
}

impl MemoryUsage {
    /// Zero the struct and set `size` to this binding's layout.
    #[inline]
    pub fn new() -> Self {
        sized_init()
    }
}

impl Default for MemoryUsage {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

/// Zero `T` and write `size_of::<T>()` into its leading `size: usize` field.
///
/// This is the language-binding form of `GHOSTTY_INIT_SIZED()`.
#[inline]
pub fn sized_init<T>() -> T {
    unsafe {
        let mut value = MaybeUninit::<T>::zeroed();
        ptr::write(value.as_mut_ptr().cast::<usize>(), mem::size_of::<T>());
        value.assume_init()
    }
}

unsafe extern "C" {
    pub fn ghostty_terminal_new(allocator: *const Allocator, terminal: *mut Terminal, cols: u16, rows: u16) -> Result;
    pub fn ghostty_terminal_vt_write(terminal: Terminal, data: *const u8, len: usize);
    pub fn ghostty_terminal_free(terminal: Terminal);
}
