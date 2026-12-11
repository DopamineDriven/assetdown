use docxdown::MetafileContent;

use super::*;

/// A picture of a format, with the size its header states and the bytes it is stored in.
fn picture(mime: Option<&'static str>, size: Option<(u32, u32)>, bytes: usize) -> Image {
  let name = match mime {
    Some("image/jpeg") => "word/media/image1.jpeg",
    _ => "word/media/image1.png",
  };
  Image {
    name: name.to_owned(),
    mime,
    width: size.map(|(width, _)| width),
    height: size.map(|(_, height)| height),
    metafile: None,
    data: vec![0; bytes],
    linked: false,
  }
}

const PNG: Option<&str> = Some("image/png");

#[test]
fn a_picture_claiming_more_than_its_bytes_could_hold_is_refused() {
  assert_eq!(
    judge(&picture(PNG, Some((100_000, 100_000)), 62), None),
    Err("word/media/image1.png claims 100000 by 100000 pixels in 62 bytes".to_owned())
  );
  // A photograph of twelve million pixels in a megabyte is an ordinary file.
  assert_eq!(
    judge(&picture(PNG, Some((4_000, 3_000)), 1 << 20), None),
    Ok(())
  );
  // 16,384 pixels for each byte is the most any of these formats can hold, and is let through.
  assert_eq!(
    judge(&picture(PNG, Some((1_280, 1_280)), 100), None),
    Ok(())
  );
  assert!(judge(&picture(PNG, Some((1_280, 1_281)), 100), None).is_err());
  for mime in ["image/jpeg", "image/gif", "image/bmp"] {
    assert!(judge(&picture(Some(mime), Some((100_000, 100_000)), 62), None).is_err());
  }
}

#[test]
fn a_truthful_picture_is_never_refused_for_what_it_holds() {
  // A solid WebP and a blank fax page pack more into a byte than any figure allows for.
  assert_eq!(
    judge(
      &picture(Some("image/webp"), Some((16_383, 16_383)), 40),
      None
    ),
    Ok(())
  );
  assert_eq!(
    judge(
      &picture(Some("image/tiff"), Some((100_000, 100_000)), 12_500),
      None
    ),
    Ok(())
  );
}

#[test]
fn a_raster_picture_that_states_no_size_is_refused() {
  let unsaid = Err("word/media/image1.png does not state its size".to_owned());
  assert_eq!(judge(&picture(PNG, None, 62), None), unsaid);
  let half = Image {
    height: None,
    ..picture(PNG, Some((640, 480)), 62)
  };
  assert_eq!(judge(&half, None), unsaid);
  // A width of nothing is no size either.
  assert_eq!(judge(&picture(PNG, Some((0, 480)), 62), None), unsaid);
  for mime in ["image/webp", "image/tiff"] {
    assert!(judge(&picture(Some(mime), None, 62), None).is_err());
  }
}

#[test]
fn a_vector_picture_and_an_unknown_one_are_never_refused() {
  for mime in [
    Some("image/svg+xml"),
    Some("image/emf"),
    Some("image/wmf"),
    None,
  ] {
    assert_eq!(judge(&picture(mime, None, 62), Some(1)), Ok(()), "{mime:?}");
    // The box a drawing declares is a set of coordinates, and costs nothing to hold.
    assert_eq!(
      judge(&picture(mime, Some((100_000, 100_000)), 62), Some(1)),
      Ok(()),
      "{mime:?}"
    );
  }
  let drawing = Image {
    metafile: Some(MetafileContent::Drawing),
    ..picture(Some("image/emf"), Some((100_000, 100_000)), 200)
  };
  assert_eq!(judge(&drawing, Some(1)), Ok(()));
}

#[test]
fn a_bitmap_in_a_wrapper_is_judged_as_the_bitmap_it_is() {
  let wrapped = |bytes: usize| Image {
    metafile: Some(MetafileContent::Bitmap {
      width: 100_000,
      height: 100_000,
    }),
    ..picture(Some("image/emf"), Some((100_000, 100_000)), bytes)
  };
  assert_eq!(
    judge(&wrapped(200), None),
    Err("word/media/image1.png claims 100000 by 100000 pixels in 200 bytes".to_owned())
  );
  assert_eq!(judge(&wrapped(1 << 20), None), Ok(()));
  assert!(judge(&wrapped(1 << 20), Some(268_435_456)).is_err());
}

#[test]
fn a_linked_picture_is_not_in_the_file_to_be_judged() {
  let linked = Image {
    linked: true,
    ..picture(None, None, 0)
  };
  assert_eq!(judge(&linked, Some(1)), Ok(()));
}

#[test]
fn a_ceiling_turns_away_a_picture_past_it_and_there_is_none_unless_set() {
  let photograph = picture(Some("image/jpeg"), Some((5_000, 4_000)), 4 << 20);
  assert_eq!(judge(&photograph, None), Ok(()));
  assert_eq!(judge(&photograph, Some(20_000_000)), Ok(()));
  assert_eq!(
    judge(&photograph, Some(10_000_000)),
    Err(
      "limit exceeded: word/media/image1.jpeg claims 20000000 pixels; the limit is 10000000"
        .to_owned()
    )
  );
  // The formats the first test leaves alone are held to a ceiling like the rest.
  let fax = picture(Some("image/tiff"), Some((100_000, 100_000)), 12_500);
  assert!(judge(&fax, Some(268_435_456)).is_err());
}
