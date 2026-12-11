//! The layout engine, and the only place that names it.
//!
//! `docxide-pdf` reads the Word file itself and lays the PDF out. It is pinned to one exact
//! version, because its output changes between releases. A panic inside it is caught here and
//! comes back as an error. Two things cannot be caught in the process: a crash that aborts it,
//! such as a stack overflow, and a conversion that never ends.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;

use docxide_pdf::{ConvertOptions, RevisionView};

use crate::error::Error;
use crate::options::Revisions;
use crate::report::MissingFont;

/// Whether the engine can keep its list of the machine's fonts on disk between conversions.
/// Under WebAssembly it cannot: it names the file for the process, and there is no process to
/// name it for. It would panic, and a panic there ends the thread it is on, uncaught.
const CAN_CACHE_FONTS: bool = !cfg!(target_family = "wasm");

/// The engine's own settings. Built once and used for any number of conversions, so that a font
/// passed as bytes is parsed once.
#[derive(Debug, Clone)]
pub(crate) struct Setup(ConvertOptions);

impl Default for Setup {
  fn default() -> Self {
    Setup(ConvertOptions::new().font_cache(CAN_CACHE_FONTS))
  }
}

impl Setup {
  pub(crate) fn font(self, data: Vec<u8>) -> Setup {
    Setup(self.0.font(data))
  }

  pub(crate) fn font_dirs(self, dirs: Vec<PathBuf>) -> Setup {
    Setup(self.0.font_dirs(dirs))
  }

  pub(crate) fn system_fonts(self, on: bool) -> Setup {
    Setup(self.0.system_fonts(on))
  }

  /// Turns the cache on or off, where there can be one.
  pub(crate) fn font_cache(self, on: bool) -> Setup {
    Setup(self.0.font_cache(on && CAN_CACHE_FONTS))
  }

  pub(crate) fn revisions(self, view: Revisions) -> Setup {
    Setup(self.0.revisions(match view {
      Revisions::Final => RevisionView::Final,
      Revisions::Markup => RevisionView::Markup,
    }))
  }
}

/// What the engine made of one document.
pub(crate) struct Rendered {
  pub pdf: Vec<u8>,
  pub fonts: Vec<MissingFont>,
}

/// Runs `work`, turning a panic in it into [`Error::Engine`] with the panic's message.
pub(crate) fn guarded<T>(work: impl FnOnce() -> T) -> Result<T, Error> {
  // Nothing `work` borrows is used again after a panic: the conversion is abandoned whole.
  catch_unwind(AssertUnwindSafe(work)).map_err(|payload| {
    let message = payload
      .downcast_ref::<&str>()
      .map(|text| (*text).to_owned())
      .or_else(|| payload.downcast_ref::<String>().cloned())
      .unwrap_or_else(|| "no message".to_owned());
    Error::Engine(message)
  })
}

/// Lays `docx` out as a PDF.
pub(crate) fn render(docx: &[u8], setup: &Setup) -> Result<Rendered, Error> {
  let conversion =
    guarded(|| docxide_pdf::convert(docx, &setup.0))?.map_err(|error| match error {
      docxide_pdf::Error::InvalidDocx(reason) => Error::NotDocx(reason),
      // The engine's errors may grow; one this crate does not know is the engine's failure.
      other => Error::Engine(other.to_string()),
    })?;
  let fonts = conversion
    .missing_fonts
    .into_iter()
    .map(|font| MissingFont {
      name: font.name,
      bold: font.bold,
      italic: font.italic,
      replaces: font.replaces,
    })
    .filter(|font| !font.is_styled_symbol())
    .collect();
  Ok(Rendered {
    pdf: conversion.pdf,
    fonts,
  })
}

#[cfg(test)]
mod tests;
