use super::super::testing::page;
use super::super::types::{InvoiceItem, InvoiceResult};
use super::super::{extract_from_pages, read_pages, read_pages_by_labels};
use crate::layout::PageLayout;

/// Where a run in type of ten points begins for it to end at `x1`.
fn ending(x1: f64, text: &str) -> f64 {
  x1 - 5.0 * text.chars().count() as f64
}

type Runs<'a> = Vec<(f64, f64, f64, bool, &'a str)>;

/// A line of a parts table: an item, a description, and three columns of figures set flush
/// right at 345, 450, and 540.
fn parts_line<'a>(y: f64, cells: [&'a str; 5]) -> Runs<'a> {
  let [item, description, quantity, each, amount] = cells;
  [
    (50.0, item),
    (110.0, description),
    (ending(345.0, quantity), quantity),
    (ending(450.0, each), each),
    (ending(540.0, amount), amount),
  ]
  .into_iter()
  .filter(|(_, text)| !text.is_empty())
  .map(|(x, text)| (x, y, 10.0, false, text))
  .collect()
}

const HEADING: [&str; 5] = ["Item", "Description", "Qty", "Unit Price", "Amount"];

/// The head of an invoice, and under it these runs.
fn invoice(runs: Vec<Runs<'_>>) -> PageLayout {
  let mut all: Runs<'_> = vec![
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (380.0, 730.0, 10.0, false, "Invoice No: A-10045"),
  ];
  all.extend(runs.into_iter().flatten());
  page(&all)
}

/// A totals block set apart at the foot of the page.
fn totals<'a>(lines: &[(&'a str, &'a str)]) -> Runs<'a> {
  lines
    .iter()
    .enumerate()
    .flat_map(|(at, &(label, amount))| {
      let y = 300.0 - 14.0 * at as f64;
      [
        (380.0, y, 10.0, false, label),
        (ending(540.0, amount), y, 10.0, false, amount),
      ]
    })
    .collect()
}

fn amounts(items: &[InvoiceItem]) -> Vec<Option<f64>> {
  items
    .iter()
    .map(|item| item.amount.as_ref().map(|amount| amount.value))
    .collect()
}

fn descriptions(items: &[InvoiceItem]) -> Vec<&str> {
  items
    .iter()
    .map(|item| item.description.as_ref().map_or("", |d| d.value.as_str()))
    .collect()
}

fn about_items(r: &InvoiceResult) -> Vec<&str> {
  r.warnings
    .iter()
    .map(String::as_str)
    .filter(|w| w.contains("line items") || w.contains("lines of another table"))
    .collect()
}

#[test]
fn the_lines_of_a_table_that_come_to_the_subtotal_are_the_invoice_s_items() {
  let r = extract_from_pages(
    &[invoice(vec![
      parts_line(600.0, HEADING),
      parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
      parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
      parts_line(552.0, ["3", "Labor", "3", "95.00", "285.00"]),
      totals(&[
        ("Subtotal", "$630.50"),
        ("Sales Tax", "$50.44"),
        ("Total", "$680.94"),
      ]),
      vec![(50.0, 200.0, 10.0, false, "Payable in USD")],
    ])],
    None,
  );
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|t| t.value),
    Some(680.94)
  );
  assert_eq!(r.fields.currency_code.as_deref(), Some("USD"));
  let items = &r.fields.items;
  assert_eq!(amounts(items), [Some(300.0), Some(45.5), Some(285.0)]);
  assert_eq!(
    descriptions(items),
    ["Seal, main gear", "Filter element", "Labor"]
  );
  // The two figures of each row that multiply to its amount are how many and what each cost,
  // whatever else in the row is a number.
  let counted: Vec<(Option<f64>, Option<f64>)> = items
    .iter()
    .map(|item| {
      (
        item.quantity.as_ref().map(|q| q.value),
        item.unit_price.as_ref().map(|p| p.value),
      )
    })
    .collect();
  assert_eq!(
    counted,
    [
      (Some(2.0), Some(150.0)),
      (Some(1.0), Some(45.5)),
      (Some(3.0), Some(95.0))
    ]
  );
  let first = &items[0];
  assert_eq!(first.amount.as_ref().unwrap().text, "300.00");
  assert_eq!(
    first.amount.as_ref().unwrap().currency_code.as_deref(),
    Some("USD"),
    "an amount that names no currency is in the invoice's"
  );
  // The row's own place on the page.
  let span = first.span.as_ref().expect("where the row is");
  assert_eq!((span.page, span.x0, span.x1), (1, 50.0, 540.0));
  assert_eq!((span.y0, span.y1), (580.0, 590.0));
  assert!(about_items(&r).is_empty(), "{:?}", r.warnings);
}

