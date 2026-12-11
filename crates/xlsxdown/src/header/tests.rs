use super::*;
use crate::address::parse_cell_ref;
use crate::testing::Holds::{Date, Number, Text};
use crate::testing::{Holds, sheet};
use crate::workbook::{ColSpec, RowSpec};

/// The fourth of March 2031, as a sheet keeps days.
const MARCH_4: f64 = 47911.0;

fn at(reference: &str) -> CellAt {
  let (row, col) = parse_cell_ref(reference).unwrap();
  CellAt { sheet: 0, row, col }
}

/// The label, the value, and what the value reads as, of a pair found.
type Found<'a> = Option<(CellAt, CellAt, &'a str)>;

fn of(pair: &Option<Pair>) -> Found<'_> {
  pair
    .as_ref()
    .map(|pair| (pair.label, pair.value, pair.read.as_str()))
}

/// The number's pair, then the date's.
fn found(header: &Header) -> (Found<'_>, Found<'_>) {
  (of(&header.invoice_id), of(&header.invoice_date))
}

fn pairs(cells: &[(&str, Holds<'_>)]) -> Header {
  header(&sheet("Invoice", false, cells), 0)
}

#[test]
fn a_label_is_paired_with_the_next_cell_along_its_row_that_shows_anything() {
  let header = pairs(&[
    ("B2", Text("Invoice No:")),
    ("E2", Text("A-10045 REV 2")),
    ("B3", Text("Invoice Date:")),
    ("C3", Text("  ")),
    ("F3", Date(MARCH_4)),
    ("G3", Text("not this")),
  ]);
  assert_eq!(
    found(&header),
    (
      Some((at("B2"), at("E2"), "A-10045 REV 2")),
      Some((at("B3"), at("F3"), "2031-03-04")),
    )
  );
}

#[test]
fn a_cell_that_cannot_be_the_value_ends_the_pair_and_nothing_past_it_is_tried() {
  let header = pairs(&[
    ("A1", Text("Invoice Date:")),
    ("B1", Text("03/04/2031")),
    ("C1", Date(MARCH_4)),
    ("A2", Text("Invoice No:")),
    ("B2", Text("Due Date: 1")),
    ("C2", Text("A-10045")),
    ("A3", Text("Invoice #")),
    ("B3", Date(MARCH_4)),
    ("A4", Text("Invoice Number")),
    ("B4", Text("TBD")),
  ]);
  assert_eq!(
    found(&header),
    (None, None),
    "a date written as text is the page reader's; a label, a date, and words are no number"
  );
}

#[test]
fn only_a_cell_that_is_wholly_a_label_of_the_number_or_the_date_is_paired() {
  let header = pairs(&[
    ("A1", Text("Due Date:")),
    ("B1", Date(MARCH_4)),
    ("A2", Text("PO #:")),
    ("B2", Text("PO-77")),
    ("A3", Text("Invoice")),
    ("B3", Text("A-10045")),
    ("A4", Text("Invoice No: see")),
    ("B4", Text("A-10046")),
    ("A5", Number(5.0)),
    ("B5", Text("A-10047")),
  ]);
  assert_eq!(found(&header), (None, None));
}

#[test]
fn the_label_that_says_more_is_taken_and_of_two_alike_the_one_nearer_the_top() {
  let header = pairs(&[
    ("A1", Text("Date")),
    ("B1", Date(MARCH_4 - 1.0)),
    ("A2", Text("Invoice Date")),
    ("B2", Date(MARCH_4)),
    ("A3", Text("Date:")),
    ("B3", Date(MARCH_4 + 1.0)),
    ("A5", Text("Invoice No.")),
    ("B5", Text("A-1")),
    ("A6", Text("Invoice No:")),
    ("B6", Text("A-2")),
  ]);
  assert_eq!(
    found(&header),
    (
      Some((at("A5"), at("B5"), "A-1")),
      Some((at("A2"), at("B2"), "2031-03-04")),
    )
  );
}

#[test]
fn a_cell_in_a_hidden_row_or_column_is_neither_a_label_nor_a_value() {
  // Columns are counted from one where a sheet lists them.
  let hidden_column = |col: u32| ColSpec {
    min: col,
    max: col,
    width: 8.43,
    hidden: true,
  };
  let mut one = sheet(
    "Invoice",
    false,
    &[
      ("A1", Text("Invoice No:")),
      ("B1", Text("A-1")),
      ("C1", Text("A-2")),
      ("A2", Text("Invoice Date:")),
      ("B2", Date(MARCH_4)),
    ],
  );
  // Column B and row 2.
  one.cols.push(hidden_column(2));
  one.rows.insert(
    1,
    RowSpec {
      hidden: true,
      ..RowSpec::default()
    },
  );
  assert_eq!(
    found(&header(&one, 0)),
    (Some((at("A1"), at("C1"), "A-2")), None)
  );
}

#[test]
fn a_date_cell_that_keeps_a_time_of_day_gives_its_day() {
  let mut one = sheet("Invoice", false, &[("A1", Text("Invoice Date:"))]);
  let (row, col) = parse_cell_ref("B1").unwrap();
  let mut shown = one.cells[&parse_cell_ref("A1").unwrap()].clone();
  shown.value = CellValue::Date("2031-03-04T08:30:00".to_string());
  shown.text = "03/04/2031 8:30".to_string();
  one.cells.insert((row, col), shown);
  assert_eq!(
    found(&header(&one, 0)).1,
    Some((at("A1"), at("B1"), "2031-03-04"))
  );
}

#[test]
fn a_formula_that_calls_today_or_now_is_found_whatever_else_it_does() {
  assert_eq!(today_in("TODAY()"), Some(Today::Today));
  assert_eq!(today_in("(today())"), Some(Today::Today));
  assert_eq!(today_in("NOW()"), Some(Today::Now));
  assert_eq!(today_in("IF(A1=\"\",TODAY(),A1)"), Some(Today::Today));
  assert_eq!(
    today_in("INT( Now ( ) )"),
    None,
    "a name is followed at once by its bracket"
  );
  assert_eq!(today_in("TEXT(NOW(),\"mm/dd/yy\")"), Some(Today::Now));
  assert_eq!(today_in("A1+30"), None);
  assert_eq!(today_in("\"TODAY()\""), None, "quoted text is text");
  assert_eq!(today_in("SNOW()"), None, "another function");
  assert_eq!(today_in("TODAYS(1)"), None);
  assert_eq!(today_in("NOW"), None, "a name, not a call");
  assert_eq!(today_in(""), None);
}

#[test]
fn a_label_that_ends_its_row_is_paired_with_the_cell_before_it() {
  // A form with its values in one column and what each is in a column further along.
  let header = pairs(&[
    ("A2", Text("ACME Aviation Services")),
    ("D2", Text("Hangar 4")),
    ("A4", Text("Wichita, KS 67209")),
    ("H4", Date(MARCH_4)),
    ("L4", Text("BILLING DATE")),
    ("H6", Text("A-10045 REV 2")),
    ("L6", Text("INVOICE #")),
  ]);
  assert_eq!(
    found(&header),
    (
      Some((at("L6"), at("H6"), "A-10045 REV 2")),
      Some((at("L4"), at("H4"), "2031-03-04")),
    )
  );
}

#[test]
fn the_cell_before_a_label_is_not_its_value_when_it_is_another_label_s() {
  let header = pairs(&[
    ("A1", Text("Due Date:")),
    ("B1", Date(MARCH_4)),
    ("C1", Text("Invoice Date")),
    ("A2", Text("PO #:")),
    ("B2", Text("77-1")),
    ("C2", Text("Invoice #")),
    // Nor when it cannot be the value, or is itself a label.
    ("A3", Text("Hangar 4")),
    ("B3", Text("Billing Date")),
    ("A4", Text("Date")),
    ("B4", Text("Invoice No.")),
  ]);
  assert_eq!(found(&header), (None, None));
}

#[test]
fn a_heading_over_a_column_is_not_paired_with_the_cell_before_it() {
  let header = pairs(&[
    ("A1", Text("Line 12")),
    ("B1", Text("Invoice #")),
    ("B2", Text("A-10045")),
    ("A4", Date(MARCH_4)),
    ("B4", Text("Date")),
    ("B5", Date(MARCH_4 + 1.0)),
  ]);
  assert_eq!(
    found(&header),
    (None, None),
    "what a heading names is under it, and that is the page reader's to read"
  );
}

#[test]
fn the_label_that_says_more_is_taken_whichever_side_of_its_value_it_is_on() {
  let header = pairs(&[
    ("A1", Text("Date:")),
    ("B1", Date(MARCH_4 - 1.0)),
    ("A3", Date(MARCH_4)),
    ("B3", Text("Invoice Date")),
    // Of two that say as much, the one with its value after it.
    ("A5", Text("A-1")),
    ("B5", Text("Invoice No.")),
    ("A7", Text("Invoice No:")),
    ("B7", Text("A-2")),
  ]);
  assert_eq!(
    found(&header),
    (
      Some((at("A7"), at("B7"), "A-2")),
      Some((at("B3"), at("A3"), "2031-03-04")),
    )
  );
}
