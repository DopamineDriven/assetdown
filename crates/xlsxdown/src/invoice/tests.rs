use contentdown::PageLayout;
use contentdown::invoice::{
  FieldSpan, InvoiceDocumentType, InvoiceResult, document_confidence, read_pages_by_labels,
};

use crate::testing::Holds::{
  Date, DateFormula, DayFirst, Formula, Money, MoneyFormula, Number, Text, TextFormula,
};
use crate::testing::{Holds, an_invoice, one, sheet, workbook};
use crate::workbook::Workbook;

/// What the labels on the pages give by themselves, before the formulas are asked.
fn read_from_labels(book: &Workbook) -> InvoiceResult {
  let pages: Vec<PageLayout> = book
    .layout(None, false, false)
    .into_iter()
    .map(|layout| layout.page)
    .collect();
  read_pages_by_labels(&pages, None).result
}

/// Each item as its description, how many, the price of each, and its amount.
type Items<'a> = Vec<(Option<&'a str>, Option<f64>, Option<f64>, Option<f64>)>;

fn items(result: &InvoiceResult) -> Items<'_> {
  result
    .fields
    .items
    .iter()
    .map(|item| {
      (
        item.description.as_ref().map(|field| field.value.as_str()),
        item.quantity.as_ref().map(|field| field.value),
        item.unit_price.as_ref().map(|field| field.value),
        item.amount.as_ref().map(|field| field.value),
      )
    })
    .collect()
}

/// The box round the words laid out from the named cells of the sheet that is page `page`.
fn boxed(book: &Workbook, page: u32, cells: &[&str]) -> Option<FieldSpan> {
  let layouts = book.layout(None, false, false);
  let layout = layouts.iter().find(|layout| layout.page.page == page)?;
  layout
    .page
    .words
    .iter()
    .zip(&layout.cells)
    .filter(|(_, cell)| cells.contains(&cell.as_str()))
    .map(|(word, _)| FieldSpan {
      page,
      x0: word.x0,
      y0: word.y0,
      x1: word.x1,
      y1: word.y1,
    })
    .reduce(|a, b| FieldSpan {
      page,
      x0: a.x0.min(b.x0),
      y0: a.y0.min(b.y0),
      x1: a.x1.max(b.x1),
      y1: a.y1.max(b.y1),
    })
}

/// Parts and labor under a row labeled as the total, then freight, then what is really owed
/// under a label that says nothing of totals.
fn a_total_the_labels_miss() -> Workbook {
  one(&[
    ("A1", Text("Parts")),
    ("B1", Money(40.0)),
    ("A2", Text("Labor")),
    ("B2", Money(20.0)),
    ("A3", Text("Total")),
    ("B3", MoneyFormula("B1+B2", 60.0)),
    ("A4", Text("Freight")),
    ("B4", Money(5.0)),
    ("A5", Text("In all")),
    ("B5", MoneyFormula("B3+B4", 65.0)),
  ])
}

#[test]
fn a_workbook_s_items_are_the_lines_its_total_adds_up() {
  let result = an_invoice().invoice(None);
  assert_eq!(
    items(&result),
    [
      (Some("Bolt"), Some(2.0), Some(10.0), Some(20.0)),
      (Some("Seal"), Some(1.0), Some(15.5), Some(15.5)),
      (Some("Labor"), None, None, Some(24.5)),
      (Some("Tax"), None, None, Some(6.0)),
    ]
  );
  // Each field keeps the text its cell shows.
  let first = &result.fields.items[0];
  assert_eq!(first.quantity.as_ref().unwrap().text, "2");
  assert_eq!(first.unit_price.as_ref().unwrap().text, "10.00");
  assert_eq!(first.amount.as_ref().unwrap().text, "20.00");
  let total = result.fields.invoice_total.as_ref().unwrap();
  assert_eq!((total.value, total.text.as_str()), (66.0, "66.00"));
  assert!(result.warnings.is_empty(), "{:?}", result.warnings);
}

#[test]
fn where_the_labels_gave_another_total_the_formulas_have_it_and_a_warning_says_both() {
  let book = a_total_the_labels_miss();
  // Read by its labels alone, the row labeled as the total is taken for it.
  assert_eq!(
    read_from_labels(&book)
      .fields
      .invoice_total
      .map(|field| field.value),
    Some(60.0)
  );
  let result = book.invoice(None);
  let total = result.fields.invoice_total.as_ref().unwrap();
  assert_eq!((total.value, total.text.as_str()), (65.0, "65.00"));
  assert_eq!(
    items(&result),
    [
      (Some("Parts"), None, None, Some(40.0)),
      (Some("Labor"), None, None, Some(20.0)),
      (Some("Freight"), None, None, Some(5.0)),
    ]
  );
  let said: Vec<&String> = result
    .warnings
    .iter()
    .filter(|warning| warning.contains("65.00") && warning.contains("60.00"))
    .collect();
  assert_eq!(said.len(), 1, "{:?}", result.warnings);
  assert!(said[0].contains("Invoice!B5"), "{}", said[0]);
}

