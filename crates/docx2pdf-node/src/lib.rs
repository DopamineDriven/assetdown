//! Node bindings for docx2pdf.
//!
//! `DocxPdf` holds the options, built once: a server makes one and keeps it, so that fonts
//! passed as bytes are parsed once and not on every call. The free functions take the options
//! with the buffer, for a single conversion. Every verb has an `...Async` form that does its
//! work on the libuv thread pool.

mod types;

use std::sync::Arc;

use docx2pdf::Options;
use napi::bindgen_prelude::{AsyncTask, Buffer, Error, Result};
use napi::{Env, Task};
use napi_derive::napi;

use crate::types::{Converted, DocxPdfOptions, Passed, Unchecked};

/// A conversion error as the JavaScript error it is thrown or rejected with. The message is
/// the error's own text: `not a Word document: …`, `refused: …`, or
/// `the layout engine failed: …`.
fn js_error(error: docx2pdf::Error) -> Error {
  Error::from_reason(error.to_string())
}

/// Where a conversion's options come from: a `DocxPdf` that built them already, or what
/// JavaScript passed with the buffer, which is checked and built where the conversion runs.
enum Settings {
  Kept(Arc<Options>),
  Passed(Passed),
}

impl Settings {
  fn built(&mut self) -> Result<Arc<Options>> {
    match self {
      Settings::Kept(options) => Ok(Arc::clone(options)),
      Settings::Passed(passed) => Ok(Arc::new(std::mem::take(passed).build()?)),
    }
  }
}

fn converted(bytes: &[u8], options: &Options) -> Result<Converted> {
  docx2pdf::convert(bytes, options)
    .map(Converted::from)
    .map_err(js_error)
}

fn unchecked(bytes: &[u8], options: &Options) -> Result<Unchecked> {
  docx2pdf::convert_unchecked(bytes, options)
    .map(Unchecked::from)
    .map_err(js_error)
}

/// Declares the worker-thread task of one verb.
macro_rules! task {
  ($task:ident, $value:ty, $convert:path) => {
    pub struct $task {
      bytes: Vec<u8>,
      settings: Settings,
    }

    #[napi]
    impl Task for $task {
      type Output = $value;
      type JsValue = $value;

      fn compute(&mut self) -> Result<Self::Output> {
        let options = self.settings.built()?;
        $convert(&std::mem::take(&mut self.bytes), &options)
      }

      fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
        Ok(output)
      }
    }
  };
}

task!(ConvertTask, Converted, converted);
task!(UncheckedTask, Unchecked, unchecked);

/// Convert a Word document to a PDF and check the PDF against it. The PDF comes back whether
/// or not the check passes: `report.complete` says whether everything Word would print is in
/// it, and `report.reasons` says what is not.
///
/// The source is read before the engine sees it. Throws `not a Word document: …` for bytes
/// that are not one; `refused: …` for a document past one of the reader's bounds, or one
/// holding a picture that cannot be trusted; and `the layout engine failed: …` when the engine
/// gives up.
#[napi]
pub fn docx_to_pdf(buffer: Buffer, options: Option<DocxPdfOptions>) -> Result<Converted> {
  converted(&buffer, &Passed::from(options).build()?)
}

/// `docxToPdf` off the JavaScript thread; rejects with the errors it throws.
#[napi]
pub fn docx_to_pdf_async(
  buffer: Buffer,
  options: Option<DocxPdfOptions>,
) -> AsyncTask<ConvertTask> {
  AsyncTask::new(ConvertTask {
    bytes: buffer.to_vec(),
    settings: Settings::Passed(options.into()),
  })
}

/// Convert a Word document to a PDF without checking the PDF against it: the PDF, and the
/// fonts that were not found. The source is read first all the same, and refused as `docxToPdf`
/// refuses it. Nothing says whether the PDF holds everything the document does.
#[napi]
pub fn docx_to_pdf_unchecked(buffer: Buffer, options: Option<DocxPdfOptions>) -> Result<Unchecked> {
  unchecked(&buffer, &Passed::from(options).build()?)
}

/// `docxToPdfUnchecked` off the JavaScript thread; rejects with the errors it throws.
#[napi]
pub fn docx_to_pdf_unchecked_async(
  buffer: Buffer,
  options: Option<DocxPdfOptions>,
) -> AsyncTask<UncheckedTask> {
  AsyncTask::new(UncheckedTask {
    bytes: buffer.to_vec(),
    settings: Settings::Passed(options.into()),
  })
}

/// A converter with its options built once. Make one and keep it: fonts passed as bytes are
/// parsed in the constructor, and every conversion after that shares them.
#[napi]
pub struct DocxPdf {
  options: Arc<Options>,
}

#[napi]
impl DocxPdf {
  /// Throws `limit must be a whole number of 0 or more: …` for a bound that is not one.
  #[napi(constructor)]
  pub fn new(options: Option<DocxPdfOptions>) -> Result<Self> {
    Ok(DocxPdf {
      options: Arc::new(Passed::from(options).build()?),
    })
  }

  /// Convert a Word document to a PDF and check the PDF against it, as `docxToPdf` does.
  #[napi]
  pub fn convert(&self, buffer: Buffer) -> Result<Converted> {
    converted(&buffer, &self.options)
  }

  /// `convert` off the JavaScript thread.
  #[napi]
  pub fn convert_async(&self, buffer: Buffer) -> AsyncTask<ConvertTask> {
    AsyncTask::new(ConvertTask {
      bytes: buffer.to_vec(),
      settings: Settings::Kept(Arc::clone(&self.options)),
    })
  }

  /// Convert a Word document to a PDF without checking it, as `docxToPdfUnchecked` does.
  #[napi]
  pub fn convert_unchecked(&self, buffer: Buffer) -> Result<Unchecked> {
    unchecked(&buffer, &self.options)
  }

  /// `convertUnchecked` off the JavaScript thread.
  #[napi]
  pub fn convert_unchecked_async(&self, buffer: Buffer) -> AsyncTask<UncheckedTask> {
    AsyncTask::new(UncheckedTask {
      bytes: buffer.to_vec(),
      settings: Settings::Kept(Arc::clone(&self.options)),
    })
  }
}
