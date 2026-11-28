use crate::{
    error::{Result, from_result},
    ffi,
    terminal::Terminal,
};

pub struct Decoder<'r> {
    raw: ffi::SnapshotDecoder,
    _buf: core::marker::PhantomData<&'r [u8]>,
}

impl<'r> Decoder<'r> {
    pub fn new_buf(buf: &'r [u8]) -> Result<Self> {
        let mut raw = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_snapshot_decoder_new_buf(core::ptr::null(), &mut raw, buf.as_ptr(), buf.len()) })?;
        Ok(Self {
            raw,
            _buf: core::marker::PhantomData,
        })
    }

    pub fn decode(self) -> Result<Terminal> {
        let mut raw = core::ptr::null_mut();
        from_result(unsafe { ffi::ghostty_snapshot_decoder_decode(self.raw, &mut raw) })?;
        unsafe { Terminal::from_raw(raw) }
    }
}

impl Drop for Decoder<'_> {
    fn drop(&mut self) {
        unsafe { ffi::ghostty_snapshot_decoder_free(self.raw) };
    }
}
