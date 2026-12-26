//! The shapes JavaScript sees.

use napi::bindgen_prelude::*;
use napi_derive::napi;
use voyagedown::{ImageLimits, ImageUsage, VoyageError};

pub(crate) fn js_error(error: VoyageError) -> Error {
  Error::from_reason(error.to_string())
}

fn too_many() -> Error {
  Error::from_reason("count exceeds what a 32-bit number holds")
}

fn number(value: u64) -> Result<u32> {
  u32::try_from(value).map_err(|_| too_many())
}

/// The token count of each text of a batch, in the order given, and their sum.
#[napi(object, object_from_js = false)]
pub struct VoyageTokenCounts {
  pub counts: Vec<u32>,
  pub total: u32,
}

impl TryFrom<Vec<usize>> for VoyageTokenCounts {
  type Error = Error;

  fn try_from(counted: Vec<usize>) -> Result<Self> {
    let counts = counted
      .into_iter()
      .map(|count| u32::try_from(count).map_err(|_| too_many()))
      .collect::<Result<Vec<_>>>()?;
    let total = counts
      .iter()
      .try_fold(0u32, |sum, count| sum.checked_add(*count))
      .ok_or_else(too_many)?;
    Ok(VoyageTokenCounts { counts, total })
  }
}

/// A multimodal model's image bounds: `multimodal_image_pixels_min`,
/// `multimodal_image_pixels_max` and `multimodal_image_to_tokens_ratio` of its
/// `client_config.json`, in that order.
#[napi(object, object_to_js = false)]
pub struct VoyageImageLimits {
  pub pixels_min: u32,
  pub pixels_max: u32,
  pub pixels_per_token: u32,
}

impl TryFrom<VoyageImageLimits> for ImageLimits {
  type Error = Error;

  fn try_from(limits: VoyageImageLimits) -> Result<Self> {
    ImageLimits::new(
      u64::from(limits.pixels_min),
      u64::from(limits.pixels_max),
      u64::from(limits.pixels_per_token),
    )
    .map_err(js_error)
  }
}

/// What one image is counted as: its pixels, held within the model's bounds, and those pixels
/// in tokens, rounded down.
#[napi(object, object_from_js = false)]
pub struct VoyageImageUsage {
  pub pixels: u32,
  pub tokens: u32,
}

impl TryFrom<ImageUsage> for VoyageImageUsage {
  type Error = Error;

  fn try_from(usage: ImageUsage) -> Result<Self> {
    Ok(VoyageImageUsage {
      pixels: number(usage.pixels)?,
      tokens: number(usage.tokens)?,
    })
  }
}