#[test]
fn a_total_is_surest_when_the_labels_read_it_too_then_when_its_lines_come_to_it() {
  let confidence = |book: &Workbook| book.invoice(None).fields.invoice_total.unwrap().confidence;
  // The labels and the formulas both say 66.
  let agreed = an_invoice();
  assert_eq!(
    read_from_labels(&agreed)
      .fields
      .invoice_total
      .map(|field| field.value),
    Some(66.0)
  );
  assert_eq!(confidence(&agreed), 0.99);
  // The labels say otherwise, but the lines come to it.
  assert_eq!(confidence(&a_total_the_labels_miss()), 0.9);
  // Its lines do not come to it.
  let adrift = one(&[
    ("A1", Text("Parts")),
    ("B1", Money(40.0)),
    ("A2", Text("Labor")),
    ("B2", Money(20.0)),
    ("A3", Text("In all")),
    ("B3", MoneyFormula("SUM(B1:B2)", 70.0)),
  ]);
  assert_eq!(confidence(&adrift), 0.75);
}

#[test]
fn lines_that_do_not_come_to_the_total_are_listed_and_a_warning_says_what_they_come_to() {
  let result = one(&[
    ("A1", Text("Parts")),
    ("B1", Money(40.0)),
    ("A2", Text("Labor")),
    ("B2", Money(20.0)),
    ("A3", Text("In all")),
    ("B3", MoneyFormula("SUM(B1:B2)", 70.0)),
  ])
  .invoice(None);
  assert_eq!(
    items(&result),
    [
      (Some("Parts"), None, None, Some(40.0)),
      (Some("Labor"), None, None, Some(20.0)),
    ]
  );
  assert!(
    result
      .warnings
      .iter()
      .any(|warning| warning.contains("60.00") && warning.contains("70.00")),
    "{:?}",
    result.warnings
  );
  // A line of a total it does not come to is less sure than one of a total it does.
  let line = |result: &InvoiceResult| result.fields.items[0].amount.as_ref().unwrap().confidence;
  assert!(line(&result) < line(&an_invoice().invoice(None)));
}

#[test]
fn a_total_worked_out_by_more_than_adding_cells_up_has_no_items_and_a_warning_says_why() {
  let result = one(&[
    ("A1", Text("Parts")),
    ("B1", Money(40.0)),
    ("A2", Text("Labor")),
    ("B2", Money(20.0)),
    ("A3", Text("With tax")),
    ("B3", MoneyFormula("SUM(B1:B2)*1.1", 66.0)),
  ])
  .invoice(None);
  assert_eq!(
    result.fields.invoice_total.as_ref().map(|f| f.value),
    Some(66.0)
  );
  assert!(result.fields.items.is_empty());
  assert!(
    result
      .warnings
      .iter()
      .any(|warning| warning.contains("Invoice!B3") && warning.contains("no lines")),
    "{:?}",
    result.warnings
  );
}

#[test]
fn every_field_read_from_a_cell_says_where_on_its_sheet_s_page_the_cell_is() {
  let book = an_invoice();
  let result = book.invoice(None);
  assert_eq!(
    result.fields.invoice_total.as_ref().unwrap().span,
    boxed(&book, 1, &["D7"])
  );
  let first = &result.fields.items[0];
  assert_eq!(
    first.description.as_ref().unwrap().span,
    boxed(&book, 1, &["A2"])
  );
  assert_eq!(
    first.quantity.as_ref().unwrap().span,
    boxed(&book, 1, &["B2"])
  );
  assert_eq!(
    first.unit_price.as_ref().unwrap().span,
    boxed(&book, 1, &["C2"])
  );
  assert_eq!(
    first.amount.as_ref().unwrap().span,
    boxed(&book, 1, &["D2"])
  );
  // The item is its whole row.
  assert_eq!(first.span, boxed(&book, 1, &["A2", "B2", "C2", "D2"]));
  assert!(first.span.is_some());
}

