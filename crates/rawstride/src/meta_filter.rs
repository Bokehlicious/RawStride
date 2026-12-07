//! The shell's re-exports of the text and metadata model in `rawstride_core::filter`.

pub use rawstride_core::filter::*;

pub(crate) fn normalized(text: &str) -> String {
    rawstride_core::normalized_text(text)
}
