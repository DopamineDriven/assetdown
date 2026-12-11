//! The shapes JavaScript sees. Plain data: each value is built from `docx2pdf`'s and copied
//! out. Only the options are ever read back from JavaScript.

use std::path::PathBuf;

use docx2pdf::{Limits, Options, Revisions};
use napi::bindgen_prelude::{Buffer, Error, Result};
use napi_derive::napi;

// ── Options ───────────────────────────────────────────────────────

/// Which view of a document's tracked changes to print.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[napi(string_enum = "lowercase")]
pub enum TrackedRevisions {
  /// As the document reads with every change accepted: insertions plain, deletions dropped.
  Final,
  /// Insertions underlined and deletions struck through where they stand, with a bar in the
  /// margin beside each changed line. Comments are not printed.
  Markup,
}

/// How much of a document is read before it is refused. The source is read within these before
/// the engine sees it, and a document past one is not converted: the error names the bound it
/// met. Each bound left out keeps its default, and a caller that trusts its documents can raise
/// any of them.
#[derive(Debug, Clone, Copy, Default)]
#[napi(object)]
pub struct DocxPdfLimits {
  /// The file as handed in, in bytes (default 64 MiB).
  pub input_bytes: Option<f64>,
  /// Entries in the package (default 10,000).
  pub entries: Option<f64>,
  /// One part once inflated, in bytes (default 64 MiB).
  pub part_bytes: Option<f64>,
  /// Every part read, inflated, in bytes; a part read twice counts twice (default 256 MiB).
  pub total_bytes: Option<f64>,
  /// XML nodes in one part (default 5,000,000).
  pub xml_nodes: Option<f64>,
}

/// How documents are converted. No fonts ship with the package: the fonts are the ones passed
/// here, the machine's, and the ones a document embeds.
#[napi(object)]
pub struct DocxPdfOptions {
  /// TrueType or OpenType files, or collections of them, as bytes. Each is used before an
  /// installed face of the same family and style.
  pub fonts: Option<Vec<Buffer>>,
  /// Folders of fonts searched before the machine's own; the first one listed wins.
  pub font_dirs: Option<Vec<String>>,
  /// Whether the machine's fonts are searched (default `true`).
  pub system_fonts: Option<bool>,
  /// Whether the list of the machine's fonts is kept on disk between conversions (default
  /// `true`). A font folder is read again when its modification time changes. The WebAssembly
  /// build has nowhere to keep it, and it is off there whatever is asked.
  pub font_cache: Option<bool>,
  /// Which view of the tracked changes to print (default `final`).
  pub revisions: Option<TrackedRevisions>,
  /// The bounds the source is read within, before the engine sees it.
  pub limits: Option<DocxPdfLimits>,
  /// The most pixels a picture may claim, as its width times its height. A document holding a
  /// raster picture that claims more is refused. There is no ceiling unless one is set here.
  pub max_picture_pixels: Option<f64>,
}

/// The options as JavaScript passed them, with the fonts copied out of its buffers, so that
/// they can be checked and built on a worker thread.
#[derive(Debug, Clone, Default)]
pub(crate) struct Passed {
  fonts: Vec<Vec<u8>>,
  font_dirs: Option<Vec<String>>,
  system_fonts: Option<bool>,
  font_cache: Option<bool>,
  revisions: Option<TrackedRevisions>,
  limits: Option<DocxPdfLimits>,
  max_picture_pixels: Option<f64>,
}

impl From<Option<DocxPdfOptions>> for Passed {
  fn from(options: Option<DocxPdfOptions>) -> Self {
    let Some(options) = options else {
      return Passed::default();
    };
    Passed {
      fonts: options
        .fonts
        .unwrap_or_default()
        .into_iter()
        .map(|font| font.to_vec())
        .collect(),
      font_dirs: options.font_dirs,
      system_fonts: options.system_fonts,
      font_cache: options.font_cache,
      revisions: options.revisions,
      limits: options.limits,
      max_picture_pixels: options.max_picture_pixels,
    }
  }
}

/// A bound JavaScript passed, as the whole number it must be.
fn whole(value: f64, name: &str) -> Result<u64> {
  if !value.is_finite() || value < 0.0 || value.fract() != 0.0 {
    return Err(Error::from_reason(format!(
      "limit must be a whole number of 0 or more: {name}"
    )));
  }
  // Whole and 0 or more, so the cast loses nothing; past the top of the type it stops there.
  Ok(value as u64)
}

/// The reader's bounds for what JavaScript passed: the defaults, with each one stated put in
/// its place. A bound past what the type can hold is the largest the type can hold.
fn limits_of(limits: Option<DocxPdfLimits>) -> Result<Limits> {
  let defaults = Limits::default();
  let Some(limits) = limits else {
    return Ok(defaults);
  };
  let bytes = |value: Option<f64>, name: &str, default: usize| {
    value.map_or(Ok(default), |value| {
      whole(value, name).map(|whole| usize::try_from(whole).unwrap_or(usize::MAX))
    })
  };
  Ok(Limits {
    input_bytes: bytes(limits.input_bytes, "inputBytes", defaults.input_bytes)?,
    entries: bytes(limits.entries, "entries", defaults.entries)?,
    part_bytes: bytes(limits.part_bytes, "partBytes", defaults.part_bytes)?,
    total_bytes: bytes(limits.total_bytes, "totalBytes", defaults.total_bytes)?,
    xml_nodes: limits.xml_nodes.map_or(Ok(defaults.xml_nodes), |value| {
      whole(value, "xmlNodes").map(|whole| u32::try_from(whole).unwrap_or(u32::MAX))
    })?,
  })
}

