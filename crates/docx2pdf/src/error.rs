//! What a conversion can fail with.

/// A conversion that produced no PDF. The category leads the message.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
  /// The bytes are not a Word document the engine can read: the payload says what is wrong
  /// with them, or what they are instead.
  #[error("not a Word document: {0}")]
  NotDocx(String),
  /// The document was read and turned away before the engine saw it: it is past one of the
  /// reader's bounds, or it holds a picture that cannot be trusted. The payload says which.
  #[error("refused: {0}")]
  Refused(String),
  /// The layout engine panicked. The payload is the panic's own message.
  #[error("the layout engine failed: {0}")]
  Engine(String),
}
