use super::*;

/// A picture placed at a shape, with nothing else known of it.
fn placed(shape: f64) -> Wanted {
  Wanted {
    placed: Some(shape),
    pixels: None,
    cropped: false,
    repeats: false,
  }
}

/// A picture of that shape in a header.
fn repeated(shape: f64) -> Wanted {
  Wanted {
    repeats: true,
    ..placed(shape)
  }
}

/// Pictures painted on one page, by their shapes.
fn on_one_page(shapes: &[f64]) -> Vec<Painted> {
  shapes
    .iter()
    .map(|shape| Painted {
      page: 1,
      shape: *shape,
    })
    .collect()
}

/// One picture of `shape` painted on each of the first `pages` pages.
fn on_every_page(shape: f64, pages: u32) -> Vec<Painted> {
  (1..=pages).map(|page| Painted { page, shape }).collect()
}

#[test]
fn a_picture_is_found_by_either_shape_and_either_way_up() {
  assert_eq!(matched(&[placed(1.5)], &on_one_page(&[1.52])), 1);
  // The same picture a quarter turned: three wide and two high painted two wide and three high.
  assert_eq!(matched(&[placed(1.5)], &on_one_page(&[0.66])), 1);
  assert_eq!(matched(&[placed(1.5)], &on_one_page(&[1.2])), 0);
  // Three hundredths is the edge, and it is outside.
  assert_eq!(matched(&[placed(1.0)], &on_one_page(&[1.03])), 0);
  assert_eq!(matched(&[placed(1.0)], &on_one_page(&[1.029])), 1);
  let by_pixels = Wanted {
    placed: Some(1.2),
    pixels: Some(2.0),
    ..placed(0.0)
  };
  assert_eq!(matched(&[by_pixels], &on_one_page(&[2.0])), 1);
}

#[test]
fn one_picture_placed_twice_and_painted_once_is_one_missing() {
  assert_eq!(
    matched(&[placed(1.5), placed(1.5)], &on_one_page(&[1.5])),
    1
  );
  assert_eq!(
    matched(&[placed(1.5), placed(1.5)], &on_one_page(&[1.5, 1.5])),
    2
  );
}

#[test]
fn a_picture_is_matched_by_where_it_is_placed_before_by_its_pixels() {
  // The first would fit either painting, by one shape or the other, and the second only one:
  // taking the first by its placed shape leaves the second the painting it needs.
  let either = Wanted {
    pixels: Some(1.0),
    ..placed(1.5)
  };
  assert_eq!(
    matched(&[either, placed(1.0)], &on_one_page(&[1.0, 1.5])),
    2
  );
}

#[test]
fn a_header_picture_needs_one_painting_however_many_pages_repeat_it() {
  assert_eq!(matched(&[repeated(4.0)], &on_every_page(4.0, 3)), 1);
  assert_eq!(matched(&[repeated(4.0)], &on_one_page(&[2.0])), 0);
  // A first-page header and the usual one with the same logo are answered by the same
  // paintings of it.
  assert_eq!(
    matched(&[repeated(4.0), repeated(4.0)], &on_one_page(&[4.0])),
    2
  );
}

#[test]
fn a_picture_of_the_body_cannot_take_a_painting_a_header_answers_for() {
  // The body is read before the headers, so this is the order the pictures come in.
  let wanted = [placed(4.0), repeated(4.0)];
  assert_eq!(matched(&wanted, &on_one_page(&[4.0])), 1);
  // The logo on three pages is three paintings and one picture: none is spare for the body.
  assert_eq!(matched(&wanted, &on_every_page(4.0, 3)), 1);
  // The same logo used once in the body as well is painted twice on that page.
  let mut painted = on_every_page(4.0, 3);
  painted.push(Painted {
    page: 2,
    shape: 4.0,
  });
  assert_eq!(matched(&wanted, &painted), 2);
}

#[test]
fn a_cropped_picture_is_matched_last_and_by_count() {
  let cropped = Wanted {
    cropped: true,
    ..placed(1.0)
  };
  // The cropped one comes first and still leaves the painting of its shape to the plain one.
  assert_eq!(
    matched(&[cropped, placed(2.0)], &on_one_page(&[2.0, 3.3])),
    2
  );
  assert_eq!(matched(&[cropped, placed(2.0)], &on_one_page(&[2.0])), 1);
  // A logo repeated on every page leaves nothing over for a cropped picture that was lost.
  assert_eq!(
    matched(&[cropped, repeated(4.0)], &on_every_page(4.0, 3)),
    1
  );
}

#[test]
fn a_picture_with_no_shape_is_matched_by_count() {
  let shapeless = Wanted {
    placed: None,
    ..placed(0.0)
  };
  assert_eq!(matched(&[shapeless], &on_one_page(&[0.8])), 1);
  assert_eq!(matched(&[shapeless], &[]), 0);
}

#[test]
fn nothing_wanted_and_nothing_painted_match_nothing() {
  assert_eq!(matched(&[], &on_one_page(&[1.0, 2.0])), 0);
  assert_eq!(matched(&[placed(1.0)], &[]), 0);
}
