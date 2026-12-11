//! The check: is everything Word would print from a document also in the PDF made from it?
//!
//! `docxdown` has read the source already, before the engine ran, and `pdfdown` reads the PDF.
//! The text is compared as counts of letters and digits, and each bitmap picture the source
//! uses is matched to a picture the PDF paints, by shape. The check is this crate's own, so it
//! holds whatever the engine does.

mod pictures;
mod source;
mod text;

use crate::gate::Admitted;
use crate::report::{MissingFont, PictureCheck, Report, TextCheck};
use pictures::Painted;
use source::Expected;
use text::Counts;

/// What a PDF prints and paints.
#[derive(Debug, Default)]
struct Printed {
  pages: u32,
  text: Counts,
  /// Every picture painted, once for each time one is.
  painted: Vec<Painted>,
}

fn count(items: usize) -> u32 {
  u32::try_from(items).unwrap_or(u32::MAX)
}

/// Reads back what `pdf` holds: the text of every page, and the box of every picture a page
/// paints, pictures inside forms included.
fn printed(pdf: &[u8]) -> Result<Printed, String> {
  let document = pdfdown::load(pdf).map_err(|error| error.to_string())?;
  let pages = pdfdown::layout::extract_layout(&document);
  let mut printed = Printed {
    pages: count(pages.len()),
    ..Printed::default()
  };
  for page in &pages {
    for line in &page.lines {
      printed.text.add(&line.text);
    }
    for image in &page.images {
      let (width, height) = ((image.x1 - image.x0).abs(), (image.y1 - image.y0).abs());
      if width > 0.0 && height > 0.0 {
        printed.painted.push(Painted {
          page: page.page,
          shape: width / height,
        });
      }
    }
  }
  Ok(printed)
}

/// Holds `pdf` against the source it was made from, which was read before the engine ran: the
/// PDF's page count, and the report.
pub(crate) fn run(admitted: &Admitted, pdf: &[u8], fonts: Vec<MissingFont>) -> (u32, Report) {
  let mut reasons = Vec::new();
  let printed = printed(pdf).unwrap_or_else(|error| {
    reasons.push(format!("the PDF could not be read for the check: {error}"));
    Printed::default()
  });
  let document = &admitted.document;
  let mut report = Report {
    complete: false,
    reasons,
    text: TextCheck::default(),
    pictures: PictureCheck::default(),
    fonts,
    recorded_pages: document.props.pages,
    warnings: Vec::new(),
  };
  // With the PDF unread there is nothing to compare.
  if report.reasons.is_empty() {
    let Expected {
      mut text,
      pictures,
      unchecked,
      linked,
    } = source::expected(document, printed.pages);
    // Printed as markup, a page holds the deleted text beside the inserted, so the text
    // expected is, for each character, the larger of its counts in the two readings.
    if let Some(before) = &admitted.before {
      text = text.larger(&source::expected(before, printed.pages).text);
    }
    let missing_characters = text.lacking(&printed.text);
    report.text = TextCheck {
      expected: text.total(),
      missing: missing_characters
        .iter()
        .fold(0u32, |total, missing| total.saturating_add(missing.count)),
      missing_characters,
    };
    report.pictures = PictureCheck {
      expected: count(pictures.len()),
      matched: pictures::matched(&pictures, &printed.painted),
      unchecked,
      linked,
    };
    report.reasons.extend(
      document
        .warnings
        .iter()
        .map(|warning| format!("the reader left something out: {warning}")),
    );
    let (text, pictures) = (&report.text, report.pictures);
    if text.missing > 0 {
      report.reasons.push(format!(
        "letters and digits missing from the PDF: {} of {}",
        text.missing, text.expected
      ));
    }
    if pictures.matched < pictures.expected {
      report.reasons.push(format!(
        "pictures not found in the PDF: {} of {}",
        pictures.expected - pictures.matched,
        pictures.expected
      ));
    }
    if pictures.unchecked > 0 {
      report.reasons.push(format!(
        "pictures that could not be checked: {}",
        pictures.unchecked
      ));
    }
    if pictures.linked > 0 {
      report.warnings.push(format!(
        "linked pictures not in the file: {}",
        pictures.linked
      ));
    }
  }
  report.complete = report.reasons.is_empty();
  (printed.pages, report)
}