#[test]
fn a_table_whose_lines_come_to_nothing_the_invoice_states_gives_no_items_and_says_so() {
  let r = extract_from_pages(
    &[invoice(vec![
      parts_line(600.0, HEADING),
      parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
      parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
      totals(&[("Total", "$900.00")]),
    ])],
    None,
  );
  assert!(r.fields.items.is_empty());
  assert_eq!(
    about_items(&r),
    [
      "no line items are returned: no table's lines and no column of amounts come to the invoice's total"
    ]
  );
  // With no total to check them against, no lines are returned and nothing is said.
  let r = extract_from_pages(
    &[invoice(vec![
      parts_line(600.0, HEADING),
      parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
      parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
    ])],
    None,
  );
  assert!(r.fields.items.is_empty());
  assert!(about_items(&r).is_empty(), "{:?}", r.warnings);
}

#[test]
fn rows_that_state_a_total_are_not_items_and_a_line_below_nought_is() {
  // The totals stand in the table's own columns, right under its rows.
  let r = extract_from_pages(
    &[invoice(vec![
      parts_line(600.0, HEADING),
      parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
      parts_line(566.0, ["2", "Goodwill discount", "", "", "(30.00)"]),
      parts_line(552.0, ["", "Parts Total", "", "", "270.00"]),
      parts_line(538.0, ["", "Freight", "", "", "25.00"]),
      parts_line(524.0, ["", "Sales Tax", "", "", "21.60"]),
      parts_line(510.0, ["", "Total", "", "", "316.60"]),
    ])],
    None,
  );
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|t| t.value),
    Some(316.6)
  );
  assert_eq!(amounts(&r.fields.items), [Some(300.0), Some(-30.0)]);
  assert_eq!(
    descriptions(&r.fields.items),
    ["Seal, main gear", "Goodwill discount"]
  );
  assert_eq!(
    r.fields.items[1].quantity, None,
    "nothing in the row multiplies to it"
  );
}

#[test]
fn a_charge_listed_among_the_lines_is_an_item_where_the_lines_need_it_to_add_up() {
  // Freight stated once is the invoice's freight, and the line beside it is the one item.
  let r = extract_from_pages(
    &[invoice(vec![
      parts_line(600.0, HEADING),
      parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
      parts_line(566.0, ["2", "Freight", "1", "25.00", "25.00"]),
      totals(&[("Total", "$325.00")]),
    ])],
    None,
  );
  assert_eq!(amounts(&r.fields.items), [Some(300.0)]);
  assert_eq!(r.fields.shipping_cost.as_ref().map(|f| f.value), Some(25.0));
  // Freight on two lines: the invoice states one freight, the total less it is no sum of
  // the lines, and every line of the table together is the total.
  let r = extract_from_pages(
    &[invoice(vec![
      parts_line(600.0, HEADING),
      parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
      parts_line(566.0, ["2", "Freight inbound", "1", "25.00", "25.00"]),
      parts_line(552.0, ["3", "Freight outbound", "1", "40.00", "40.00"]),
      totals(&[("Total", "$365.00")]),
    ])],
    None,
  );
  assert_eq!(
    amounts(&r.fields.items),
    [Some(300.0), Some(25.0), Some(40.0)]
  );
}

#[test]
fn an_invoice_of_one_line_has_one_item() {
  let r = extract_from_pages(
    &[invoice(vec![
      parts_line(600.0, HEADING),
      parts_line(
        580.0,
        ["1", "Nose wheel overhaul", "1", "6,500.00", "6,500.00"],
      ),
      totals(&[("Total", "$6,500.00")]),
    ])],
    None,
  );
  assert_eq!(amounts(&r.fields.items), [Some(6500.0)]);
  assert_eq!(descriptions(&r.fields.items), ["Nose wheel overhaul"]);
}