impl Passed {
  /// The converter's options for what JavaScript passed. A font given as bytes is parsed here,
  /// once. A bound that is not a whole number of 0 or more is an error that names it.
  pub(crate) fn build(self) -> Result<Options> {
    let ceiling = self
      .max_picture_pixels
      .map(|pixels| whole(pixels, "maxPicturePixels"))
      .transpose()?;
    let mut options = Options::new()
      .limits(limits_of(self.limits)?)
      .max_picture_pixels(ceiling);
    for font in self.fonts {
      options = options.font(font);
    }
    if let Some(dirs) = self.font_dirs {
      options = options.font_dirs(dirs.into_iter().map(PathBuf::from));
    }
    if let Some(on) = self.system_fonts {
      options = options.system_fonts(on);
    }
    if let Some(on) = self.font_cache {
      options = options.font_cache(on);
    }
    Ok(match self.revisions {
      Some(TrackedRevisions::Markup) => options.revisions(Revisions::Markup),
      Some(TrackedRevisions::Final) | None => options,
    })
  }
}

// ── Results ───────────────────────────────────────────────────────

/// A font face the document asks for that was not found: not among the fonts passed, the
/// folders named, the machine's fonts, or the fonts the document embeds. The text was drawn in
/// another face.
#[napi(object, object_from_js = false)]
pub struct MissingFont {
  /// The family to supply.
  pub name: String,
  pub bold: bool,
  pub italic: bool,
  /// The document's own name for the font, when Word draws `name` in its place: Helvetica is
  /// drawn as Arial, Times as Times New Roman, and Courier as Courier New.
  pub replaces: Option<String>,
}

fn fonts_of(fonts: Vec<docx2pdf::MissingFont>) -> Vec<MissingFont> {
  fonts
    .into_iter()
    .map(|font| MissingFont {
      name: font.name,
      bold: font.bold,
      italic: font.italic,
      replaces: font.replaces,
    })
    .collect()
}

/// A letter or a digit the source has more of than the PDF.
#[napi(object, object_from_js = false)]
pub struct MissingCharacter {
  /// In lower case, and in its compatibility form.
  pub character: String,
  /// How many more the source has.
  pub count: u32,
}

/// How the text of the PDF compares with the text Word would print.
#[napi(object, object_from_js = false)]
pub struct TextCheck {
  /// The letters and digits Word would print.
  pub expected: u32,
  /// How many of them the PDF does not have.
  pub missing: u32,
  /// Which ones, the most lacking first.
  pub missing_characters: Vec<MissingCharacter>,
}

/// How the pictures the PDF paints compare with the pictures the document uses.
#[napi(object, object_from_js = false)]
pub struct PictureCheck {
  /// The places the document uses a bitmap picture: an ordinary one, or a metafile that wraps
  /// one bitmap. A picture in a header or a footer counts once.
  pub expected: u32,
  /// How many of those a picture painted in the PDF answers for.
  pub matched: u32,
  /// Pictures the check cannot verify: a true drawing, which is set as lines, and a format the
  /// reader does not know.
  pub unchecked: u32,
  /// Pictures the document links to and does not hold. They are not expected.
  pub linked: u32,
}

/// Whether everything Word would print from a document is in the PDF made from it. The check
/// sees what is missing, not what is badly placed.
#[napi(object, object_from_js = false)]
pub struct Report {
  /// Nothing the check looks for is missing: the text is whole, every bitmap picture is
  /// matched, no picture went unchecked, and the reader left nothing out of the source.
  pub complete: bool,
  /// Why not, one line for each reason. Empty when `complete`.
  pub reasons: Vec<String>,
  pub text: TextCheck,
  pub pictures: PictureCheck,
  /// The font faces the document asks for that were not found. A missing font changes how a
  /// page looks; it makes the result not complete only when it costs a character.
  pub fonts: Vec<MissingFont>,
  /// The page count Word last recorded in the file, to hold against `pages`. It can be stale.
  pub recorded_pages: Option<u32>,
  /// Worth knowing, and no reason to doubt the PDF.
  pub warnings: Vec<String>,
}

/// A PDF, and what the check found when it held the PDF against its source.
#[napi(object, object_from_js = false)]
pub struct Converted {
  pub pdf: Buffer,
  /// The pages of the PDF; 0 when the PDF could not be read back, which the report says.
  pub pages: u32,
  pub report: Report,
}

impl From<docx2pdf::Converted> for Converted {
  fn from(converted: docx2pdf::Converted) -> Self {
    let report = converted.report;
    Converted {
      pdf: converted.pdf.into(),
      pages: converted.pages,
      report: Report {
        complete: report.complete,
        reasons: report.reasons,
        text: TextCheck {
          expected: report.text.expected,
          missing: report.text.missing,
          missing_characters: report
            .text
            .missing_characters
            .into_iter()
            .map(|missing| MissingCharacter {
              character: missing.character.to_string(),
              count: missing.count,
            })
            .collect(),
        },
        pictures: PictureCheck {
          expected: report.pictures.expected,
          matched: report.pictures.matched,
          unchecked: report.pictures.unchecked,
          linked: report.pictures.linked,
        },
        fonts: fonts_of(report.fonts),
        recorded_pages: report.recorded_pages,
        warnings: report.warnings,
      },
    }
  }
}

/// A PDF nobody has checked against its source.
#[napi(object, object_from_js = false)]
pub struct Unchecked {
  pub pdf: Buffer,
  /// The font faces the document asks for that were not found.
  pub fonts: Vec<MissingFont>,
}

impl From<docx2pdf::Unchecked> for Unchecked {
  fn from(unchecked: docx2pdf::Unchecked) -> Self {
    Unchecked {
      pdf: unchecked.pdf.into(),
      fonts: fonts_of(unchecked.fonts),
    }
  }
}
