//! Word documents to PDF, with a report that says whether anything in the document is missing
//! from the PDF.
//!
//! The layout is `docxide-pdf`'s. What this crate adds is the check: `docxdown` reads the source,
//! `pdfdown` reads the PDF back, and the two are compared by their letters and digits and by the
//! shapes of their pictures. The source is read before the engine sees it, and a document the
//! reader refuses is not converted. Nothing here depends on Node.

mod check;
mod engine;
mod error;
mod gate;
mod options;
mod report;

pub use docxdown::Limits;
pub use error::Error;
pub use options::{Options, Revisions};
pub use report::{MissingCharacter, MissingFont, PictureCheck, Report, TextCheck};

/// A PDF nobody has checked against its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unchecked {
  pub pdf: Vec<u8>,
  /// The font faces the document asks for that were not found.
  pub fonts: Vec<MissingFont>,
}

/// A PDF, and what the check found when it held the PDF against its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
  pub pdf: Vec<u8>,
  /// The pages of the PDF; 0 when the PDF could not be read back, which the report says.
  pub pages: u32,
  pub report: Report,
}

/// Converts a Word document and checks the result against it. The PDF is returned whether or
/// not the check passes: `report.complete` says whether everything Word would print is in it,
/// and `report.reasons` says what is not.
///
/// The source is read before the engine sees it. An error means no PDF: the bytes are not a
/// Word document ([`Error::NotDocx`]), the document is past one of the reader's bounds or holds
/// a picture that cannot be trusted ([`Error::Refused`]), or the engine panicked
/// ([`Error::Engine`]). A conversion runs to its end once started.
pub fn convert(docx: &[u8], options: &Options) -> Result<Converted, Error> {
  let admitted = gate::admit(docx, options)?;
  let rendered = engine::render(docx, &options.engine)?;
  let (pages, report) = check::run(&admitted, &rendered.pdf, rendered.fonts);
  Ok(Converted {
    pdf: rendered.pdf,
    pages,
    report,
  })
}

/// Converts a Word document without checking the result against it: the PDF, and the fonts
/// that were not found. The source is read first all the same, and refused as [`convert`]
/// refuses it. What is skipped is reading the PDF back: nothing says whether it holds
/// everything the document does.
pub fn convert_unchecked(docx: &[u8], options: &Options) -> Result<Unchecked, Error> {
  gate::admit(docx, options)?;
  let rendered = engine::render(docx, &options.engine)?;
  Ok(Unchecked {
    pdf: rendered.pdf,
    fonts: rendered.fonts,
  })
}