#[test]
fn a_table_carried_on_over_the_page_gives_its_items_from_every_page_it_is_on() {
  let first = invoice(vec![
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
    parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
  ]);
  let mut second = page(
    &[
      parts_line(700.0, HEADING),
      parts_line(680.0, ["3", "Labor", "3", "95.00", "285.00"]),
      totals(&[("Total", "$630.50")]),
    ]
    .concat(),
  );
  second.page = 2;
  let r = extract_from_pages(&[first, second], None);
  assert_eq!(
    amounts(&r.fields.items),
    [Some(300.0), Some(45.5), Some(285.0)]
  );
  let pages: Vec<u32> = r
    .fields
    .items
    .iter()
    .map(|item| item.span.as_ref().unwrap().page)
    .collect();
  assert_eq!(pages, [1, 1, 2]);
}

#[test]
fn where_two_tables_come_to_the_total_the_first_is_returned_and_the_other_is_named() {
  // A summary by kind of charge, and on the page after it the lines behind it.
  let summary = |y: f64, kind: &'static str, amount: &'static str| -> Runs<'static> {
    vec![
      (50.0, y, 10.0, false, kind),
      (ending(300.0, amount), y, 10.0, false, amount),
    ]
  };
  let first = invoice(vec![
    summary(600.0, "Charges", "Amount"),
    summary(586.0, "Labor", "285.00"),
    summary(572.0, "Parts", "345.50"),
    totals(&[("Total", "$630.50")]),
  ]);
  let mut second = page(
    &[
      parts_line(700.0, HEADING),
      parts_line(680.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
      parts_line(666.0, ["2", "Filter element", "1", "45.50", "45.50"]),
      parts_line(652.0, ["3", "Inspection", "3", "95.00", "285.00"]),
    ]
    .concat(),
  );
  second.page = 2;
  let r = extract_from_pages(&[first, second], None);
  assert_eq!(descriptions(&r.fields.items), ["Labor", "Parts"]);
  assert_eq!(
    about_items(&r),
    [
      "the lines of another table also come to the invoice's total (page 2); those of the first were returned"
    ]
  );
}

#[test]
fn a_serial_number_apart_from_the_line_items_is_believed_before_one_among_them() {
  let lines = |head: Runs<'static>| {
    invoice(vec![
      head,
      parts_line(600.0, HEADING),
      parts_line(
        580.0,
        ["1", "Fuel pump, overhauled", "1", "950.00", "950.00"],
      ),
      vec![(110.0, 569.0, 10.0, false, "Serial Number: 77120")],
      parts_line(550.0, ["2", "Filter element", "1", "45.50", "45.50"]),
      totals(&[("Total", "$995.50")]),
    ])
  };
  let serial = |r: &InvoiceResult| {
    r.fields
      .aircraft
      .first()
      .and_then(|a| a.serial_number.as_ref())
      .map(|s| s.value.clone())
  };
  let warned = |r: &InvoiceResult| {
    r.warnings
      .iter()
      .any(|w| w.contains("stands among the line items"))
  };
  // The aircraft's own serial at the head of the page, under its label and not beside it,
  // and a pump's among the lines, beside its label: the one at the head is returned, though
  // the other is the better placed.
  let head = || {
    vec![
      (50.0, 700.0, 10.0, false, "Serial Number"),
      (50.0, 686.0, 10.0, false, "20311"),
    ]
  };
  let r = extract_from_pages(&[lines(head())], None);
  assert_eq!(amounts(&r.fields.items), [Some(950.0), Some(45.5)]);
  assert_eq!(serial(&r).as_deref(), Some("20311"));
  assert!(!warned(&r), "{:?}", r.warnings);
  // The only serial the page has is among the lines. A line may name the aircraft the work
  // was done on, so it is returned, and said to stand where a part's would.
  let r = extract_from_pages(&[lines(Vec::new())], None);
  assert_eq!(serial(&r).as_deref(), Some("77120"));
  assert!(warned(&r), "{:?}", r.warnings);
  // A serial apart from the lines that is poorly placed twice over, under a label that does
  // not open its line, does not set aside the one among them: it would have to score nearly
  // as well.
  let faint = vec![
    (50.0, 700.0, 10.0, false, "Unit Serial Number"),
    (50.0, 686.0, 10.0, false, "20311"),
  ];
  let r = extract_from_pages(&[lines(faint)], None);
  assert_eq!(serial(&r).as_deref(), Some("77120"));
  // Where the lines come to nothing the invoice states, they are not known to be its items,
  // and the serial is read as it always was, with nothing said.
  let unchecked = invoice(vec![
    head(),
    parts_line(600.0, HEADING),
    parts_line(
      580.0,
      ["1", "Fuel pump, overhauled", "1", "950.00", "950.00"],
    ),
    vec![(110.0, 569.0, 10.0, false, "Serial Number: 77120")],
    totals(&[("Total", "$1,200.00")]),
  ]);
  let r = extract_from_pages(&[unchecked], None);
  assert_eq!(serial(&r).as_deref(), Some("77120"));
  assert!(!warned(&r));
}

