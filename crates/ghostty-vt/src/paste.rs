use crate::{
    error::{Result, from_result_with_len},
    ffi,
};

pub fn encode(data: &mut [u8], bracketed: bool, buf: &mut [u8]) -> Result<usize> {
    let mut written = 0usize;
    let result =
        unsafe { ffi::ghostty_paste_encode(data.as_mut_ptr(), data.len(), bracketed, buf.as_mut_ptr(), buf.len(), &mut written) };
    from_result_with_len(result, written)
}
