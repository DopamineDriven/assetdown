#![deny(clippy::all)]

//! `@d0paminedriven/voyagedown`: what a text or an image costs a Voyage model, for Node.
//!
//! This crate is the Node-API surface: this file holds the class, its promise-returning twins
//! and the one function; `types.rs` holds the shapes JavaScript sees. The work itself is done by
//! the `voyagedown` crate, which knows nothing about Node.
//!
//! Every `*Async` method returns an [`AsyncTask`]: the input is copied on the JS thread, the
//! work runs on libuv's pool, and the result is turned into JS values back on the JS thread when
//! the promise resolves. The bytes are copied because a caller may go on to change its buffer
//! while the work runs.

use std::sync::Arc;

use napi::bindgen_prelude::*;
use napi::{Env, Task};
use napi_derive::napi;
use voyagedown::{ImageLimits, VoyageTokenizer};

mod types;

use types::js_error;
pub use types::{VoyageImageLimits, VoyageImageUsage, VoyageTokenCounts};

fn open(bytes: &[u8]) -> Result<VoyageTokenizer> {
  VoyageTokenizer::from_bytes(bytes).map_err(js_error)
}

// ── Tasks ─────────────────────────────────────────────────────────

/// Loads a tokenizer on a worker thread, for `VoyageDown.openAsync`.
pub struct OpenTask {
  bytes: Vec<u8>,
}

#[napi]
impl Task for OpenTask {
  type Output = VoyageTokenizer;
  type JsValue = VoyageDown;

  fn compute(&mut self) -> Result<Self::Output> {
    open(&std::mem::take(&mut self.bytes))
  }

  fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
    Ok(VoyageDown {
      inner: Arc::new(output),
    })
  }
}

/// Counts a batch of texts on a worker thread, for `countTokensAsync`.
pub struct CountTask {
  tokenizer: Arc<VoyageTokenizer>,
  texts: Vec<String>,
}

#[napi]
impl Task for CountTask {
  type Output = Vec<usize>;
  type JsValue = VoyageTokenCounts;

  fn compute(&mut self) -> Result<Self::Output> {
    self
      .tokenizer
      .count_each(&std::mem::take(&mut self.texts))
      .map_err(js_error)
  }

  fn resolve(&mut self, _env: Env, output: Self::Output) -> Result<Self::JsValue> {
    output.try_into()
  }
}

// ── Functions ─────────────────────────────────────────────────────

/// What an image of this width and height costs a multimodal model with these bounds. Throws
/// `invalid limits: …` for a ratio of zero or a least above the most.
#[napi]
pub fn image_usage(width: u32, height: u32, limits: VoyageImageLimits) -> Result<VoyageImageUsage> {
  ImageLimits::try_from(limits)?
    .usage(width, height)
    .try_into()
}

// ── The class ─────────────────────────────────────────────────────

/// A loaded Voyage tokenizer. Loading happens once, in the constructor or in `openAsync`; every
/// count reads from what was loaded.
#[napi]
pub struct VoyageDown {
  inner: Arc<VoyageTokenizer>,
}

#[napi]
impl VoyageDown {
  /// Load the tokenizer from the bytes of Voyage's `tokenizer.json`. Throws
  /// `unsupported format: …` for bytes that are not one.
  #[napi(constructor)]
  pub fn new(buffer: Buffer) -> Result<Self> {
    Ok(VoyageDown {
      inner: Arc::new(open(&buffer)?),
    })
  }

  /// Load the tokenizer off the JavaScript thread; resolves to a `VoyageDown`, or rejects with
  /// the error the constructor throws.
  #[napi]
  pub fn open_async(buffer: Buffer) -> AsyncTask<OpenTask> {
    AsyncTask::new(OpenTask {
      bytes: buffer.to_vec(),
    })
  }

  /// The token count of each text, in the order given, and their sum.
  #[napi]
  pub fn count_tokens(&self, texts: Vec<String>) -> Result<VoyageTokenCounts> {
    self.inner.count_each(&texts).map_err(js_error)?.try_into()
  }

  /// `countTokens` on a worker thread.
  #[napi]
  pub fn count_tokens_async(&self, texts: Vec<String>) -> AsyncTask<CountTask> {
    AsyncTask::new(CountTask {
      tokenizer: Arc::clone(&self.inner),
      texts,
    })
  }
}