#[test]
fn a_line_on_another_sheet_is_on_that_sheet_s_page_and_one_on_a_hidden_sheet_is_on_none() {
  let cover = |reads: &'static str, value: f64| {
    sheet(
      "Cover",
      false,
      &[
        ("A1", Text("Freight")),
        ("B1", Money(5.0)),
        ("A2", Text("In all")),
        ("B2", MoneyFormula(reads, value)),
      ],
    )
  };
  let detail = |hidden: bool| {
    sheet(
      "Detail",
      hidden,
      &[("A1", Text("Parts")), ("B1", Money(40.0))],
    )
  };
  // A hidden sheet stands between the two, so the detail is the third sheet and page 2.
  let book = workbook(vec![
    cover("B1+Detail!B1", 45.0),
    sheet("Notes", true, &[("A1", Text("Not shown"))]),
    detail(false),
  ]);
  let result = book.invoice(None);
  assert_eq!(
    items(&result),
    [
      (Some("Freight"), None, None, Some(5.0)),
      (Some("Parts"), None, None, Some(40.0)),
    ]
  );
  let spans: Vec<Option<FieldSpan>> = result
    .fields
    .items
    .iter()
    .map(|item| item.amount.as_ref().unwrap().span.clone())
    .collect();
  assert_eq!(spans, [boxed(&book, 1, &["B1"]), boxed(&book, 2, &["B1"])]);
  assert_eq!(spans[1].as_ref().map(|span| span.page), Some(2));

  let hidden = workbook(vec![cover("B1+Detail!B1", 45.0), detail(true)]);
  let result = hidden.invoice(None);
  assert_eq!(result.fields.items.len(), 2);
  assert_eq!(result.fields.items[1].amount.as_ref().unwrap().span, None);
  assert_eq!(result.fields.items[1].span, None);
}

#[test]
fn a_total_of_nought_leaves_the_reading_of_the_labels_as_it_was() {
  // A form not filled in yet: its formulas are there and come to nothing.
  let book = one(&[
    ("A1", Text("Invoice No")),
    ("B1", Text("A-1001")),
    ("A2", Text("Parts")),
    ("B2", Money(0.0)),
    ("A3", Text("Labor")),
    ("B3", Money(0.0)),
    ("A4", Text("Total")),
    ("B4", MoneyFormula("SUM(B2:B3)", 0.0)),
  ]);
  assert_eq!(book.invoice(None), read_from_labels(&book));
}

#[test]
fn a_workbook_with_no_formulas_is_read_by_its_labels_alone() {
  let book = one(&[
    ("A1", Text("Invoice No")),
    ("B1", Text("A-1001")),
    ("A2", Text("Total")),
    ("B2", Money(66.0)),
  ]);
  let result = book.invoice(None);
  assert_eq!(result, read_from_labels(&book));
  assert_eq!(
    result.fields.invoice_total.as_ref().map(|f| f.value),
    Some(66.0)
  );
}

#[test]
fn a_total_below_nought_is_a_credit_note_for_that_much_and_its_lines_still_come_to_it() {
  let result = one(&[
    ("A1", Text("Parts returned")),
    ("B1", Money(-40.0)),
    ("A2", Text("Restocking")),
    ("B2", Money(5.0)),
    ("A3", Text("In all")),
    ("B3", MoneyFormula("B1+B2", -35.0)),
  ])
  .invoice(None);
  let total = result.fields.invoice_total.as_ref().unwrap();
  // As the reader of labels reports a total: the amount, with the sign told apart.
  assert_eq!((total.value, total.text.as_str()), (35.0, "-35.00"));
  assert_eq!(result.document_type, InvoiceDocumentType::CreditNote);
  assert_eq!(result.credit_signals, ["negative total: -35.00"]);
  assert_eq!(
    items(&result),
    [
      (Some("Parts returned"), None, None, Some(40.0)),
      (Some("Restocking"), None, None, Some(-5.0)),
    ]
  );
}

#[test]
fn amounts_are_the_numbers_a_spreadsheet_shows_in_full_and_not_the_noise_past_them() {
  // What a tenth and a fifth come to in binary is a little over three tenths.
  let result = one(&[
    ("A1", Text("Parts")),
    ("B1", Number(0.1)),
    ("A2", Text("Labor")),
    ("B2", Formula("0.1+0.1", 0.2)),
    ("A3", Text("In all")),
    ("B3", Formula("B1+B2", 0.1 + 0.2)),
  ])
  .invoice(None);
  assert_ne!(0.1 + 0.2, 0.3);
  assert_eq!(
    result.fields.invoice_total.as_ref().map(|f| f.value),
    Some(0.3)
  );
}

