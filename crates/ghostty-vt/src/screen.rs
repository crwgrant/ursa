use core::marker::PhantomData;
use core::mem::MaybeUninit;

use crate::{
    error::{Result, from_result, from_result_with_len},
    ffi,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell(pub(crate) ffi::Cell);

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellWide {
    Narrow = 0,
    Wide = 1,
    SpacerTail = 2,
    SpacerHead = 3,
}

impl Cell {
    fn get<T>(&self, tag: i32) -> Result<T> {
        let mut value = MaybeUninit::<T>::zeroed();
        from_result(unsafe { ffi::ghostty_cell_get(self.0, tag, value.as_mut_ptr().cast()) })?;
        Ok(unsafe { value.assume_init() })
    }

    pub fn wide(self) -> Result<CellWide> {
        match self.get::<i32>(ffi::CELL_WIDE)? {
            0 => Ok(CellWide::Narrow),
            1 => Ok(CellWide::Wide),
            2 => Ok(CellWide::SpacerTail),
            3 => Ok(CellWide::SpacerHead),
            _ => Err(crate::Error::InvalidValue),
        }
    }

    pub fn has_hyperlink(self) -> Result<bool> {
        self.get(ffi::CELL_HAS_HYPERLINK)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row(pub(crate) ffi::Row);

impl Row {
    pub fn is_wrapped(self) -> Result<bool> {
        let mut value = MaybeUninit::<bool>::zeroed();
        from_result(unsafe { ffi::ghostty_row_get(self.0, ffi::ROW_WRAP, value.as_mut_ptr().cast()) })?;
        Ok(unsafe { value.assume_init() })
    }
}

#[derive(Clone, Debug)]
pub struct GridRef<'t> {
    pub(crate) inner: ffi::GridRef,
    pub(crate) _phan: PhantomData<&'t ffi::TerminalImpl>,
}

impl GridRef<'_> {
    pub(crate) unsafe fn from_raw(inner: ffi::GridRef) -> Self {
        Self {
            inner,
            _phan: PhantomData,
        }
    }

    pub fn hyperlink_uri(&self, buf: &mut [u8]) -> Result<usize> {
        let mut len = 0;
        let result = unsafe {
            ffi::ghostty_grid_ref_hyperlink_uri(core::ptr::from_ref(&self.inner), buf.as_mut_ptr(), buf.len(), &mut len)
        };
        from_result_with_len(result, len)
    }
}
