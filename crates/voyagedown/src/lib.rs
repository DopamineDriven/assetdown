//! What a text or an image costs a Voyage model, counted the way Voyage counts it.
//!
//! Voyage publishes one `tokenizer.json` for its text and multimodal models, and a
//! `client_config.json` with the pixel bounds of the multimodal ones. A caller hands this crate
//! the bytes of the first and the numbers of the second; nothing here reaches for a network.

mod error;
mod image;
mod tokenizer;

pub use error::VoyageError;
pub use image::{ImageLimits, ImageUsage};
pub use tokenizer::VoyageTokenizer;