#[test]
fn a_workbook_whose_labels_say_nothing_is_still_an_invoice_once_its_formulas_give_a_total() {
  let cells: Vec<(&str, Holds<'_>)> = vec![
    ("B1", Money(40.0)),
    ("B2", Money(20.0)),
    ("B3", MoneyFormula("SUM(B1:B2)", 60.0)),
  ];
  let book = one(&cells);
  let before = read_from_labels(&book);
  assert_eq!(
    (before.document_type, before.confidence),
    (InvoiceDocumentType::Unknown, 0.0)
  );
  let result = book.invoice(None);
  assert_eq!(result.document_type, InvoiceDocumentType::Invoice);
  // As sure as its key fields, and surer for lines that come to the total.
  assert_eq!(result.confidence, document_confidence(&result.fields, true));
  assert!(result.confidence > 0.9, "{}", result.confidence);
}

#[test]
fn a_total_that_is_nought_but_for_the_noise_of_adding_leaves_the_labels_as_they_were() {
  // A charge and the credit that undoes it: in binary, a tenth and a fifth less three
  // tenths is not quite nothing.
  let left_over: f64 = 0.1 + 0.2 - 0.3;
  assert!(left_over != 0.0 && left_over.abs() < 1e-12);
  let book = one(&[
    ("A1", Text("Invoice No")),
    ("B1", Text("A-1001")),
    ("A2", Text("Charge")),
    ("B2", Money(0.1)),
    ("A3", Text("Charge")),
    ("B3", Money(0.2)),
    ("A4", Text("Credit")),
    ("B4", Money(-0.3)),
    ("A5", Text("Balance")),
    ("B5", MoneyFormula("SUM(B2:B4)", left_over)),
  ]);
  assert_eq!(book.invoice(None), read_from_labels(&book));
}

#[test]
fn what_the_labels_read_does_not_choose_among_the_formulas() {
  // Parts and labor added up beside a label that reads as the total; then freight, and the
  // sum of all three, which no label marks. Nothing reads the first sum: the last adds the
  // amounts up again for itself. Where labels and formulas part like this, the formulas are
  // right far more often, so the label is not asked which formula to take.
  let book = one(&[
    ("A1", Text("Parts")),
    ("B1", Money(40.0)),
    ("A2", Text("Labor")),
    ("B2", Money(20.0)),
    ("A3", Text("Total")),
    ("B3", MoneyFormula("B1+B2", 60.0)),
    ("A4", Text("Freight")),
    ("B4", Money(5.0)),
    ("A5", Text("In all")),
    ("B5", MoneyFormula("SUM(B1:B2)+B4", 65.0)),
  ]);
  assert_eq!(
    read_from_labels(&book)
      .fields
      .invoice_total
      .map(|field| field.value),
    Some(60.0)
  );
  let result = book.invoice(None);
  let total = result.fields.invoice_total.as_ref().unwrap();
  assert_eq!((total.value, total.confidence), (65.0, 0.9));
  assert_eq!(
    items(&result),
    [
      (Some("Parts"), None, None, Some(40.0)),
      (Some("Labor"), None, None, Some(20.0)),
      (Some("Freight"), None, None, Some(5.0)),
    ]
  );
  assert!(
    result
      .warnings
      .iter()
      .any(|warning| warning.contains("65.00") && warning.contains("60.00")),
    "{:?}",
    result.warnings
  );
}

#[test]
fn a_formula_total_not_shown_as_money_does_not_set_aside_a_labeled_amount_that_is() {
  // Hours added up by a formula, as a plain number; and the amount owed, typed in.
  let book = one(&[
    ("A1", Number(7.5)),
    ("A2", Number(7.5)),
    ("A3", Number(7.5)),
    ("A4", Number(7.5)),
    ("A5", Number(7.5)),
    ("A6", Formula("SUM(A1:A5)", 37.5)),
    ("C8", Text("Total")),
    ("D8", Money(950.0)),
  ]);
  let by_labels = read_from_labels(&book);
  assert_eq!(
    by_labels.fields.invoice_total.as_ref().map(|f| f.value),
    Some(950.0)
  );
  let result = book.invoice(None);
  assert_eq!(result.fields, by_labels.fields);
  assert!(result.fields.items.is_empty());
  assert!(
    result
      .warnings
      .iter()
      .any(|warning| warning.contains("Invoice!A6") && warning.contains("not shown as money")),
    "{:?}",
    result.warnings
  );
  // With no labeled amount to keep, the formulas are all there is, and they have it.
  let alone = one(&[
    ("A1", Number(4.0)),
    ("A2", Number(4.0)),
    ("A6", Formula("SUM(A1:A2)", 8.0)),
  ])
  .invoice(None);
  assert_eq!(
    alone.fields.invoice_total.as_ref().map(|f| f.value),
    Some(8.0)
  );
}

