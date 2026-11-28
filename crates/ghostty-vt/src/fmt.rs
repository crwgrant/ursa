/// Output format for selection / screen formatting.
#[repr(i32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Plain = 0,
    Vt = 1,
    Html = 2,
}
