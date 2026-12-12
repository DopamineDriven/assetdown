//! Workbooks for the tests, built a record at a time.

use md5::{Digest, Md5};
use sha1::Sha1;

use crate::crypt::Key;

/// One record: its number, the length of its data, and the data.
pub(crate) fn record(id: u16, data: &[u8]) -> Vec<u8> {
  let mut out = id.to_le_bytes().to_vec();
  out.extend(u16::try_from(data.len()).unwrap().to_le_bytes());
  out.extend(data);
  out
}

fn joined(parts: &[&[u8]]) -> Vec<u8> {
  parts.concat()
}

/// The characters of a string after its count: a byte that says how they are kept, and then
/// one byte to a character when every one fits in a byte, or two.
pub(crate) fn characters(text: &str) -> Vec<u8> {
  let units: Vec<u16> = text.encode_utf16().collect();
  if units.iter().all(|unit| *unit < 256) {
    let mut out = vec![0u8];
    out.extend(units.iter().map(|unit| *unit as u8));
    out
  } else {
    let mut out = vec![1u8];
    out.extend(units.iter().flat_map(|unit| unit.to_le_bytes()));
    out
  }
}

/// A string with its count in two bytes.
pub(crate) fn text(text: &str) -> Vec<u8> {
  let count = u16::try_from(text.encode_utf16().count()).unwrap();
  joined(&[&count.to_le_bytes(), &characters(text)])
}

/// A string with its count in one byte.
pub(crate) fn short_text(text: &str) -> Vec<u8> {
  let count = u8::try_from(text.encode_utf16().count()).unwrap();
  joined(&[&[count], &characters(text)])
}

pub(crate) const GLOBALS: u16 = 0x0005;
pub(crate) const WORKSHEET: u16 = 0x0010;
pub(crate) const CHART: u16 = 0x0020;

/// The record that opens a run of records, for the version of Excel 97 to 2003.
pub(crate) fn bof(kind: u16) -> Vec<u8> {
  bof_of(0x0600, kind)
}

pub(crate) fn bof_of(version: u16, kind: u16) -> Vec<u8> {
  let mut data = version.to_le_bytes().to_vec();
  data.extend(kind.to_le_bytes());
  data.extend([0u8; 12]);
  record(0x0809, &data)
}

pub(crate) fn eof() -> Vec<u8> {
  record(0x000A, &[])
}

fn cell(id: u16, row: u16, col: u16, xf: u16, value: &[u8]) -> Vec<u8> {
  record(
    id,
    &joined(&[
      &row.to_le_bytes(),
      &col.to_le_bytes(),
      &xf.to_le_bytes(),
      value,
    ]),
  )
}

pub(crate) fn number(row: u16, col: u16, xf: u16, value: f64) -> Vec<u8> {
  cell(0x0203, row, col, xf, &value.to_le_bytes())
}

pub(crate) fn rk(row: u16, col: u16, xf: u16, value: u32) -> Vec<u8> {
  cell(0x027E, row, col, xf, &value.to_le_bytes())
}

/// A row of numbers kept the short way, from the column `first` on, each with its style.
pub(crate) fn mulrk(row: u16, first: u16, values: &[(u16, u32)]) -> Vec<u8> {
  let mut data = row.to_le_bytes().to_vec();
  data.extend(first.to_le_bytes());
  for (xf, value) in values {
    data.extend(xf.to_le_bytes());
    data.extend(value.to_le_bytes());
  }
  let last = first + u16::try_from(values.len()).unwrap() - 1;
  data.extend(last.to_le_bytes());
  record(0x00BD, &data)
}

pub(crate) fn label_sst(row: u16, col: u16, xf: u16, index: u32) -> Vec<u8> {
  cell(0x00FD, row, col, xf, &index.to_le_bytes())
}

pub(crate) fn label(row: u16, col: u16, xf: u16, value: &str) -> Vec<u8> {
  cell(0x0204, row, col, xf, &text(value))
}