#[test]
fn an_amount_is_given_as_its_cell_shows_it_where_the_cell_shows_cents() {
  // More places are kept than are shown: a price to the tenth of a cent, times three.
  let result = one(&[
    ("A1", Text("Fasteners")),
    ("B1", Money(12.3456)),
    ("A2", Text("Carriage")),
    ("B2", Money(1238.03)),
    ("A3", Text("In all")),
    ("B3", MoneyFormula("SUM(B1:B2)", 1250.3756)),
  ])
  .invoice(None);
  let total = result.fields.invoice_total.as_ref().unwrap();
  assert_eq!(total.text, "1,250.38");
  assert_eq!(total.value, 1250.38);
  let amounts: Vec<(f64, &str)> = result
    .fields
    .items
    .iter()
    .map(|item| {
      let amount = item.amount.as_ref().unwrap();
      (amount.value, amount.text.as_str())
    })
    .collect();
  assert_eq!(amounts, [(12.35, "12.35"), (1238.03, "1,238.03")]);
  // A cell that shows no cents gives the number it holds.
  let plain = one(&[
    ("A1", Text("Fasteners")),
    ("B1", Number(12.3456)),
    ("A2", Text("In all")),
    ("B2", Formula("SUM(B1:B1)", 12.3456)),
  ])
  .invoice(None);
  assert_eq!(
    plain.fields.invoice_total.as_ref().map(|f| f.value),
    Some(12.3456)
  );
}

#[test]
fn a_total_written_out_as_text_is_the_invoice_s_total_with_the_text_the_sheet_shows() {
  let result = one(&[
    ("A1", Text("Currency")),
    ("B1", Text("USD")),
    ("A2", Text("Parts")),
    ("B2", Money(1200.0)),
    ("A3", Text("Carriage")),
    ("B3", Money(86.5)),
    ("A4", Text("In all")),
    (
      "B4",
      TextFormula(
        "IF(B1=\"\",TEXT(SUM(B2:B3),\"#,##0.00\"),B1&\" \"&TEXT(SUM(B2:B3),\"#,##0.00\"))",
        "USD 1,286.50",
      ),
    ),
  ])
  .invoice(None);
  let total = result.fields.invoice_total.as_ref().unwrap();
  assert_eq!((total.value, total.text.as_str()), (1286.5, "USD 1,286.50"));
  assert_eq!(
    items(&result),
    [
      (Some("Parts"), None, None, Some(1200.0)),
      (Some("Carriage"), None, None, Some(86.5)),
    ]
  );
}

#[test]
fn a_workbook_with_no_formulas_and_no_labels_takes_the_page_readers_last_resort() {
  // Typed amounts and nothing that says which is the total: the one stated twice is the guess.
  let typed = one(&[
    ("A1", Text("Hangar rent")),
    ("B1", Money(310.0)),
    ("A2", Text("Tie-down")),
    ("B2", Money(45.5)),
    ("B4", Money(355.5)),
    ("D9", Money(355.5)),
  ]);
  let result = typed.invoice(None);
  let total = result.fields.invoice_total.as_ref().expect("a last resort");
  assert_eq!(total.value, 355.5);
  // Two other amounts beside it, and it is stated twice: surer than a bare guess, and still
  // under what formulas the labels agree with would give.
  assert!(
    total.confidence > 0.5 && total.confidence < 0.99,
    "{}",
    total.confidence
  );
  assert!(
    result.warnings.iter().any(|w| w.contains("last resort")),
    "{:?}",
    result.warnings
  );
  assert_eq!(result.document_type, InvoiceDocumentType::Invoice);
  // With a formula that gives the total, the guess is never asked for.
  let summed = one(&[
    ("B1", Money(310.0)),
    ("B2", Money(45.5)),
    ("B3", MoneyFormula("SUM(B1:B2)", 355.5)),
    ("D9", Money(310.0)),
  ]);
  let result = summed.invoice(None);
  assert_eq!(result.fields.invoice_total.as_ref().unwrap().value, 355.5);
  assert!(!result.warnings.iter().any(|w| w.contains("last resort")));
}

/// The fourth of March 2031, the fifth of February, and the sixth, as a sheet keeps days.
const MARCH_4: f64 = 47911.0;
const FEBRUARY_5: f64 = 47884.0;
const FEBRUARY_6: f64 = 47885.0;

fn warned(result: &InvoiceResult, words: &str) -> bool {
  result
    .warnings
    .iter()
    .any(|warning| warning.contains(words))
}

