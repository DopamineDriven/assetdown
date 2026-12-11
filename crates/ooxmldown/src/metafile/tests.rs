use super::*;

/// An EMF: its header record, the records given by type and payload, and the end record.
fn emf(records: &[(u32, Vec<u8>)]) -> Vec<u8> {
  let mut out = Vec::new();
  let mut header = vec![0u8; 80];
  header[32..36].copy_from_slice(b" EMF");
  let end = vec![0u8; 12];
  let all = [(1u32, header), (14u32, end)];
  let (first, last) = (&all[0], &all[1]);
  for (kind, payload) in std::iter::once(first)
    .chain(records)
    .chain(std::iter::once(last))
  {
    let size = u32::try_from(8 + payload.len()).unwrap();
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(payload);
  }
  out
}

/// A bitmap header of `width` by `height`, with four bytes of pixels after it.
fn dib(width: i32, height: i32) -> Vec<u8> {
  let mut out = vec![0u8; 44];
  out[0..4].copy_from_slice(&40u32.to_le_bytes());
  out[4..8].copy_from_slice(&width.to_le_bytes());
  out[8..12].copy_from_slice(&height.to_le_bytes());
  out
}

/// The payload of a record that stretches one bitmap: type 81.
fn stretched(width: i32, height: i32) -> Vec<u8> {
  let mut out = vec![0u8; 72];
  // Where the bitmap header and the pixels lie, from the start of the record.
  out[40..44].copy_from_slice(&80u32.to_le_bytes());
  out[44..48].copy_from_slice(&40u32.to_le_bytes());
  out[48..52].copy_from_slice(&120u32.to_le_bytes());
  out[52..56].copy_from_slice(&4u32.to_le_bytes());
  out.extend_from_slice(&dib(width, height));
  out
}

/// A placeable WMF holding the records given by function and parameters.
fn wmf(records: &[(u16, Vec<u8>)]) -> Vec<u8> {
  let mut out = vec![0xD7, 0xCD, 0xC6, 0x9A];
  out.extend_from_slice(&[0u8; 18]);
  out.extend_from_slice(&[1, 0, 9, 0, 0, 3]);
  out.extend_from_slice(&[0u8; 12]);
  let end = (0u16, Vec::new());
  for (function, parameters) in records.iter().chain(std::iter::once(&end)) {
    let words = u32::try_from((6 + parameters.len()) / 2).unwrap();
    out.extend_from_slice(&words.to_le_bytes());
    out.extend_from_slice(&function.to_le_bytes());
    out.extend_from_slice(parameters);
  }
  out
}

/// The parameters of a record that stretches one bitmap: function `0x0F43`.
fn stretched_wmf(width: i32, height: i32) -> Vec<u8> {
  let mut out = vec![0u8; 22];
  out.extend_from_slice(&dib(width, height));
  out
}

#[test]
fn one_bitmap_and_nothing_drawn_is_a_bitmap_with_its_size() {
  assert_eq!(
    metafile_content(&emf(&[(81, stretched(640, -480))])),
    Some(MetafileContent::Bitmap {
      width: 640,
      height: 480
    })
  );
}

#[test]
fn a_blit_with_no_source_is_a_fill() {
  let fill = (76, vec![0u8; 92]);
  assert_eq!(
    metafile_content(&emf(&[fill, (81, stretched(640, -480))])),
    Some(MetafileContent::Bitmap {
      width: 640,
      height: 480
    })
  );
}

#[test]
fn lines_and_text_are_a_drawing() {
  assert_eq!(
    metafile_content(&emf(&[(54, vec![0u8; 8]), (84, vec![0u8; 40])])),
    Some(MetafileContent::Drawing)
  );
}

#[test]
fn a_bitmap_beside_a_line_is_mixed() {
  assert_eq!(
    metafile_content(&emf(&[(81, stretched(640, 480)), (54, vec![0u8; 8])])),
    Some(MetafileContent::Mixed)
  );
}

#[test]
fn two_bitmaps_are_mixed() {
  assert_eq!(
    metafile_content(&emf(&[(81, stretched(640, 480)), (81, stretched(10, 10))])),
    Some(MetafileContent::Mixed)
  );
}

#[test]
fn a_blit_through_a_mask_is_mixed() {
  assert_eq!(
    metafile_content(&emf(&[(78, vec![0u8; 120])])),
    Some(MetafileContent::Mixed)
  );
}

