//! Reading the source before the engine sees it.
//!
//! The engine lays out whatever it is handed. A few kilobytes can make that cost a process: a
//! table nested a thousand deep overflows the stack, which nothing can catch, and a picture
//! whose header claims a hundred thousand pixels each way has the engine set aside memory for
//! all of them. `docxdown` reads within bounds and decodes no picture, so it reads first, and
//! what it refuses is never converted. The check needs the same reading afterwards.
//!
//! This is no proof against a file made to do harm. It judges the pictures the reader finds in
//! the text it reads; a picture of enormous size passes, truthful or padded to look it, unless
//! the caller set a ceiling; and it knows only the ways of failing that were measured. A caller
//! that must survive anything runs conversions in a process of their own.

use docxdown::{Document, DocumentError, Image, MetafileContent, View};

use crate::error::Error;
use crate::options::{Options, Revisions};

/// A source the engine may be handed, as the reader read it.
pub(crate) struct Admitted {
  /// The document as it reads with every tracked change accepted.
  pub document: Document,
  /// The document as it read before its tracked changes, when they are to be printed as
  /// markup: a page then holds the deleted text beside the inserted.
  pub before: Option<Document>,
}

/// More pixels than a byte of a PNG, a JPEG, a GIF, or a BMP holds in any picture someone keeps.
/// Deflate at its best gives a PNG 8,256 one-bit pixels a byte; a JPEG coded the usual way
/// gives a few hundred; a GIF gives 2,731. A header that claims more than this for each byte
/// of its file is turned away.
///
/// The figure is no law of the formats. A run-length BMP that ends before it has set a pixel,
/// and a JPEG coded arithmetically, can claim more and tell the truth, and are turned away
/// with the rest. Nor does it stop much: the bytes counted are the part's, so a header that
/// lies passes once enough padding follows it, and the padding costs nothing in the package.
/// What stops a picture made to exhaust memory is the caller's ceiling, when one is set.
const PIXELS_A_BYTE: u64 = 16_384;

/// What a picture's claim of a size is held to.
enum Held {
  /// A raster format in which so many pixels need so many bytes.
  ItsBytes,
  /// A raster format in which a truthful file can pack any number of pixels into a few bytes:
  /// a solid WebP, a blank fax page in a TIFF.
  ACeilingAlone,
  /// A drawing, or a format the reader does not know: nothing it claims is memory to set aside.
  Nothing,
}

fn held_to(image: &Image) -> Held {
  match (image.metafile, image.mime) {
    // One bitmap in a wrapper is that bitmap, and the size the reader gives it is the bitmap's.
    (Some(MetafileContent::Bitmap { .. }), _) => Held::ItsBytes,
    (Some(MetafileContent::Drawing | MetafileContent::Mixed), _) => Held::Nothing,
    (None, Some("image/png" | "image/jpeg" | "image/gif" | "image/bmp")) => Held::ItsBytes,
    (None, Some("image/webp" | "image/tiff")) => Held::ACeilingAlone,
    (None, _) => Held::Nothing,
  }
}

/// Whether the engine may be handed `image`, and why not when it may not. `ceiling` is the most
/// pixels a picture may claim, when the caller set one.
pub(crate) fn judge(image: &Image, ceiling: Option<u64>) -> Result<(), String> {
  // A linked picture lives outside the file: there are no bytes here to judge.
  if image.linked {
    return Ok(());
  }
  let to_its_bytes = match held_to(image) {
    Held::ItsBytes => true,
    Held::ACeilingAlone => false,
    Held::Nothing => return Ok(()),
  };
  let name = &image.name;
  let (Some(width), Some(height)) = (
    image.width.filter(|width| *width > 0),
    image.height.filter(|height| *height > 0),
  ) else {
    return Err(format!("{name} does not state its size"));
  };
  // Two 32-bit numbers multiply without leaving 64 bits.
  let pixels = u64::from(width) * u64::from(height);
  let bytes = u64::try_from(image.data.len()).unwrap_or(u64::MAX);
  if to_its_bytes && pixels > bytes.saturating_mul(PIXELS_A_BYTE) {
    return Err(format!(
      "{name} claims {width} by {height} pixels in {bytes} bytes"
    ));
  }
  match ceiling {
    Some(ceiling) if pixels > ceiling => Err(format!(
      "limit exceeded: {name} claims {pixels} pixels; the limit is {ceiling}"
    )),
    Some(_) | None => Ok(()),
  }
}