#[test]
fn what_the_lines_may_come_to_and_which_rows_are_lines() {
  let items_of = |runs: Vec<Runs<'static>>| extract_from_pages(&[invoice(runs)], None).fields.items;
  // A line that names a total in passing is a line: only a row that opens with one states it.
  let found = items_of(vec![
    parts_line(600.0, HEADING),
    parts_line(
      580.0,
      ["1", "Probe, total air temperature", "1", "420.00", "420.00"],
    ),
    parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
    totals(&[("Total", "$465.50")]),
  ]);
  assert_eq!(amounts(&found), [Some(420.0), Some(45.5)]);
  // The total less the tax, where no subtotal is stated.
  let found = items_of(vec![
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
    parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
    totals(&[("Sales Tax", "$27.64"), ("Total", "$373.14")]),
  ]);
  assert_eq!(amounts(&found), [Some(300.0), Some(45.5)]);
  // The subtotal, where the total holds charges the invoice does not state as one amount:
  // freight on two rows of the table. The rows that are no charge come to the subtotal.
  let found = items_of(vec![
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
    parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
    parts_line(552.0, ["", "Freight inbound", "", "", "10.00"]),
    parts_line(538.0, ["", "Freight outbound", "", "", "15.00"]),
    totals(&[("Subtotal", "$345.50"), ("Total", "$370.50")]),
  ]);
  assert_eq!(amounts(&found), [Some(300.0), Some(45.5)]);
  // A credit: its lines are below nought, and its total is stated as an amount.
  let credit = extract_from_pages(
    &[invoice(vec![
      parts_line(600.0, HEADING),
      parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "(300.00)"]),
      parts_line(566.0, ["2", "Filter element", "1", "45.50", "(45.50)"]),
      totals(&[("Total", "($345.50)")]),
    ])],
    None,
  );
  assert_eq!(
    credit.fields.invoice_total.as_ref().map(|t| t.value),
    Some(345.5)
  );
  assert_eq!(amounts(&credit.fields.items), [Some(-300.0), Some(-45.5)]);
}

#[test]
fn figures_with_no_words_are_not_lines_and_a_column_of_words_is_no_column_of_amounts() {
  // Two columns of figures, and nothing to say what any of them is for.
  let bare = |y: f64, count: &'static str, amount: &'static str| -> Runs<'static> {
    vec![
      (ending(345.0, count), y, 10.0, false, count),
      (ending(540.0, amount), y, 10.0, false, amount),
    ]
  };
  let r = extract_from_pages(
    &[invoice(vec![
      bare(600.0, "2", "300.00"),
      bare(586.0, "1", "330.50"),
      totals(&[("Total", "$630.50")]),
    ])],
    None,
  );
  assert!(r.fields.items.is_empty());
  // A column that is words but for one figure, which is the total: no column of a table to
  // add up, and one row that says what the total is for. That row is the invoice's one line.
  let said = |y: f64, what: &'static str, state: &'static str| -> Runs<'static> {
    vec![
      (110.0, y, 10.0, false, what),
      (400.0, y, 10.0, false, state),
    ]
  };
  let r = extract_from_pages(
    &[invoice(vec![
      said(600.0, "Seal", "quoted"),
      said(586.0, "Filter", "quoted"),
      said(572.0, "Labor", "630.50"),
      totals(&[("Total", "$630.50")]),
    ])],
    None,
  );
  assert_eq!(descriptions(&r.fields.items), ["Labor"]);
  assert_eq!(amounts(&r.fields.items), [Some(630.5)]);
}