/// A date beside its label, far along the row, over a table whose first column is headed
/// `Date`.
fn a_date_beside_its_label_over_a_column_of_dates() -> Workbook {
  one(&[
    ("A1", Text("Invoice Date:")),
    ("F1", Date(MARCH_4)),
    ("A3", Text("Date")),
    ("B3", Text("Work")),
    ("C3", Text("Amount")),
    ("A4", Date(FEBRUARY_5)),
    ("B4", Text("Inspection")),
    ("C4", Money(120.0)),
    ("A5", Date(FEBRUARY_6)),
    ("B5", Text("Repair")),
    ("C5", Money(80.0)),
    ("B6", Text("Total")),
    ("C6", MoneyFormula("C4+C5", 200.0)),
  ])
}

#[test]
fn a_date_cell_beside_its_label_is_the_invoice_date_over_a_date_under_a_column_heading() {
  let book = a_date_beside_its_label_over_a_column_of_dates();
  assert_eq!(
    read_from_labels(&book)
      .fields
      .invoice_date
      .map(|date| date.value)
      .as_deref(),
    Some("2031-02-05"),
    "the page alone takes the first date under the heading"
  );

  let result = book.invoice(None);
  let date = result.fields.invoice_date.as_ref().unwrap();
  assert_eq!(date.value, "2031-03-04");
  assert_eq!(date.text, "3/4/2031");
  assert_eq!(date.span, boxed(&book, 1, &["F1"]));
  assert!(
    warned(
      &result,
      "the cell beside `Invoice Date:` (Invoice!F1) holds 3/4/2031 (2031-03-04); the reading of the page gave 2/5/2031 (2031-02-05), which was set aside"
    ),
    "{:?}",
    result.warnings
  );
}

#[test]
fn a_date_cell_s_date_is_the_cell_s_own_whichever_way_round_its_text_shows_it() {
  let book = one(&[("A1", Text("Invoice Date:")), ("D1", DayFirst(MARCH_4))]);
  assert_eq!(
    read_from_labels(&book)
      .fields
      .invoice_date
      .map(|date| date.value)
      .as_deref(),
    Some("2031-04-03"),
    "the page alone reads the text month first"
  );
  let result = book.invoice(None);
  let date = result.fields.invoice_date.as_ref().unwrap();
  assert_eq!(date.value, "2031-03-04");
  assert_eq!(date.text, "04/03/2031");
  // The two readings are of the same text, so the warning says what each made of it.
  assert!(
    warned(
      &result,
      "the cell beside `Invoice Date:` (Invoice!D1) holds 04/03/2031 (2031-03-04); the reading of the page gave 04/03/2031 (2031-04-03), which was set aside"
    ),
    "{:?}",
    result.warnings
  );
}

#[test]
fn the_whole_of_the_cell_beside_its_label_is_the_invoice_number() {
  let book = one(&[("A1", Text("Invoice No:")), ("B1", Text("A-10045 REV 2"))]);
  assert_eq!(
    read_from_labels(&book)
      .fields
      .invoice_id
      .map(|id| id.value)
      .as_deref(),
    Some("A-10045"),
    "the page alone stops at the first word"
  );
  let result = book.invoice(None);
  let id = result.fields.invoice_id.as_ref().unwrap();
  assert_eq!(id.value, "A-10045 REV 2");
  assert_eq!(id.text, "A-10045 REV 2");
  assert_eq!(id.span, boxed(&book, 1, &["B1"]));
  assert!(
    warned(
      &result,
      "the cell beside `Invoice No:` (Invoice!B1) holds A-10045 REV 2; the reading of the page gave A-10045, which was set aside"
    ),
    "{:?}",
    result.warnings
  );
}

#[test]
fn a_number_cell_beside_its_label_is_the_invoice_number_however_short() {
  let book = one(&[("A1", Text("INVOICE #")), ("B1", Number(7.0))]);
  assert_eq!(
    read_from_labels(&book).fields.invoice_id,
    None,
    "the page alone takes one digit for no number"
  );
  let result = book.invoice(None);
  assert_eq!(result.fields.invoice_id.as_ref().unwrap().value, "7");
  assert!(!warned(&result, "set aside"), "{:?}", result.warnings);
}

#[test]
fn where_the_page_read_the_same_the_field_is_as_sure_as_one_gets_and_nothing_is_warned() {
  let book = one(&[
    ("A1", Text("Invoice No:")),
    ("D1", Text("A-10045")),
    ("A2", Text("Invoice Date:")),
    ("D2", Date(MARCH_4)),
  ]);
  let by_page = read_from_labels(&book);
  let result = book.invoice(None);
  let id = result.fields.invoice_id.as_ref().unwrap();
  let date = result.fields.invoice_date.as_ref().unwrap();
  assert_eq!(id.value, by_page.fields.invoice_id.unwrap().value);
  assert_eq!(date.value, by_page.fields.invoice_date.unwrap().value);
  assert_eq!((id.confidence, date.confidence), (0.99, 0.99));
  assert!(!warned(&result, "set aside"), "{:?}", result.warnings);
}

