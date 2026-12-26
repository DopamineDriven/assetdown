//! What can be wrong with what a caller hands over.

/// Why a tokenizer could not be loaded, a text could not be counted, or a model's image bounds
/// could not be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VoyageError {
  /// The bytes are not a `tokenizer.json` this build reads.
  #[error("unsupported format: {0}")]
  UnsupportedFormat(String),
  /// The tokenizer could not encode a text.
  #[error("encode failed: {0}")]
  Encode(String),
  /// A model's image bounds contradict each other.
  #[error("invalid limits: {0}")]
  InvalidLimits(String),
}
