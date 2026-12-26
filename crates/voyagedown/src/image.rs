//! What an image costs a multimodal model: its pixels, held within the model's bounds, and the
//! tokens those pixels are billed as.

use crate::error::VoyageError;

#[cfg(test)]
mod tests;

/// A multimodal model's image bounds: the three `multimodal_image_*` numbers of its
/// `client_config.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageLimits {
  pixels_min: u64,
  pixels_max: u64,
  pixels_per_token: u64,
}

/// What one image is counted as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageUsage {
  /// The image's pixels, held within the model's bounds.
  pub pixels: u64,
  /// Those pixels in tokens, rounded down.
  pub tokens: u64,
}

impl ImageLimits {
  /// Bounds from `multimodal_image_pixels_min`, `multimodal_image_pixels_max` and
  /// `multimodal_image_to_tokens_ratio`. A ratio of zero, or a least above the most, is refused.
  pub fn new(pixels_min: u64, pixels_max: u64, pixels_per_token: u64) -> Result<Self, VoyageError> {
    if pixels_per_token == 0 {
      return Err(VoyageError::InvalidLimits(
        "pixels per token is 0".to_owned(),
      ));
    }
    if pixels_min > pixels_max {
      return Err(VoyageError::InvalidLimits(format!(
        "least pixels {pixels_min} is above most pixels {pixels_max}"
      )));
    }
    Ok(ImageLimits {
      pixels_min,
      pixels_max,
      pixels_per_token,
    })
  }

  /// What an image of this width and height is counted as.
  pub fn usage(&self, width: u32, height: u32) -> ImageUsage {
    let pixels = (u64::from(width) * u64::from(height)).clamp(self.pixels_min, self.pixels_max);
    ImageUsage {
      pixels,
      tokens: pixels / self.pixels_per_token,
    }
  }
}