/// Reads one view of the source within the options' bounds, and judges each picture it holds.
fn read(docx: &[u8], view: View, options: &Options) -> Result<Document, Error> {
  let reading = docxdown::Options {
    view,
    limits: options.limits,
  };
  let document = Document::open_with(docx.to_vec(), reading).map_err(refusal)?;
  // The reader holds each picture once, however often the document uses it.
  for image in &document.images {
    judge(image, options.max_picture_pixels).map_err(Error::Refused)?;
  }
  Ok(document)
}

/// The one place the engine looks for a document's body, whatever the package says of it.
const ENGINE_MAIN_PART: &str = "word/document.xml";

/// Whether the engine opens a part of this name for the text in it, without asking the body
/// whether it names one: the notes, the comments, the headers, and the footers.
fn engine_reads_for_text(name: &str) -> bool {
  let Some(file) = name.strip_prefix("word/") else {
    return false;
  };
  matches!(file, "footnotes.xml" | "endnotes.xml" | "comments.xml")
    || ((file.starts_with("header") || file.starts_with("footer"))
      && file.ends_with(".xml")
      && !file.contains('/'))
}

/// The error a reader's refusal becomes.
fn refusal(error: DocumentError) -> Error {
  match error {
    DocumentError::UnsupportedFormat(what) => Error::NotDocx(what),
    DocumentError::Malformed(detail) => Error::NotDocx(detail),
    DocumentError::LimitExceeded(detail) => Error::Refused(format!("limit exceeded: {detail}")),
  }
}

/// Holds the package to what the reader read of it. The reader finds a document's parts by
/// what the package and the body name; the engine opens them by their usual names. A package
/// can make those two different documents, so one that does is refused: the body must be where
/// the engine looks for it, and no part of text may sit in the package unnamed.
fn same_document(document: &Document, names: &[String]) -> Result<(), Error> {
  if document.main_part != ENGINE_MAIN_PART {
    return Err(Error::Refused(format!(
      "the main part is {}; only {ENGINE_MAIN_PART} can be converted",
      document.main_part
    )));
  }
  match names
    .iter()
    .find(|name| engine_reads_for_text(name) && !document.parts.contains(name))
  {
    Some(name) => Err(Error::Refused(format!(
      "{name} is in the package and the document does not name it"
    ))),
    None => Ok(()),
  }
}

/// Reads `docx` before the engine does. An error means the engine must not be handed it: it is
/// not a Word document, it is past one of the reader's bounds, it is not the same document to
/// the engine as to the reader, or it holds a picture that cannot be trusted.
pub(crate) fn admit(docx: &[u8], options: &Options) -> Result<Admitted, Error> {
  // The reader goes first: it says best what a file is when it is not a Word document.
  let document = read(docx, View::Final, options)?;
  // Then every part is held to the bounds on size, the ones nothing names included: the
  // engine opens some by name.
  let names = docxdown::read_every_part(docx.to_vec(), options.limits).map_err(refusal)?;
  same_document(&document, &names)?;
  // Printed as markup, what was deleted is laid out too, pictures and all.
  let before = match options.revisions {
    Revisions::Markup => Some(read(docx, View::Original, options)?),
    Revisions::Final => None,
  };
  Ok(Admitted { document, before })
}

#[cfg(test)]
mod tests;
