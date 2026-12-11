use super::*;

fn info(mime: &'static str, width: u32, height: u32) -> Option<ImageInfo> {
  Some(ImageInfo::sized(mime, width, height))
}

#[test]
fn a_png_states_its_size_in_its_first_chunk() {
  let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
  png.extend_from_slice(&[0, 0, 0, 13]);
  png.extend_from_slice(b"IHDR");
  png.extend_from_slice(&640u32.to_be_bytes());
  png.extend_from_slice(&480u32.to_be_bytes());
  assert_eq!(image_info(&png), info("image/png", 640, 480));
  // A signature with nothing after it is still a PNG.
  assert_eq!(
    image_info(&png[..8]),
    Some(ImageInfo::unsized_("image/png"))
  );
}

#[test]
fn a_jpeg_states_its_size_in_a_frame_header_after_other_segments() {
  let mut jpeg = vec![0xFF, 0xD8];
  // An application segment of 16 bytes, then a padded marker, then the frame header.
  jpeg.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]);
  jpeg.extend_from_slice(&[0; 14]);
  jpeg.extend_from_slice(&[0xFF, 0xFF, 0xC2, 0x00, 0x11, 0x08]);
  jpeg.extend_from_slice(&300u16.to_be_bytes());
  jpeg.extend_from_slice(&400u16.to_be_bytes());
  assert_eq!(image_info(&jpeg), info("image/jpeg", 400, 300));
  assert_eq!(
    image_info(&[0xFF, 0xD8, 0xFF, 0xE0]),
    Some(ImageInfo::unsized_("image/jpeg"))
  );
}

#[test]
fn gif_bmp_and_webp_state_their_sizes() {
  let mut gif = b"GIF89a".to_vec();
  gif.extend_from_slice(&[0x40, 0x01, 0xF0, 0x00]);
  assert_eq!(image_info(&gif), info("image/gif", 320, 240));

  let mut bmp = b"BM".to_vec();
  bmp.extend_from_slice(&[0; 16]);
  bmp.extend_from_slice(&100u32.to_le_bytes());
  // Top-down: the height is stored negative.
  bmp.extend_from_slice(&(-50i32).to_le_bytes());
  assert_eq!(image_info(&bmp), info("image/bmp", 100, 50));

  let mut webp = b"RIFF\0\0\0\0WEBPVP8X".to_vec();
  webp.extend_from_slice(&[0; 8]);
  webp.extend_from_slice(&[0xFF, 0x03, 0x00, 0xFF, 0x01, 0x00]);
  assert_eq!(image_info(&webp), info("image/webp", 1024, 512));
}

