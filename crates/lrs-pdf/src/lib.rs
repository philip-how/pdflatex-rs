//! A direct PDF 1.7 writer with TrueType CID font embedding.

pub mod subset;

pub use writer::{PdfCache, PdfMetadata, PdfOptions, write_pdf, write_pdf_cached};

mod writer;