#[test]
fn the_amount_is_the_column_furthest_right_that_adds_up_and_says_where_it_is() {
  // One of each: what each cost is a column that comes to the total as well.
  let r = extract_from_pages(
    &[invoice(vec![
      parts_line(600.0, HEADING),
      parts_line(580.0, ["1", "Seal, main gear", "1", "150.00", "150.00"]),
      parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
      totals(&[("Total", "$195.50")]),
    ])],
    None,
  );
  let first = &r.fields.items[0];
  let amount = first.amount.as_ref().unwrap();
  assert_eq!(amount.span.as_ref().map(|span| span.x1), Some(540.0));
  let each = first.unit_price.as_ref().unwrap();
  assert_eq!(
    (each.value, each.span.as_ref().map(|span| span.x1)),
    (150.0, Some(450.0))
  );
  assert_eq!(first.quantity.as_ref().map(|q| q.value), Some(1.0));
}

/// A line of a table of words and four columns of figures, set flush right at 250, 340, 430,
/// and 540.
fn wide_line<'a>(y: f64, cells: [&'a str; 5]) -> Runs<'a> {
  let [what, a, b, c, d] = cells;
  [
    (50.0, what),
    (ending(250.0, a), a),
    (ending(340.0, b), b),
    (ending(430.0, c), c),
    (ending(540.0, d), d),
  ]
  .into_iter()
  .filter(|(_, text)| !text.is_empty())
  .map(|(x, text)| (x, y, 10.0, false, text))
  .collect()
}

fn counted(items: &[InvoiceItem]) -> Vec<(Option<f64>, Option<f64>)> {
  items
    .iter()
    .map(|item| {
      (
        item.quantity.as_ref().map(|q| q.value),
        item.unit_price.as_ref().map(|p| p.value),
      )
    })
    .collect()
}

#[test]
fn how_many_and_what_each_cost_are_the_two_figures_that_multiply_to_the_amount() {
  let items_of = |runs: Vec<Runs<'static>>| extract_from_pages(&[invoice(runs)], None).fields.items;
  // A column of figures that is neither stands between them and the amount.
  let found = items_of(vec![
    wide_line(600.0, ["Work", "Qty", "Each", "Bin", "Amount"]),
    wide_line(580.0, ["Seal", "2", "150.00", "14", "300.00"]),
    wide_line(566.0, ["Filter", "1", "45.50", "22", "45.50"]),
    wide_line(552.0, ["Labor", "3", "95.00", "9", "285.00"]),
    totals(&[("Total", "$630.50")]),
  ]);
  assert_eq!(
    counted(&found),
    [
      (Some(2.0), Some(150.0)),
      (Some(1.0), Some(45.5)),
      (Some(3.0), Some(95.0))
    ]
  );
  // What each cost set before how many: the one written as money is the price.
  let found = items_of(vec![
    wide_line(600.0, ["Work", "", "Price", "Qty", "Amount"]),
    wide_line(580.0, ["Seal", "", "150.00", "2", "300.00"]),
    wide_line(566.0, ["Filter", "", "45.50", "1", "45.50"]),
    totals(&[("Total", "$345.50")]),
  ]);
  assert_eq!(
    counted(&found),
    [(Some(2.0), Some(150.0)), (Some(1.0), Some(45.5))]
  );
  // A row whose figures do not multiply to its amount has neither, and the rows beside it
  // keep theirs.
  let found = items_of(vec![
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
    parts_line(566.0, ["2", "Filter element", "1", "45.50", "45.50"]),
    parts_line(
      552.0,
      ["3", "Brake pad, at a discount", "4", "40.00", "150.00"],
    ),
    totals(&[("Total", "$495.50")]),
  ]);
  assert_eq!(
    counted(&found),
    [
      (Some(2.0), Some(150.0)),
      (Some(1.0), Some(45.5)),
      (None, None)
    ]
  );
  // Where they multiply in fewer than half of the rows, no row has either: one row in four
  // is chance.
  let found = items_of(vec![
    parts_line(600.0, HEADING),
    parts_line(580.0, ["1", "Seal, main gear", "2", "150.00", "300.00"]),
    parts_line(566.0, ["2", "Call-out", "1", "80.00", "95.00"]),
    parts_line(552.0, ["3", "Disposal", "3", "5.00", "20.00"]),
    parts_line(538.0, ["4", "Sundries", "2", "7.00", "18.00"]),
    totals(&[("Total", "$433.00")]),
  ]);
  assert_eq!(found.len(), 4);
  assert_eq!(counted(&found), [(None, None); 4]);
}

