use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, Stream, dictionary};

use super::*;
use crate::layout::extract_layout;

/// How a content stream's `/Filter` is written.
#[derive(Debug, Clone, Copy)]
enum Written {
  Name,
  Array,
  ReferenceToName,
  ReferenceToArray,
  ArrayOfReferences,
}

fn show(text: &str, y: i64) -> Vec<Operation> {
  vec![
    Operation::new("BT", vec![]),
    Operation::new("Tf", vec!["F1".into(), 12.into()]),
    Operation::new("Td", vec![72.into(), y.into()]),
    Operation::new("Tj", vec![Object::string_literal(text)]),
    Operation::new("ET", vec![]),
  ]
}

fn deflated(bytes: &[u8]) -> Vec<u8> {
  let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
  encoder.write_all(bytes).unwrap();
  encoder.finish().unwrap()
}

/// A page of two lines whose content stream is deflated, saved as a file's bytes. `written`
/// says how the stream names its filter, and `extra` is added to the stream's dictionary.
fn deflated_page(written: Written, extra: Dictionary) -> Vec<u8> {
  let mut doc = Document::with_version("1.7");
  let pages_id = doc.new_object_id();
  let font_id = doc
    .add_object(dictionary! { "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica" });
  let operations = [
    show("Balance Owing 2,904.15", 700),
    show("Packed in Crate Seven", 676),
  ]
  .concat();
  let mut stream = Stream::new(extra, deflated(&Content { operations }.encode().unwrap()));
  let name = Object::Name(b"FlateDecode".to_vec());
  let filter = match written {
    Written::Name => name,
    Written::Array => Object::Array(vec![name]),
    Written::ReferenceToName => Object::Reference(doc.add_object(name)),
    Written::ReferenceToArray => Object::Reference(doc.add_object(Object::Array(vec![name]))),
    Written::ArrayOfReferences => Object::Array(vec![Object::Reference(doc.add_object(name))]),
  };
  stream.dict.set("Filter", filter);
  let content_id = doc.add_object(stream);
  let page_id = doc.add_object(dictionary! {
    "Type" => "Page", "Parent" => Object::Reference(pages_id),
    "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
    "Contents" => Object::Reference(content_id),
    "Resources" => dictionary! { "Font" => dictionary! { "F1" => Object::Reference(font_id) } },
  });
  doc.objects.insert(
    pages_id,
    Object::Dictionary(
      dictionary! { "Type" => "Pages", "Kids" => vec![Object::Reference(page_id)], "Count" => 1 },
    ),
  );
  let catalog =
    doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => Object::Reference(pages_id) });
  doc.trailer.set("Root", Object::Reference(catalog));
  let mut bytes = Vec::new();
  doc.save_to(&mut bytes).unwrap();
  bytes
}

fn lines_of(bytes: &[u8]) -> Vec<String> {
  let doc = load(bytes).unwrap();
  let pages = extract_layout(&doc);
  assert_eq!(pages[0].warnings, Vec::<String>::new());
  pages[0]
    .lines
    .iter()
    .map(|line| line.text.clone())
    .collect()
}

#[test]
fn a_page_reads_the_same_however_its_content_stream_names_its_filter() {
  for written in [
    Written::Name,
    Written::Array,
    Written::ReferenceToName,
    Written::ReferenceToArray,
    Written::ArrayOfReferences,
  ] {
    assert_eq!(
      lines_of(&deflated_page(written, Dictionary::new())),
      ["Balance Owing 2,904.15", "Packed in Crate Seven"],
      "{written:?}"
    );
  }
}

#[test]
fn parameters_written_as_references_are_written_out_and_a_shared_stream_stays_named() {
  let mut doc = Document::with_version("1.7");
  let columns = doc.add_object(Object::Integer(5));
  let shared = doc.add_object(Stream::new(Dictionary::new(), vec![1, 2, 3]));
  let parameters = doc.add_object(dictionary! {
    "Columns" => Object::Reference(columns),
    "JBIG2Globals" => Object::Reference(shared),
  });
  let filter = doc.add_object(Object::Name(b"JBIG2Decode".to_vec()));
  let picture = doc.add_object(Stream::new(
    dictionary! {
      "Filter" => Object::Reference(filter),
      "DecodeParms" => Object::Reference(parameters),
    },
    vec![0; 4],
  ));
  write_filters_out(&mut doc);
  let dict = &doc.get_object(picture).unwrap().as_stream().unwrap().dict;
  assert_eq!(
    dict.get(b"Filter").unwrap(),
    &Object::Name(b"JBIG2Decode".to_vec())
  );
  let written = dict.get(b"DecodeParms").unwrap().as_dict().unwrap();
  assert_eq!(written.get(b"Columns").unwrap(), &Object::Integer(5));
  // The tables a picture shares are a stream, and a stream is named by a reference.
  assert_eq!(
    written.get(b"JBIG2Globals").unwrap(),
    &Object::Reference(shared)
  );
}

#[test]
fn references_that_go_round_or_lead_nowhere_are_left_as_written() {
  let mut doc = Document::with_version("1.7");
  let (first, second) = (doc.new_object_id(), doc.new_object_id());
  doc.objects.insert(first, Object::Reference(second));
  doc.objects.insert(second, Object::Reference(first));
  let nowhere = doc.new_object_id();
  let round = doc.add_object(Stream::new(
    dictionary! { "Filter" => Object::Reference(first) },
    vec![0; 4],
  ));
  let lost = doc.add_object(Stream::new(
    dictionary! { "Filter" => Object::Reference(nowhere) },
    vec![0; 4],
  ));
  let plain = doc.add_object(Stream::new(
    dictionary! { "Filter" => "FlateDecode" },
    vec![0; 4],
  ));
  let before = doc.objects.clone();
  write_filters_out(&mut doc);
  // Neither names a filter that can be read, and a stream that names one plainly is not touched.
  for id in [round, lost] {
    let filter = doc
      .get_object(id)
      .unwrap()
      .as_stream()
      .unwrap()
      .dict
      .get(b"Filter")
      .unwrap();
    assert!(matches!(filter, Object::Reference(_)), "{filter:?}");
  }
  assert_eq!(doc.get_object(plain).unwrap(), before.get(&plain).unwrap());
}

#[test]
fn a_page_whose_content_cannot_be_read_says_so() {
  // A filter this reader has no way to undo, and one named by a reference that leads nowhere.
  for filter in [
    Object::Name(b"NoSuchDecode".to_vec()),
    Object::Reference((999, 0)),
  ] {
    let mut doc = load(&deflated_page(Written::Name, Dictionary::new())).unwrap();
    let content = doc
      .objects
      .iter()
      .find_map(|(id, object)| object.as_stream().ok().map(|_| *id))
      .unwrap();
    if let Some(Object::Stream(stream)) = doc.objects.get_mut(&content) {
      stream.dict.set("Filter", filter.clone());
    }
    let pages = extract_layout(&doc);
    assert_eq!(pages[0].words.len(), 0, "{filter:?}");
    assert_eq!(pages[0].warnings.len(), 1, "{filter:?}");
    let said = &pages[0].warnings[0];
    assert!(
      said.starts_with("page 1: a content stream ") && said.ends_with("was read as it is kept"),
      "{filter:?}: {said}"
    );
  }
}