pub(crate) fn blank(row: u16, col: u16, xf: u16) -> Vec<u8> {
  cell(0x0201, row, col, xf, &[])
}

pub(crate) fn boolean(row: u16, col: u16, xf: u16, on: bool) -> Vec<u8> {
  cell(0x0205, row, col, xf, &[u8::from(on), 0])
}

pub(crate) fn error(row: u16, col: u16, xf: u16, code: u8) -> Vec<u8> {
  cell(0x0205, row, col, xf, &[code, 1])
}

/// The formula tokens of a cell that follows the shared formula whose first cell is here.
pub(crate) fn follows(row: u16, col: u16) -> Vec<u8> {
  joined(&[&[0x01], &row.to_le_bytes(), &col.to_le_bytes()])
}

/// A formula cell: the result it was left with, and its tokens.
pub(crate) fn formula(row: u16, col: u16, xf: u16, result: [u8; 8], tokens: &[u8]) -> Vec<u8> {
  let mut value = result.to_vec();
  value.extend([0u8; 6]);
  value.extend(u16::try_from(tokens.len()).unwrap().to_le_bytes());
  value.extend(tokens);
  cell(0x0006, row, col, xf, &value)
}

/// A formula's result that is not a number: 0 text (which follows in a record of its own),
/// 1 a boolean, 2 an error, 3 text with nothing in it.
pub(crate) fn result_of(kind: u8, value: u8) -> [u8; 8] {
  [kind, 0, value, 0, 0, 0, 0xFF, 0xFF]
}

/// The text a formula gave, in the record that follows the formula's.
pub(crate) fn string(value: &str) -> Vec<u8> {
  record(0x0207, &text(value))
}

/// The table of the strings cells share, in one record.
pub(crate) fn sst(strings: &[&str]) -> Vec<u8> {
  let count = u32::try_from(strings.len()).unwrap().to_le_bytes();
  let mut data = joined(&[&count, &count]);
  for string in strings {
    data.extend(text(string));
  }
  record(0x00FC, &data)
}

pub(crate) fn font(name: &str, twips: u16, bold: bool, italic: bool) -> Vec<u8> {
  let weight: u16 = if bold { 700 } else { 400 };
  let flags: u16 = if italic { 0x0002 } else { 0 };
  record(
    0x0031,
    &joined(&[
      &twips.to_le_bytes(),
      &flags.to_le_bytes(),
      &0x7FFFu16.to_le_bytes(),
      &weight.to_le_bytes(),
      &[0u8; 6],
      &short_text(name),
    ]),
  )
}

/// A number format the file defines: its number and its code.
pub(crate) fn format(id: u16, code: &str) -> Vec<u8> {
  record(0x041E, &joined(&[&id.to_le_bytes(), &text(code)]))
}

/// A cell format: the font and the number format it selects, how it is aligned (the byte the
/// file keeps: three bits across, one for wrapping, three for up and down), and its indent.
pub(crate) fn xf(font: u16, format: u16, alignment: u8, indent: u8) -> Vec<u8> {
  let mut data = joined(&[&font.to_le_bytes(), &format.to_le_bytes(), &[0u8; 2]]);
  data.extend([alignment, 0, indent]);
  data.resize(20, 0);
  record(0x00E0, &data)
}

/// A name the workbook defines for the sheet numbered `sheet` from 1, or for none with 0.
pub(crate) fn name(builtin: Option<u8>, own: &str, sheet: u16, tokens: &[u8]) -> Vec<u8> {
  let (flags, spelled): (u16, Vec<u8>) = match builtin {
    Some(code) => (0x0020, vec![0, code]),
    None => (0, characters(own)),
  };
  let count = match builtin {
    Some(_) => 1,
    None => u8::try_from(own.encode_utf16().count()).unwrap(),
  };
  let mut data = flags.to_le_bytes().to_vec();
  data.extend([0, count]);
  data.extend(u16::try_from(tokens.len()).unwrap().to_le_bytes());
  data.extend([0u8; 2]);
  data.extend(sheet.to_le_bytes());
  data.extend([0u8; 4]);
  data.extend(spelled);
  data.extend(tokens);
  record(0x0018, &data)
}

