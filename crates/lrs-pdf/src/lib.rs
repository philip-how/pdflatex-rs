//! A direct PDF 1.7 writer with TrueType CID font embedding.

pub mod subset;

pub use writer::{write_pdf, PdfMetadata, PdfOptions};

mod writer;
