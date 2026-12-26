//! The tokenizer Voyage's models share, and the count it gives a text.

use tokenizers::{EncodeOptions, Token, Tokenizer};

use crate::error::VoyageError;

#[cfg(test)]
mod tests;

/// A loaded Voyage tokenizer. Loading parses the `tokenizer.json` once; every count reads from
/// what was parsed.
#[derive(Clone)]
pub struct VoyageTokenizer {
  tokenizer: Tokenizer,
  options: EncodeOptions,
}

// A loaded tokenizer is read from many threads at once and is never written to.
const _: () = {
  const fn shared<T: Send + Sync>() {}
  shared::<VoyageTokenizer>();
};

impl VoyageTokenizer {
  /// Load a tokenizer from the bytes of a `tokenizer.json`, in the older `1.0` layout Voyage
  /// publishes or the `2.0` one.
  pub fn from_bytes(bytes: &[u8]) -> Result<Self, VoyageError> {
    let tokenizer = tokenizers::from_bytes(bytes)
      .map_err(|error| VoyageError::UnsupportedFormat(error.to_string()))?;
    Ok(VoyageTokenizer {
      tokenizer,
      options: EncodeOptions::default().without_truncation(),
    })
  }

  /// The number of tokens in one text.
  pub fn count(&self, text: &str) -> Result<usize, VoyageError> {
    self.count_into(text, &mut Vec::new())
  }

  /// The number of tokens in each text, in the order given.
  pub fn count_each<T: AsRef<str>>(&self, texts: &[T]) -> Result<Vec<usize>, VoyageError> {
    let mut tokens = Vec::new();
    texts
      .iter()
      .map(|text| self.count_into(text.as_ref(), &mut tokens))
      .collect()
  }

  /// Encodes into `tokens`, which is emptied first so one allocation serves a whole batch.
  fn count_into(&self, text: &str, tokens: &mut Vec<Token>) -> Result<usize, VoyageError> {
    tokens.clear();
    self
      .tokenizer
      .encode_into(text, &self.options, tokens)
      .map_err(|error| VoyageError::Encode(error.to_string()))?;
    Ok(tokens.len())
  }
}
