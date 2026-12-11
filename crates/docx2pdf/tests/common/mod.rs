//! Word files and metafiles made in code, and the public fixtures, for the tests of whole
//! conversions.

// Each test file uses its own share of these.
#![allow(dead_code)]

use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const NAMESPACES: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture""#;
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const WORD: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml";

/// A letter-size section with one-inch margins, to end a body with. `references` names the
/// headers and footers it uses, and `title_page` gives its first page ones of its own.
pub fn section(references: &str, title_page: bool) -> String {
  let title_page = if title_page { "<w:titlePg/>" } else { "" };
  format!(
    r#"<w:sectPr>{references}<w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720"/>{title_page}</w:sectPr>"#
  )
}

/// A paragraph holding one run of `text`.
pub fn p(text: &str) -> String {
  format!(r#"<w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#)
}

/// A paragraph holding one picture an inch square. `source` is how the picture names its
/// bytes: `r:embed="rId1"` for a part of the package, `r:link="rId1"` for one outside it.
pub fn picture(source: &str) -> String {
  format!(
    r#"<w:p><w:r><w:drawing><wp:inline><wp:extent cx="914400" cy="914400"/><wp:docPr id="1" name="Picture 1"/><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="Picture 1"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip {source}/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="914400" cy="914400"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#
  )
}

/// A header, a footer or the comments part: `inside` within the root element `root`.
pub fn part(root: &str, inside: &str) -> String {
  format!(r#"<?xml version="1.0" encoding="UTF-8"?><w:{root} {NAMESPACES}>{inside}</w:{root}>"#)
}

/// What a part is to the body, from its path: the last word of the relationship type, and the
/// content type when the part needs one of its own.
fn kind_of(path: &str) -> (&'static str, Option<String>) {
  let name = path.rsplit('/').next().unwrap_or(path);
  if name.starts_with("header") {
    ("header", Some(format!("{WORD}.header+xml")))
  } else if name.starts_with("footer") {
    ("footer", Some(format!("{WORD}.footer+xml")))
  } else if name == "comments.xml" {
    ("comments", Some(format!("{WORD}.comments+xml")))
  } else if path.contains("/charts/") {
    (
      "chart",
      Some("application/vnd.openxmlformats-officedocument.drawingml.chart+xml".to_owned()),
    )
  } else {
    ("image", None)
  }
}

/// The main part of a Word file, whole: `body` is what stands inside `w:body`.
pub fn document_xml(body: &str) -> String {
  format!(
    r#"<?xml version="1.0" encoding="UTF-8"?><w:document {NAMESPACES}><w:body>{body}</w:body></w:document>"#
  )
}

/// A Word file: `body` is what stands inside `w:body`, and each of `parts` is a path in the
/// package with what the part holds. The parts are related to the body as `rId1`, `rId2`, and
/// so on in the order given, as a header, a footer, the comments, or a picture by their path,
/// and `body` names them by those ids. A path that starts with `https://` is a picture outside
/// the package: a relationship, and no part. A path that starts with `!` is a part put in the
/// package that nothing names.
pub fn docx(body: &str, parts: &[(&str, &[u8])]) -> Vec<u8> {
  docx_at("word/document.xml", body, parts)
}

/// A Word file as [`docx`] makes one, with its main part at `main` in the package.
pub fn docx_at(main: &str, body: &str, parts: &[(&str, &[u8])]) -> Vec<u8> {
  let mut overrides = String::new();
  let mut relationships = String::new();
  let named = parts.iter().filter(|(path, _)| !path.starts_with('!'));
  for ((path, _), id) in named.zip(1u32..) {
    let (kind, content_type) = kind_of(path);
    if path.starts_with("https://") {
      relationships.push_str(&format!(
        r#"<Relationship Id="rId{id}" Type="{RELATIONSHIPS}/image" Target="{path}" TargetMode="External"/>"#
      ));
      continue;
    }
    let target = path.strip_prefix("word/").unwrap_or(path);
    relationships.push_str(&format!(
      r#"<Relationship Id="rId{id}" Type="{RELATIONSHIPS}/{kind}" Target="{target}"/>"#
    ));
    if let Some(content_type) = content_type {
      overrides.push_str(&format!(
        r#"<Override PartName="/{path}" ContentType="{content_type}"/>"#
      ));
    }
  }
  let content_types = format!(
    r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="emf" ContentType="image/x-emf"/><Override PartName="/{main}" ContentType="{WORD}.document.main+xml"/>{overrides}</Types>"#
  );
  let root = format!(
    r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{RELATIONSHIPS}/officeDocument" Target="{main}"/></Relationships>"#
  );
  let document = document_xml(body);
  let (folder, file) = main.rsplit_once('/').unwrap_or(("", main));
  let body_relationships = format!(
    r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relationships}</Relationships>"#
  );
  let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
  let mut put = |name: &str, bytes: &[u8]| {
    zip.start_file(name, SimpleFileOptions::default()).unwrap();
    zip.write_all(bytes).unwrap();
  };
  put("[Content_Types].xml", content_types.as_bytes());
  put("_rels/.rels", root.as_bytes());
  put(main, document.as_bytes());
  put(
    &format!("{folder}/_rels/{file}.rels"),
    body_relationships.as_bytes(),
  );
  for (path, bytes) in parts {
    if !path.starts_with("https://") {
      put(path.strip_prefix('!').unwrap_or(path), bytes);
    }
  }
  zip.finish().unwrap().into_inner()
}

const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";

/// A paragraph holding one chart five inches by three, whose part the body names `rId1`.
pub fn chart_in_text() -> String {
  format!(
    r#"<w:p><w:r><w:drawing><wp:inline><wp:extent cx="4572000" cy="2743200"/><wp:docPr id="1" name="Chart 1"/><a:graphic><a:graphicData uri="{CHART}"><c:chart xmlns:c="{CHART}" r:id="rId1"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#
  )
}

/// A chart part of one series, `Supplier`, over the categories `Seven` and `Eight`, with the
/// values 3 and 5. `kind` is the kind of chart as the format names it: `bar`, `pie`, `stock`.
/// Its title, when it has one, is `Crates Packed`.
pub fn chart_part(kind: &str, title: bool, legend: bool) -> String {
  let title = if title {
    r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:r><a:t>Crates Packed</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#
  } else {
    ""
  };
  let legend = if legend {
    r#"<c:legend><c:legendPos val="r"/></c:legend>"#
  } else {
    ""
  };
  let shape = match kind {
    "pie" | "doughnut" => r#"<c:varyColors val="1"/>"#,
    _ => r#"<c:barDir val="col"/><c:grouping val="clustered"/>"#,
  };
  format!(
    r#"<?xml version="1.0" encoding="UTF-8"?><c:chartSpace xmlns:c="{CHART}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:chart>{title}<c:autoTitleDeleted val="0"/><c:plotArea><c:layout/><c:{kind}Chart>{shape}<c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:strRef><c:f>Sheet1!$B$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>Supplier</c:v></c:pt></c:strCache></c:strRef></c:tx><c:cat><c:strRef><c:f>Sheet1!$A$2:$A$3</c:f><c:strCache><c:ptCount val="2"/><c:pt idx="0"><c:v>Seven</c:v></c:pt><c:pt idx="1"><c:v>Eight</c:v></c:pt></c:strCache></c:strRef></c:cat><c:val><c:numRef><c:f>Sheet1!$B$2:$B$3</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="2"/><c:pt idx="0"><c:v>3</c:v></c:pt><c:pt idx="1"><c:v>5</c:v></c:pt></c:numCache></c:numRef></c:val></c:ser><c:axId val="1"/><c:axId val="2"/></c:{kind}Chart><c:catAx><c:axId val="1"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="b"/><c:crossAx val="2"/></c:catAx><c:valAx><c:axId val="2"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="0"/><c:axPos val="l"/><c:crossAx val="1"/></c:valAx></c:plotArea>{legend}<c:plotVisOnly val="1"/></c:chart></c:chartSpace>"#
  )
}

/// A paragraph holding one picture as [`picture`] makes one, with `inside` within its
/// `a:blip`: the extensions a picture carries.
pub fn picture_holding(source: &str, inside: &str) -> String {
  picture(source).replace(
    &format!("<a:blip {source}/>"),
    &format!("<a:blip {source}>{inside}</a:blip>"),
  )
}

/// A gray PNG of `width` by `height` pixels, every one black: a real file any reader decodes.
pub fn png(width: u32, height: u32) -> Vec<u8> {
  fn crc(bytes: &[u8]) -> u32 {
    let mut crc = u32::MAX;
    for byte in bytes {
      crc ^= u32::from(*byte);
      for _ in 0..8 {
        crc = if crc & 1 == 1 {
          (crc >> 1) ^ 0xEDB8_8320
        } else {
          crc >> 1
        };
      }
    }
    !crc
  }
  fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    let mut out = u32::try_from(data.len()).unwrap().to_be_bytes().to_vec();
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc(&body).to_be_bytes());
    out
  }
  // Each row is a filter byte and then its pixels, all zero.
  let rows = vec![0u8; usize::try_from(height * (width + 1)).unwrap()];
  // The rows as a zlib stream of stored blocks, which need no compressor to write.
  let mut stream = vec![0x78, 0x01];
  let mut blocks = rows.chunks(65_535).peekable();
  while let Some(block) = blocks.next() {
    let length = u16::try_from(block.len()).unwrap();
    stream.push(u8::from(blocks.peek().is_none()));
    stream.extend_from_slice(&length.to_le_bytes());
    stream.extend_from_slice(&(!length).to_le_bytes());
    stream.extend_from_slice(block);
  }
  let (mut a, mut b) = (1u32, 0u32);
  for byte in &rows {
    a = (a + u32::from(*byte)) % 65_521;
    b = (b + a) % 65_521;
  }
  stream.extend_from_slice(&((b << 16) | a).to_be_bytes());
  let mut header = width.to_be_bytes().to_vec();
  header.extend_from_slice(&height.to_be_bytes());
  header.extend_from_slice(&[8, 0, 0, 0, 0]);
  let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
  out.extend_from_slice(&chunk(b"IHDR", &header));
  out.extend_from_slice(&chunk(b"IDAT", &stream));
  out.extend_from_slice(&chunk(b"IEND", &[]));
  out
}

/// An EMF: its header record, the records given by type and payload, and the end record.
pub fn emf(records: &[(u32, Vec<u8>)]) -> Vec<u8> {
  let mut header = vec![0u8; 80];
  header[32..36].copy_from_slice(b" EMF");
  let ends = [(1u32, header), (14u32, vec![0u8; 12])];
  let mut out = Vec::new();
  for (kind, payload) in std::iter::once(&ends[0])
    .chain(records)
    .chain(std::iter::once(&ends[1]))
  {
    let size = u32::try_from(8 + payload.len()).unwrap();
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(payload);
  }
  out
}

/// A file under `crates/`, by its path from there.
pub fn sibling(path: &str) -> Vec<u8> {
  let full = format!("{}/../{path}", env!("CARGO_MANIFEST_DIR"));
  std::fs::read(&full).unwrap_or_else(|e| panic!("{full}: {e}"))
}

/// One of the public Word fixtures.
pub fn fixture(name: &str) -> Vec<u8> {
  sibling(&format!("docxdown-node/__test__/fixtures/{name}"))
}