#[test]
fn of_two_labels_with_a_date_beside_them_the_one_that_says_more_is_believed() {
  let book = one(&[
    ("A1", Text("Date:")),
    ("B1", Date(FEBRUARY_5)),
    ("A2", Text("Invoice Date:")),
    ("B2", Date(MARCH_4)),
  ]);
  let result = book.invoice(None);
  assert_eq!(
    result.fields.invoice_date.as_ref().unwrap().value,
    "2031-03-04"
  );
}

#[test]
fn a_label_s_value_is_the_next_cell_that_shows_anything_and_never_another_label() {
  // A row of headings with their values under them: no heading has its value beside it.
  let book = one(&[
    ("A1", Text("Invoice No")),
    ("B1", Text("Date")),
    ("C1", Text("PO #")),
    ("A2", Text("A-10045")),
    ("B2", Date(MARCH_4)),
    ("C2", Text("PO-77")),
  ]);
  let by_page = read_from_labels(&book);
  let result = book.invoice(None);
  assert_eq!(result.fields.invoice_id, by_page.fields.invoice_id);
  assert_eq!(result.fields.invoice_date, by_page.fields.invoice_date);

  // What sits beside a label is not its value when it cannot be one: words where a date is
  // wanted, a date where a number is.
  let book = one(&[
    ("A1", Text("Invoice Date:")),
    ("B1", Text("see below")),
    ("A2", Text("Invoice No:")),
    ("B2", Date(MARCH_4)),
  ]);
  let result = book.invoice(None);
  assert_eq!(result.fields.invoice_id, None);
  assert_eq!(result.fields.invoice_date, None);
}

#[test]
fn the_cells_read_are_those_of_the_sheet_the_page_reader_read() {
  let pair = [("A1", Text("Invoice No:")), ("B1", Text("A-10045 REV 2"))];
  // A sheet with nothing on it is passed over, and a hidden one is on no page.
  let book = workbook(vec![
    sheet(
      "Hidden",
      true,
      &[("A1", Text("Invoice No:")), ("B1", Text("1 2 3"))],
    ),
    sheet("Cover", false, &[]),
    sheet("Invoice", false, &pair),
    sheet(
      "Next",
      false,
      &[("A1", Text("Invoice No:")), ("B1", Text("4 5 6"))],
    ),
  ]);
  let result = book.invoice(None);
  let id = result.fields.invoice_id.as_ref().unwrap();
  assert_eq!(id.value, "A-10045 REV 2");
  assert_eq!(id.span, boxed(&book, 2, &["B1"]));
}

#[test]
fn a_date_worked_out_as_today_is_the_day_the_file_was_saved_and_a_warning_says_so() {
  for formula in ["TODAY()", "(today())", "NOW()", "IF(A9=\"\",TODAY(),A9)"] {
    let book = one(&[
      ("A1", Text("Invoice Date:")),
      ("B1", DateFormula(formula, MARCH_4)),
    ]);
    let result = book.invoice(None);
    let date = result.fields.invoice_date.as_ref().unwrap();
    assert_eq!(date.value, "2031-03-04", "{formula}");
    assert_eq!(date.confidence, 0.35, "{formula}");
    assert!(
      warned(
        &result,
        "the invoice date (Invoice!B1) is worked out from today's date"
      ),
      "{formula}: {:?}",
      result.warnings
    );
  }

  // A formula that names no such function is a date like any other.
  let book = one(&[
    ("A1", Text("Invoice Date:")),
    ("B1", DateFormula("A9+30", MARCH_4)),
  ]);
  let result = book.invoice(None);
  assert!(result.fields.invoice_date.as_ref().unwrap().confidence > 0.9);
  assert!(!warned(&result, "today's date"), "{:?}", result.warnings);
}

#[test]
fn a_date_the_page_alone_read_is_warned_of_the_same_way_when_its_cell_is_today_s() {
  // Under its heading, with nothing beside the heading: no pair of cells, so the page's
  // reading stands, and the cell it came from is still asked.
  let book = one(&[
    ("A1", Text("Invoice Date")),
    ("A2", DateFormula("TODAY()", MARCH_4)),
  ]);
  let result = book.invoice(None);
  let date = result.fields.invoice_date.as_ref().unwrap();
  assert_eq!(date.value, "2031-03-04");
  assert_eq!(date.confidence, 0.35);
  assert!(
    warned(
      &result,
      "the invoice date (Invoice!A2) is worked out from today's date"
    ),
    "{:?}",
    result.warnings
  );
}