/// The token for a range of one sheet: rows `rows.0` to `rows.1`, columns `cols.0` to `cols.1`.
pub(crate) fn area(rows: (u16, u16), cols: (u16, u16)) -> Vec<u8> {
  joined(&[
    &[0x3B],
    &0u16.to_le_bytes(),
    &rows.0.to_le_bytes(),
    &rows.1.to_le_bytes(),
    &cols.0.to_le_bytes(),
    &cols.1.to_le_bytes(),
  ])
}

/// The first and last row and column that a sheet says it uses, the last ones one past.
pub(crate) fn dimensions(rows: (u32, u32), cols: (u16, u16)) -> Vec<u8> {
  record(
    0x0200,
    &joined(&[
      &rows.0.to_le_bytes(),
      &rows.1.to_le_bytes(),
      &cols.0.to_le_bytes(),
      &cols.1.to_le_bytes(),
      &[0u8; 2],
    ]),
  )
}

/// The columns from `first` to `last`: their width in 256ths of a character, and whether
/// they are hidden.
pub(crate) fn colinfo(first: u16, last: u16, width: u16, hidden: bool) -> Vec<u8> {
  record(
    0x007D,
    &joined(&[
      &first.to_le_bytes(),
      &last.to_le_bytes(),
      &width.to_le_bytes(),
      &0u16.to_le_bytes(),
      &u16::from(hidden).to_le_bytes(),
      &[0u8; 2],
    ]),
  )
}

/// A row: its height as the file keeps it (twips, with the top bit set for a row left at the
/// default), and whether it is hidden.
pub(crate) fn row(index: u16, height: u16, hidden: bool) -> Vec<u8> {
  let flags: u16 = if hidden { 0x0020 } else { 0 };
  record(
    0x0208,
    &joined(&[
      &index.to_le_bytes(),
      &[0u8; 4],
      &height.to_le_bytes(),
      &[0u8; 4],
      &flags.to_le_bytes(),
      &[0u8; 2],
    ]),
  )
}

/// Merged ranges, each rows first to last and columns first to last.
pub(crate) fn merged(ranges: &[(u16, u16, u16, u16)]) -> Vec<u8> {
  let mut data = u16::try_from(ranges.len()).unwrap().to_le_bytes().to_vec();
  for (r0, r1, c0, c1) in ranges {
    for value in [r0, r1, c0, c1] {
      data.extend(value.to_le_bytes());
    }
  }
  record(0x00E5, &data)
}

/// An object on the sheet, of the kind the file numbers: 8 a picture, 5 a chart, 25 a note.
pub(crate) fn object(kind: u16) -> Vec<u8> {
  let mut data = joined(&[
    &0x0015u16.to_le_bytes(),
    &0x0012u16.to_le_bytes(),
    &kind.to_le_bytes(),
  ]);
  data.resize(22, 0);
  record(0x005D, &data)
}

/// The object a note's text hangs from, under the number the note names it by.
pub(crate) fn note_object(number: u16) -> Vec<u8> {
  let mut data = joined(&[
    &0x0015u16.to_le_bytes(),
    &0x0012u16.to_le_bytes(),
    &25u16.to_le_bytes(),
    &number.to_le_bytes(),
  ]);
  data.resize(22, 0);
  record(0x005D, &data)
}

/// The text of the object before it: how many characters it has, then the characters in
/// records of their own (the first `split` of them in one record and the rest in the next,
/// where a split is asked for), then how they are set.
pub(crate) fn object_text(text: &str, split: Option<usize>) -> Vec<u8> {
  let count = u16::try_from(text.encode_utf16().count()).unwrap();
  let mut stated = vec![0u8; 18];
  stated[10..12].copy_from_slice(&count.to_le_bytes());
  stated[12..14].copy_from_slice(&16u16.to_le_bytes());
  let mut out = record(0x01B6, &stated);
  match split {
    Some(at) => {
      let (first, rest): (String, String) = (
        text.chars().take(at).collect(),
        text.chars().skip(at).collect(),
      );
      out.extend(record(0x003C, &characters(&first)));
      out.extend(record(0x003C, &characters(&rest)));
    }
    None => out.extend(record(0x003C, &characters(text))),
  }
  out.extend(record(0x003C, &[0u8; 16]));
  out
}

