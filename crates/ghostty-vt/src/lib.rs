//! Thin safe wrapper around `libghostty-vt`.
//!
//! A [`Terminal`] owns a `GhosttyTerminal` handle and frees it on drop.
//! The type is `!Send` and `!Sync`: libghostty-vt requires all access to one
//! terminal to be serialized on a single thread.

mod ffi;

use core::ptr;

pub use ffi::{Allocator, AllocatorVtable, MemoryUsage, Result as FfiResult, sized_init};

/// Failed to create or configure a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Error {
    pub result: FfiResult,
}

/// Owned terminal emulator. Wraps `ghostty_terminal_*`.
pub struct Terminal {
    raw: ffi::Terminal,
}

impl Terminal {
    /// Create an 80×24 terminal with the library default allocator.
    #[inline]
    pub fn new() -> core::result::Result<Self, Error> {
        Self::with_size(80, 24)
    }

    /// Create a terminal of `cols`×`rows` cells.
    #[inline]
    pub fn with_size(cols: u16, rows: u16) -> core::result::Result<Self, Error> {
        let mut raw: ffi::Terminal = ptr::null_mut();
        let result = unsafe { ffi::ghostty_terminal_new(ptr::null(), &mut raw, cols, rows) };
        if result.is_ok() && !raw.is_null() {
            Ok(Self { raw })
        } else {
            Err(Error { result })
        }
    }

    /// Feed VT bytes into the parser. Never fails; malformed input is ignored.
    #[inline]
    pub fn vt_write(&mut self, data: &[u8]) {
        unsafe {
            ffi::ghostty_terminal_vt_write(self.raw, data.as_ptr(), data.len());
        }
    }

    #[inline]
    pub fn as_raw(&self) -> ffi::Terminal {
        self.raw
    }
}

impl Drop for Terminal {
    #[inline]
    fn drop(&mut self) {
        unsafe {
            ffi::ghostty_terminal_free(self.raw);
        }
        self.raw = ptr::null_mut();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::mem;

    #[test]
    fn memory_usage_size_field_matches_layout() {
        let usage = MemoryUsage::new();
        assert_eq!(usage.size, mem::size_of::<MemoryUsage>());
        assert!(!usage.compression_supported);
        assert_eq!(usage.primary_pages, 0);
    }

    #[test]
    fn terminal_lifecycle() {
        let mut terminal = Terminal::with_size(80, 24).expect("ghostty_terminal_new");
        terminal.vt_write(b"Hello, \x1b[1;32mworld\x1b[0m!\r\n");
    }
}