#[test]
fn the_description_is_the_column_of_words_that_says_the_most_and_is_absent_where_empty() {
  // A part number, then what the part is.
  let line =
    |y: f64, part: &'static str, what: &'static str, amount: &'static str| -> Runs<'static> {
      [(50.0, part), (150.0, what), (ending(540.0, amount), amount)]
        .into_iter()
        .filter(|(_, text)| !text.is_empty())
        .map(|(x, text)| (x, y, 10.0, false, text))
        .collect()
    };
  let r = extract_from_pages(
    &[invoice(vec![
      line(600.0, "Part No", "Description", "Amount"),
      line(580.0, "MS28775-228", "Seal, main gear", "300.00"),
      line(566.0, "AN6227-17", "Filter element", "45.50"),
      line(552.0, "NAS1611-012", "", "12.00"),
      totals(&[("Total", "$357.50")]),
    ])],
    None,
  );
  assert_eq!(
    descriptions(&r.fields.items),
    ["Seal, main gear", "Filter element", ""]
  );
  assert_eq!(r.fields.items[2].description, None);
}

#[test]
fn a_reading_by_labels_alone_has_no_lines_from_tables_and_is_otherwise_the_same() {
  let pages = [invoice(vec![
    vec![
      (50.0, 700.0, 10.0, false, "Serial Number"),
      (50.0, 686.0, 10.0, false, "20311"),
    ],
    parts_line(600.0, HEADING),
    parts_line(
      580.0,
      ["1", "Fuel pump, overhauled", "1", "950.00", "950.00"],
    ),
    vec![(110.0, 569.0, 10.0, false, "Serial Number: 77120")],
    parts_line(550.0, ["2", "Filter element", "1", "45.50", "45.50"]),
    totals(&[("Total", "$995.50")]),
  ])];
  let with = read_pages(&pages, None).result;
  let without = read_pages_by_labels(&pages, None).result;
  assert_eq!(with.fields.items.len(), 2);
  assert!(without.fields.items.is_empty());
  assert!(about_items(&without).is_empty());
  // The serial is the one the labels rank first, with no lines known to rank it by.
  let serial = |r: &InvoiceResult| {
    r.fields
      .aircraft
      .first()
      .and_then(|a| a.serial_number.as_ref())
      .map(|s| s.value.clone())
  };
  assert_eq!(serial(&with).as_deref(), Some("20311"));
  assert_eq!(serial(&without).as_deref(), Some("77120"));
  // Everything else is the same reading.
  assert_eq!(with.fields.invoice_total, without.fields.invoice_total);
  assert_eq!(with.fields.invoice_id, without.fields.invoice_id);
}

#[test]
fn a_row_of_a_table_that_holds_a_total_no_label_points_at_is_no_line() {
  // No label of a total: the amount the page states twice is the reader's guess at one. The
  // row of the table that holds it states the total, and with a row of nought beside it is
  // no pair of lines that comes to it.
  let r = extract_from_pages(
    &[invoice(vec![
      parts_line(600.0, HEADING),
      parts_line(580.0, ["", "Core charge waived", "", "", "0.00"]),
      parts_line(
        560.0,
        ["", "Payable within thirty days", "", "", "6,500.00"],
      ),
      vec![(
        ending(540.0, "USD 6,500.00"),
        300.0,
        10.0,
        false,
        "USD 6,500.00",
      )],
    ])],
    None,
  );
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|t| t.value),
    Some(6500.0)
  );
  assert!(r.warnings.iter().any(|w| w.contains("is a last resort")));
  assert!(r.fields.items.is_empty(), "{:?}", amounts(&r.fields.items));
}