/// A note on a cell: the cell, the number of the object that holds its text, and who wrote it.
pub(crate) fn note(row: u16, col: u16, object: u16, author: &str) -> Vec<u8> {
  let mut data = joined(&[
    &row.to_le_bytes(),
    &col.to_le_bytes(),
    &0u16.to_le_bytes(),
    &object.to_le_bytes(),
    &text(author),
  ]);
  data.push(0);
  record(0x001C, &data)
}

/// A sheet of a workbook under construction.
pub(crate) struct SheetSpec {
  name: String,
  /// 0 shown, 1 hidden, 2 hidden so that only a program can show it.
  visibility: u8,
  kind: u16,
  records: Vec<u8>,
}

/// How a workbook under construction is locked: by RC4 under a key made by MD5, or under a
/// key of so many bits made by SHA-1.
#[derive(Clone, Copy)]
pub(crate) enum Locking {
  Rc4,
  CryptoApi { key_bits: u32 },
}

/// The record that states a lock a password opens, and what the password makes under it.
fn lock_stated(password: &str, how: Locking) -> (Vec<u8>, Key) {
  let nth = |at: usize| u8::try_from(at).unwrap();
  let salt: [u8; 16] = std::array::from_fn(|at| 0x40 + nth(at));
  let verifier: [u8; 16] = std::array::from_fn(|at| 0xA0 ^ (nth(at) * 7));
  let (key, hash) = match how {
    Locking::Rc4 => (Key::rc4(password, &salt), Md5::digest(verifier).to_vec()),
    Locking::CryptoApi { key_bits } => (
      Key::crypto_api(password, &salt, usize::try_from(key_bits / 8).unwrap()),
      Sha1::digest(verifier).to_vec(),
    ),
  };
  // The verifier and its hash are kept encrypted, one after the other, under the key of
  // the first stretch.
  let over = key.stream_of(0);
  let kept: Vec<u8> = verifier
    .iter()
    .chain(&hash)
    .zip(over)
    .map(|(byte, over)| byte ^ over)
    .collect();
  let stated = match how {
    Locking::Rc4 => joined(&[&[1u8, 0, 1, 0, 1, 0][..], &salt, &kept]),
    Locking::CryptoApi { key_bits } => {
      let provider: Vec<u8> = "Provider\0"
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
      // Flags, nothing more, the cipher, the hash, the size of the key, the kind of
      // provider, two words kept back, and the provider's name.
      let header = joined(&[
        &4u32.to_le_bytes()[..],
        &0u32.to_le_bytes(),
        &0x6801u32.to_le_bytes(),
        &0x8004u32.to_le_bytes(),
        &key_bits.to_le_bytes(),
        &1u32.to_le_bytes(),
        &[0u8; 8],
        &provider,
      ]);
      joined(&[
        &[1u8, 0, 2, 0, 2, 0][..],
        &4u32.to_le_bytes(),
        &u32::try_from(header.len()).unwrap().to_le_bytes(),
        &header,
        &16u32.to_le_bytes(),
        &salt,
        &kept[..16],
        &20u32.to_le_bytes(),
        &kept[16..],
      ])
    }
  };
  (record(0x002F, &stated), key)
}

