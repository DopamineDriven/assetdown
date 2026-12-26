use super::*;

/// The bounds `voyage-multimodal-3.5` publishes. Every expected count below is what Voyage's
/// Python client returns for an image of that size.
fn limits() -> ImageLimits {
  ImageLimits::new(50_000, 2_000_000, 560).expect("the published bounds are sound")
}

fn usage(width: u32, height: u32) -> (u64, u64) {
  let ImageUsage { pixels, tokens } = limits().usage(width, height);
  (pixels, tokens)
}

#[test]
fn a_small_image_is_counted_as_the_least_pixels() {
  assert_eq!(usage(1, 1), (50_000, 89));
  assert_eq!(usage(100, 100), (50_000, 89));
  assert_eq!(usage(250, 200), (50_000, 89));
}

#[test]
fn an_image_within_the_bounds_is_counted_as_its_own_pixels() {
  assert_eq!(usage(224, 224), (50_176, 89));
  assert_eq!(usage(1000, 1000), (1_000_000, 1785));
  assert_eq!(usage(1414, 1414), (1_999_396, 3570));
  assert_eq!(usage(2000, 1000), (2_000_000, 3571));
}

#[test]
fn a_large_image_is_counted_as_the_most_pixels() {
  assert_eq!(usage(4000, 3000), (2_000_000, 3571));
  assert_eq!(usage(u32::MAX, u32::MAX), (2_000_000, 3571));
}

#[test]
fn an_image_with_no_area_is_counted_as_the_least_pixels() {
  assert_eq!(usage(0, 0), (50_000, 89));
  assert_eq!(usage(0, 4000), (50_000, 89));
}

#[test]
fn bounds_that_contradict_each_other_are_refused() {
  assert!(matches!(
    ImageLimits::new(50_000, 2_000_000, 0),
    Err(VoyageError::InvalidLimits(_))
  ));
  assert!(matches!(
    ImageLimits::new(2_000_001, 2_000_000, 560),
    Err(VoyageError::InvalidLimits(_))
  ));
  assert_eq!(
    ImageLimits::new(7, 7, 1).map(|limits| limits.usage(3, 3).pixels),
    Ok(7)
  );
}
