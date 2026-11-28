use crate::ffi;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    OutOfMemory,
    InvalidValue,
    OutOfSpace { required: usize },
    IoError,
    LimitExceeded,
    Rejected,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutOfMemory => write!(f, "out of memory"),
            Self::InvalidValue => write!(f, "invalid value"),
            Self::OutOfSpace { required } => write!(f, "out of space, {required} bytes required"),
            Self::IoError => write!(f, "external IO error"),
            Self::LimitExceeded => write!(f, "encoded input exceeded configured limit"),
            Self::Rejected => write!(f, "operation rejected"),
        }
    }
}

impl std::error::Error for Error {}

pub(crate) fn from_result(code: i32) -> Result<()> {
    match code {
        ffi::SUCCESS => Ok(()),
        ffi::OUT_OF_MEMORY => Err(Error::OutOfMemory),
        ffi::OUT_OF_SPACE => Err(Error::OutOfSpace { required: 0 }),
        ffi::IO_ERROR => Err(Error::IoError),
        ffi::REJECTED => Err(Error::Rejected),
        ffi::LIMIT_EXCEEDED => Err(Error::LimitExceeded),
        _ => Err(Error::InvalidValue),
    }
}

pub(crate) fn from_optional_result<T>(code: i32, v: T) -> Result<Option<T>> {
    match code {
        ffi::SUCCESS => Ok(Some(v)),
        ffi::OUT_OF_MEMORY => Err(Error::OutOfMemory),
        ffi::OUT_OF_SPACE => Err(Error::OutOfSpace { required: 0 }),
        ffi::NO_VALUE => Ok(None),
        ffi::IO_ERROR => Err(Error::IoError),
        ffi::REJECTED => Err(Error::Rejected),
        ffi::LIMIT_EXCEEDED => Err(Error::LimitExceeded),
        _ => Err(Error::InvalidValue),
    }
}

pub(crate) fn from_result_with_len(code: i32, len: usize) -> Result<usize> {
    match code {
        ffi::SUCCESS => Ok(len),
        ffi::OUT_OF_MEMORY => Err(Error::OutOfMemory),
        ffi::OUT_OF_SPACE => Err(Error::OutOfSpace { required: len }),
        ffi::IO_ERROR => Err(Error::IoError),
        ffi::REJECTED => Err(Error::Rejected),
        ffi::LIMIT_EXCEEDED => Err(Error::LimitExceeded),
        _ => Err(Error::InvalidValue),
    }
}

pub(crate) fn copy_alloced(ptr: *mut u8, len: usize) -> Vec<u8> {
    if ptr.is_null() || len == 0 {
        unsafe { ffi::ghostty_free(core::ptr::null(), ptr, len) };
        return Vec::new();
    }
    let bytes = unsafe { core::slice::from_raw_parts(ptr, len) }.to_vec();
    unsafe { ffi::ghostty_free(core::ptr::null(), ptr, len) };
    bytes
}