/// Encrypt a workbook's records as the format says to, written apart from the reader's way
/// of undoing it: every byte of every record's data after the record that states the lock,
/// under the key of the stretch of 1024 bytes of the stream the byte is in. Left as they
/// are: the four bytes that head each record, seven records whole, and the four bytes of
/// the record that lists a sheet that say where the sheet's records start.
fn encrypt(stream: &mut [u8], key: &Key) {
  let mut at = 0;
  let mut locked = false;
  while at + 4 <= stream.len() {
    let id = u16::from_le_bytes([stream[at], stream[at + 1]]);
    let length = usize::from(u16::from_le_bytes([stream[at + 2], stream[at + 3]]));
    let end = (at + 4 + length).min(stream.len());
    let never = [0x0809, 0x002F, 0x00E1, 0x0194, 0x0195, 0x0196, 0x0138].contains(&id);
    if locked && !never {
      let from = if id == 0x0085 { at + 8 } else { at + 4 };
      for place in from..end {
        let over = key.stream_of(u32::try_from(place / 1024).unwrap());
        stream[place] ^= over[place % 1024];
      }
    }
    locked |= id == 0x002F;
    at = end;
  }
}

/// A workbook under construction: the records of the workbook itself, and its sheets.
#[derive(Default)]
pub(crate) struct Book {
  globals: Vec<u8>,
  sheets: Vec<SheetSpec>,
  version: Option<u16>,
  /// The password the workbook is locked with, and how.
  lock: Option<(String, Locking)>,
}

impl Book {
  pub fn new() -> Self {
    Book::default()
  }

  /// A record of the workbook itself.
  pub fn global(mut self, record: Vec<u8>) -> Self {
    self.globals.extend(record);
    self
  }

  pub fn sheet(self, name: &str, records: &[Vec<u8>]) -> Self {
    self.sheet_of(name, 0, WORKSHEET, records)
  }

  pub fn sheet_of(mut self, name: &str, visibility: u8, kind: u16, records: &[Vec<u8>]) -> Self {
    self.sheets.push(SheetSpec {
      name: name.to_string(),
      visibility,
      kind,
      records: records.concat(),
    });
    self
  }

  /// The version the workbook says it is, where a test wants one that is not Excel 97's.
  pub fn version(mut self, version: u16) -> Self {
    self.version = Some(version);
    self
  }

  /// Lock the workbook with a password.
  pub fn locked(mut self, password: &str, how: Locking) -> Self {
    self.lock = Some((password.to_string(), how));
    self
  }

  /// The record that lists a sheet: where its records start, how it is shown, and its name.
  fn bound(sheet: &SheetSpec, at: usize) -> Vec<u8> {
    let kind = match sheet.kind {
      CHART => 2,
      _ => 0,
    };
    record(
      0x0085,
      &joined(&[
        &u32::try_from(at).unwrap().to_le_bytes(),
        &[sheet.visibility, kind],
        &short_text(&sheet.name),
      ]),
    )
  }

  /// The stream of records: the workbook's own, and then each sheet's.
  pub fn stream(&self) -> Vec<u8> {
    let version = self.version.unwrap_or(0x0600);
    let listed: usize = self
      .sheets
      .iter()
      .map(|sheet| Book::bound(sheet, 0).len())
      .sum();
    // The record that states a lock comes straight after the one that opens the records.
    let lock = self
      .lock
      .as_ref()
      .map(|(password, how)| lock_stated(password, *how));
    let stated = lock.as_ref().map_or(&[][..], |(stated, _)| stated);
    let mut at = bof(GLOBALS).len() + stated.len() + self.globals.len() + listed + eof().len();
    let mut out = bof_of(version, GLOBALS);
    out.extend(stated);
    out.extend(&self.globals);
    let mut bodies = Vec::new();
    for sheet in &self.sheets {
      out.extend(Book::bound(sheet, at));
      let body = joined(&[&bof_of(version, sheet.kind), &sheet.records, &eof()]);
      at += body.len();
      bodies.push(body);
    }
    out.extend(eof());
    out.extend(bodies.concat());
    if let Some((_, key)) = &lock {
      encrypt(&mut out, key);
    }
    out
  }

  /// The file: a compound file with the records in its `Workbook` stream.
  pub fn file(&self) -> Vec<u8> {
    cfbdown::compound(&[("Workbook", &self.stream())]).unwrap()
  }
}

