//! A direct PDF 1.7 writer with TrueType CID font embedding.

pub mod subset;

pub use writer::{write_pdf, write_pdf_cached, PdfCache, PdfMetadata, PdfOptions};

mod writer;