#[test]
fn a_vector_format_whose_header_states_no_extent_is_named_without_a_size() {
  // An EMF whose bounds are all zero, a placeable WMF cut off before its box, and an SVG
  // whose root says nothing of its size.
  let mut emf = vec![1, 0, 0, 0];
  emf.extend_from_slice(&[0; 36]);
  emf.extend_from_slice(b" EMF");
  assert_eq!(image_info(&emf), Some(ImageInfo::unsized_("image/emf")));
  assert_eq!(
    image_info(&[0xD7, 0xCD, 0xC6, 0x9A, 0, 0]),
    Some(ImageInfo::unsized_("image/wmf"))
  );
  assert_eq!(
    image_info(br#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg"/>"#),
    Some(ImageInfo::unsized_("image/svg+xml"))
  );
}

#[test]
fn what_is_not_a_picture_is_none() {
  assert_eq!(image_info(b""), None);
  assert_eq!(image_info(b"not a picture"), None);
  assert_eq!(image_info(&[0xFF, 0xD8]), None);
}

/// A TIFF of one directory holding a width and a length, in either byte order. The width is a
/// `SHORT` and the length a `LONG`, the two ways a size is written.
fn tiff(little: bool, width: u16, length: u32) -> Vec<u8> {
  let two = |value: u16| {
    if little {
      value.to_le_bytes()
    } else {
      value.to_be_bytes()
    }
  };
  let four = |value: u32| {
    if little {
      value.to_le_bytes()
    } else {
      value.to_be_bytes()
    }
  };
  let mut out = if little {
    b"II*\0".to_vec()
  } else {
    b"MM\0*".to_vec()
  };
  out.extend_from_slice(&four(8));
  out.extend_from_slice(&two(2));
  // ImageWidth, a SHORT, its value in the first two of the four bytes.
  out.extend_from_slice(&two(256));
  out.extend_from_slice(&two(3));
  out.extend_from_slice(&four(1));
  out.extend_from_slice(&two(width));
  out.extend_from_slice(&two(0));
  // ImageLength, a LONG.
  out.extend_from_slice(&two(257));
  out.extend_from_slice(&two(4));
  out.extend_from_slice(&four(1));
  out.extend_from_slice(&four(length));
  out.extend_from_slice(&four(0));
  out
}

#[test]
fn a_tiff_states_its_size_in_its_first_directory() {
  assert_eq!(
    image_info(&tiff(true, 640, 480)),
    info("image/tiff", 640, 480)
  );
  assert_eq!(
    image_info(&tiff(false, 640, 70_000)),
    info("image/tiff", 640, 70_000)
  );
  // A directory that lies past the end of the bytes, or is cut short, leaves the size unsaid.
  let mut lost = tiff(true, 640, 480);
  lost[4..8].copy_from_slice(&9_000u32.to_le_bytes());
  assert_eq!(image_info(&lost), Some(ImageInfo::unsized_("image/tiff")));
  assert_eq!(
    image_info(&tiff(true, 640, 480)[..20]),
    Some(ImageInfo::unsized_("image/tiff"))
  );
}

#[test]
fn an_svg_states_its_size_on_its_root() {
  let svg = |root: &str, inside: &str| {
    format!(r#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" {root}>{inside}</svg>"#)
  };
  let sized = |root: &str| image_info(svg(root, "").as_bytes());
  assert_eq!(
    sized(r#"width="640" height="480px""#),
    info("image/svg+xml", 640, 480)
  );
  // A part of a unit is a whole one more: the drawing reaches into it.
  assert_eq!(
    sized(r#"viewBox="0 0 300.5 200""#),
    info("image/svg+xml", 301, 200)
  );
  assert_eq!(
    sized(r#"viewBox='10,20,300,200'"#),
    info("image/svg+xml", 300, 200)
  );
  // A width that is a share of something else says nothing; the box does.
  assert_eq!(
    sized(r#"width="100%" height="100%" viewBox="0 0 24 24""#),
    info("image/svg+xml", 24, 24)
  );
  // Neither is no error: the drawing fills whatever it is given.
  assert_eq!(sized(""), Some(ImageInfo::unsized_("image/svg+xml")));
  assert_eq!(
    sized(r#"width="640""#),
    Some(ImageInfo::unsized_("image/svg+xml"))
  );
  assert_eq!(
    sized(r#"viewBox="0 0 0 200""#),
    Some(ImageInfo::unsized_("image/svg+xml"))
  );
  // A size three elements down belongs to something else.
  assert_eq!(
    image_info(svg("", r#"<rect width="5" height="6"/>"#).as_bytes()),
    Some(ImageInfo::unsized_("image/svg+xml"))
  );
}

#[test]
fn an_emf_states_its_extent_in_its_header() {
  let emf = |bounds: [i32; 4]| {
    let mut out = vec![1, 0, 0, 0, 88, 0, 0, 0];
    for edge in bounds {
      out.extend_from_slice(&edge.to_le_bytes());
    }
    out.extend_from_slice(&[0; 16]);
    out.extend_from_slice(b" EMF");
    out
  };
  // The edges are both inside the picture: 0 to 443 is 444 across.
  assert_eq!(
    image_info(&emf([0, 0, 443, 267])),
    info("image/emf", 444, 268)
  );
  assert_eq!(
    image_info(&emf([-100, -50, 99, 49])),
    info("image/emf", 200, 100)
  );
  // Bounds that hold nothing say nothing.
  assert_eq!(
    image_info(&emf([0, 0, -1, -1])),
    Some(ImageInfo::unsized_("image/emf"))
  );
}

#[test]
fn a_placeable_wmf_states_its_box() {
  let wmf = |edges: [i16; 4]| {
    let mut out = vec![0xD7, 0xCD, 0xC6, 0x9A, 0, 0];
    for edge in edges {
      out.extend_from_slice(&edge.to_le_bytes());
    }
    out.extend_from_slice(&[0x60, 0x00, 0, 0, 0, 0, 0, 0]);
    out
  };
  assert_eq!(
    image_info(&wmf([-10, -20, 290, 180])),
    info("image/wmf", 300, 200)
  );
  assert_eq!(
    image_info(&wmf([0, 0, 0, 0])),
    Some(ImageInfo::unsized_("image/wmf"))
  );
}

#[test]
fn an_older_bmp_states_its_size_in_two_bytes_each() {
  // The header before 1990 is twelve bytes long, and keeps the width and the height in two
  // bytes each where the later one keeps them in four.
  let mut bmp = b"BM".to_vec();
  bmp.extend_from_slice(&[0; 12]);
  bmp.extend_from_slice(&12u32.to_le_bytes());
  bmp.extend_from_slice(&100u16.to_le_bytes());
  bmp.extend_from_slice(&50u16.to_le_bytes());
  bmp.extend_from_slice(&[1, 0, 24, 0]);
  assert_eq!(image_info(&bmp), info("image/bmp", 100, 50));
}