/// A property stream of one set, in the Western code page: each property a number and
/// either text or a moment, in tenths of a microsecond since 1601.
pub(crate) fn properties(stated: &[(u32, Result<&str, u64>)]) -> Vec<u8> {
  let mut values: Vec<Vec<u8>> = vec![joined(&[
    &2u32.to_le_bytes(),
    &1252u16.to_le_bytes(),
    &[0; 2],
  ])];
  for (_, value) in stated {
    let mut kept = match value {
      Ok(text) => joined(&[
        &0x1Eu32.to_le_bytes(),
        &u32::try_from(text.len() + 1).unwrap().to_le_bytes(),
        text.as_bytes(),
        &[0],
      ]),
      Err(ticks) => joined(&[&0x40u32.to_le_bytes(), &ticks.to_le_bytes()]),
    };
    kept.resize(kept.len().next_multiple_of(4), 0);
    values.push(kept);
  }
  // The set: its length, how many properties, where each is, and then the values. The
  // first property is the code page.
  let ids = std::iter::once(1).chain(stated.iter().map(|(id, _)| *id));
  let mut at = 8 + values.len() * 8;
  let mut listed = Vec::new();
  for (id, value) in ids.zip(&values) {
    listed.extend(id.to_le_bytes());
    listed.extend(u32::try_from(at).unwrap().to_le_bytes());
    at += value.len();
  }
  let mut out = vec![0xFE, 0xFF, 0, 0];
  out.extend([0u8; 20]);
  out.extend(1u32.to_le_bytes());
  out.extend([0u8; 16]);
  out.extend(48u32.to_le_bytes());
  out.extend(u32::try_from(at).unwrap().to_le_bytes());
  out.extend(u32::try_from(values.len()).unwrap().to_le_bytes());
  out.extend(listed);
  out.extend(values.concat());
  out
}

/// The record that defines a formula many cells share, after the first of them: the rows
/// and the columns it covers, and its tokens.
pub(crate) fn shared_formula(rows: (u16, u16), cols: (u8, u8), tokens: &[u8]) -> Vec<u8> {
  record(
    0x04BC,
    &joined(&[
      &rows.0.to_le_bytes(),
      &rows.1.to_le_bytes(),
      &[cols.0, cols.1, 0, 0],
      &u16::try_from(tokens.len()).unwrap().to_le_bytes(),
      tokens,
    ]),
  )
}

/// The record that defines a formula a range of cells is filled by together.
pub(crate) fn array_formula(rows: (u16, u16), cols: (u8, u8), tokens: &[u8]) -> Vec<u8> {
  record(
    0x0221,
    &joined(&[
      &rows.0.to_le_bytes(),
      &rows.1.to_le_bytes(),
      &[cols.0, cols.1],
      &[0u8; 6],
      &u16::try_from(tokens.len()).unwrap().to_le_bytes(),
      tokens,
    ]),
  )
}

/// The workbook's own entry among the books its formulas refer to.
pub(crate) fn own_book(sheets: u16) -> Vec<u8> {
  record(
    0x01AE,
    &joined(&[&sheets.to_le_bytes(), &0x0401u16.to_le_bytes()]),
  )
}

/// The entry for the functions add-ins give, and one such function's name after it.
pub(crate) fn add_in_book(function: &str) -> Vec<u8> {
  joined(&[
    &record(
      0x01AE,
      &joined(&[&1u16.to_le_bytes(), &0x3A01u16.to_le_bytes()]),
    ),
    &record(0x0023, &joined(&[&[0u8; 6], &short_text(function)])),
  ])
}

/// Which sheets references name: for each, a book by its place, and its first and last sheet.
pub(crate) fn sheet_spans(spans: &[(u16, i16, i16)]) -> Vec<u8> {
  let mut data = u16::try_from(spans.len()).unwrap().to_le_bytes().to_vec();
  for (book, first, last) in spans {
    data.extend(book.to_le_bytes());
    data.extend(first.to_le_bytes());
    data.extend(last.to_le_bytes());
  }
  record(0x0017, &data)
}
