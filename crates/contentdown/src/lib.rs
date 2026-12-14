//! Structured content from pages of positioned text.
//!
//! A page here is a set of words with their boxes and the lines they form. A format crate turns
//! its own document into such pages (a PDF's glyphs, recognized text, a sheet laid out as a page)
//! and this crate reads them: `words` builds lines from words, `invoice` extracts invoice
//! fields from the pages or from e-invoice XML that travelled with the document, `paper`
//! names the standard paper size a page is nearest to, `rulings` joins the pieces of the
//! lines a page draws, and `tables` reads the tables on a page from where its words stand and
//! from those lines.
//!
//! Four modules serve the format crates on the way in and on the way out: `document` is the
//! model of a flow of text and sets it on pages, `flow` sets text by estimate for a format that
//! records no line breaks, `counting` writes a list's numbers, and `markdown` holds how text is
//! escaped and emphasis spelled.
//!
//! Nothing here opens a file or knows a document format. It reads pages and returns data.

pub mod counting;
pub mod document;
pub mod flow;
pub mod invoice;
mod layout;
pub mod markdown;
mod paper;
mod rulings;
pub mod tables;
mod words;

pub use layout::{PageLayout, PlacedImage, Ruling, TextLine, TextSource, TextWord};
pub use paper::{PaperSize, paper_neighbors, paper_size};
pub use rulings::{RULING_JOIN, join_rulings};
pub use words::{FontMeta, Word, words_to_lines, words_to_lines_indexed};