#[test]
fn a_document_is_as_sure_as_its_fields_are_once_the_cells_have_been_read() {
  let book = one(&[
    ("A1", Text("Invoice Date:")),
    ("B1", DateFormula("TODAY()", MARCH_4)),
  ]);
  let result = book.invoice(None);
  assert_eq!(
    result.confidence,
    document_confidence(&result.fields, false),
    "the date is the only key field, and the document is no surer than it"
  );
  assert_eq!(result.confidence, 0.35);
}

#[test]
fn a_date_written_after_its_label_in_the_same_cell_is_the_page_reader_s_to_read() {
  // The day the invoice says it was submitted on, the day it is due under a heading, and a
  // table of work whose lines have days of their own. No label has a cell beside it.
  let book = one(&[
    ("A1", Text("Submitted on 03/14/2031")),
    ("D3", Text("Due date")),
    ("D4", Date(47952.0)),
    ("A6", Text("Work")),
    ("C6", Text("Job Date")),
    ("A7", Text("Inspection")),
    ("C7", Date(FEBRUARY_5)),
  ]);
  let result = book.invoice(None);
  assert_eq!(result.fields, read_from_labels(&book).fields);
  assert_eq!(
    result
      .fields
      .invoice_date
      .as_ref()
      .map(|d| d.value.as_str()),
    Some("2031-03-14")
  );
  assert_eq!(
    result.fields.due_date.as_ref().map(|d| d.value.as_str()),
    Some("2031-04-14")
  );
}

#[test]
fn a_date_typed_as_a_day_its_month_does_not_have_is_read_as_the_month_s_last_day() {
  // A sheet keeps such a date as text, since it is no day: the thirty-first of April under
  // its heading, and the thirtieth of February beside its label.
  let book = one(&[
    ("A1", Text("Invoice Date:")),
    ("D1", Text("2/30/2031")),
    ("D3", Text("Due date")),
    ("D4", Text("4/31/2031")),
  ]);
  let result = book.invoice(None);
  let date = result
    .fields
    .invoice_date
    .as_ref()
    .expect("an invoice date");
  let due = result.fields.due_date.as_ref().expect("a due date");
  assert_eq!(
    (date.value.as_str(), date.text.as_str()),
    ("2031-02-28", "2/30/2031")
  );
  assert_eq!(
    (due.value.as_str(), due.text.as_str()),
    ("2031-04-30", "4/31/2031")
  );
  assert_eq!((date.confidence, due.confidence), (0.7, 0.7));
  assert!(
    warned(
      &result,
      "the invoice date is written `2/30/2031`, a day its month does not have; it was read as the month's last day, 2031-02-28"
    ) && warned(
      &result,
      "the due date is written `4/31/2031`, a day its month does not have; it was read as the month's last day, 2031-04-30"
    ),
    "{:?}",
    result.warnings
  );
}

#[test]
fn a_form_that_names_its_values_after_them_is_read_by_its_cells() {
  // The values in one column, and what each is in a column further along the row.
  let book = one(&[
    ("A2", Text("ACME Aviation Services")),
    ("A4", Text("Wichita, KS 67209")),
    ("H4", Date(MARCH_4)),
    ("L4", Text("BILLING DATE")),
    ("H6", Text("A-10045 REV 2")),
    ("L6", Text("INVOICE #")),
  ]);
  let by_page = read_from_labels(&book);
  assert_eq!(
    (by_page.fields.invoice_id, by_page.fields.invoice_date),
    (None, None),
    "the page alone looks for a value after its label"
  );

  let result = book.invoice(None);
  let id = result.fields.invoice_id.as_ref().expect("a number");
  let date = result.fields.invoice_date.as_ref().expect("a date");
  assert_eq!(id.value, "A-10045 REV 2");
  assert_eq!(id.span, boxed(&book, 1, &["H6"]));
  assert_eq!(
    (date.value.as_str(), date.text.as_str()),
    ("2031-03-04", "3/4/2031")
  );
  assert_eq!(date.span, boxed(&book, 1, &["H4"]));
  assert_eq!((id.confidence, date.confidence), (0.95, 0.95));
  assert_eq!(result.fields.due_date, None, "the sheet states none");
  assert!(!warned(&result, "set aside"), "{:?}", result.warnings);
}