#[test]
fn nothing_known_is_a_drawing() {
  assert_eq!(metafile_content(&emf(&[])), Some(MetafileContent::Drawing));
  // A comment record, which is where an EMF+ keeps everything it draws.
  let mut comment = vec![0u8; 4];
  comment.extend_from_slice(b"EMF+");
  comment.extend_from_slice(&[0u8; 16]);
  assert_eq!(
    metafile_content(&emf(&[(70, comment)])),
    Some(MetafileContent::Drawing)
  );
}

#[test]
fn a_bitmap_whose_header_states_no_size_is_mixed() {
  assert_eq!(
    metafile_content(&emf(&[(81, stretched(0, 480))])),
    Some(MetafileContent::Mixed)
  );
}

#[test]
fn a_record_past_the_end_stops_the_walk() {
  let mut bytes = emf(&[(81, stretched(640, 480))]);
  // The bitmap record now claims more bytes than the file has.
  bytes[92..96].copy_from_slice(&1_000_000u32.to_le_bytes());
  assert_eq!(metafile_content(&bytes), Some(MetafileContent::Drawing));
  // And one cut off in the middle of its header.
  assert_eq!(
    metafile_content(&emf(&[(81, stretched(640, 480))])[..100]),
    Some(MetafileContent::Drawing)
  );
}

#[test]
fn a_placeable_wmf_with_one_bitmap_is_a_bitmap() {
  assert_eq!(
    metafile_content(&wmf(&[(0x0F43, stretched_wmf(300, 200))])),
    Some(MetafileContent::Bitmap {
      width: 300,
      height: 200
    })
  );
  assert_eq!(
    metafile_content(&wmf(&[
      (0x0F43, stretched_wmf(300, 200)),
      (0x0A32, vec![0u8; 12])
    ])),
    Some(MetafileContent::Mixed)
  );
}

#[test]
fn a_wmf_of_text_and_lines_is_a_drawing() {
  let records = [(0x0A32, vec![0u8; 12]), (0x0213, vec![0u8; 4])];
  assert_eq!(
    metafile_content(&wmf(&records)),
    Some(MetafileContent::Drawing)
  );
  // The same without the placeable header in front.
  assert_eq!(
    metafile_content(&wmf(&records)[22..]),
    Some(MetafileContent::Drawing)
  );
}

#[test]
fn a_wmf_blit_with_no_bitmap_is_a_fill() {
  // Function 0x0B41 in exactly (0x0B41 >> 8) + 3 words carries no bitmap.
  let fill = (0x0B41u16, vec![0u8; 22]);
  assert_eq!(
    metafile_content(&wmf(&[fill, (0x0F43, stretched_wmf(300, 200))])),
    Some(MetafileContent::Bitmap {
      width: 300,
      height: 200
    })
  );
}

#[test]
fn what_is_no_metafile_is_none() {
  assert_eq!(
    metafile_content(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
    None
  );
  assert_eq!(metafile_content(&[]), None);
  assert_eq!(metafile_content(&[1, 0, 0, 0]), None);
}

#[test]
fn moving_the_pen_draws_nothing() {
  // A wrapper that sets where the pen is before it paints its one bitmap is still a wrapper.
  assert_eq!(
    metafile_content(&emf(&[(27, vec![0u8; 8]), (81, stretched(640, 480))])),
    Some(MetafileContent::Bitmap {
      width: 640,
      height: 480
    })
  );
}

#[test]
fn an_arc_swept_from_an_angle_is_drawn() {
  assert_eq!(
    metafile_content(&emf(&[(41, vec![0u8; 20])])),
    Some(MetafileContent::Drawing)
  );
  assert_eq!(
    metafile_content(&emf(&[(41, vec![0u8; 20]), (81, stretched(640, 480))])),
    Some(MetafileContent::Mixed)
  );
}

#[test]
fn a_bitmap_with_an_older_header_states_its_size_in_two_bytes_each() {
  let mut record = vec![0u8; 72];
  record[40..44].copy_from_slice(&80u32.to_le_bytes());
  record[44..48].copy_from_slice(&12u32.to_le_bytes());
  record[48..52].copy_from_slice(&92u32.to_le_bytes());
  record[52..56].copy_from_slice(&4u32.to_le_bytes());
  record.extend_from_slice(&12u32.to_le_bytes());
  record.extend_from_slice(&300u16.to_le_bytes());
  record.extend_from_slice(&200u16.to_le_bytes());
  record.extend_from_slice(&[1, 0, 24, 0, 0, 0, 0, 0]);
  assert_eq!(
    metafile_content(&emf(&[(81, record)])),
    Some(MetafileContent::Bitmap {
      width: 300,
      height: 200
    })
  );
}
