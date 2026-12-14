use super::super::extract_from_pages;
use super::super::testing::page;
use super::super::types::{InvoiceItem, InvoiceResult};
use crate::layout::PageLayout;

/// Where a run in type of ten points begins for it to end at `x1`.
fn ending(x1: f64, text: &str) -> f64 {
  x1 - 5.0 * text.chars().count() as f64
}

/// The head of an invoice, and under it these lines: each a baseline, where it begins, and
/// its words set close, so that no line is cut into cells and no table is found.
fn invoice(lines: &[(f64, f64, &str)]) -> PageLayout {
  let mut runs = vec![
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (380.0, 730.0, 10.0, false, "Invoice No: A-10045"),
  ];
  runs.extend(lines.iter().map(|&(y, x, text)| (x, y, 10.0, false, text)));
  page(&runs)
}

/// A line whose last word ends at `x1`.
fn flush(y: f64, x1: f64, text: &str) -> (f64, f64, &str) {
  (y, ending(x1, text), text)
}

fn read(lines: &[(f64, f64, &str)]) -> InvoiceResult {
  extract_from_pages(&[invoice(lines)], None)
}

fn amounts(items: &[InvoiceItem]) -> Vec<f64> {
  items
    .iter()
    .map(|item| item.amount.as_ref().map_or(f64::NAN, |amount| amount.value))
    .collect()
}

fn descriptions(items: &[InvoiceItem]) -> Vec<&str> {
  items
    .iter()
    .map(|item| item.description.as_ref().map_or("", |d| d.value.as_str()))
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
fn an_invoice_of_one_line_stated_in_a_sentence_has_that_line() {
  // The sum written out, its result left as it came out; and what is owed, to the cent.
  let r = read(&[
    (
      510.0,
      120.0,
      "18.5 hours x $61.20 each, annual inspection = 1132.2",
    ),
    (430.0, 90.0, "Amount Due: $ 1132.20"),
  ]);
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|t| t.value),
    Some(1132.2)
  );
  let items = &r.fields.items;
  assert_eq!(amounts(items), [1132.2]);
  assert_eq!(
    descriptions(items),
    ["hours x $61.20 each, annual inspection"]
  );
  // The two numbers of the row that multiply to it; the one written as money is the price.
  assert_eq!(counted(items), [(Some(18.5), Some(61.2))]);
  let item = &items[0];
  assert_eq!(item.amount.as_ref().unwrap().text, "1132.2");
  let span = item.span.as_ref().expect("where the line is");
  assert_eq!((span.page, span.y0), (1, 510.0));
  assert!(r.warnings.iter().all(|w| !w.contains("no line items")));

  // A result with more than the cents to it is read to the cent.
  let r = read(&[
    (
      510.0,
      120.0,
      "27.5 hours x $19.4567 each, wiring repair = 535.059",
    ),
    (430.0, 90.0, "Amount Due: $ 535.06"),
  ]);
  assert_eq!(amounts(&r.fields.items), [535.06]);

  // Never to the cent, and with no sum written out: the one row that closes on the total.
  let r = read(&[
    (510.0, 120.0, "4.00 hours X $31.5 each 126"),
    (430.0, 90.0, "Amount Due: $126.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [126.0]);
  assert_eq!(counted(&r.fields.items), [(Some(4.0), Some(31.5))]);
}

#[test]
fn two_rows_that_close_on_the_total_are_not_one_line() {
  let r = read(&[
    (510.0, 120.0, "Work done on the first visit 126"),
    (496.0, 120.0, "Work agreed for the second visit 126"),
    (430.0, 90.0, "Amount Due: $126.00"),
  ]);
  assert!(r.fields.items.is_empty());
  // Nor is the row that states the total itself.
  let r = read(&[(430.0, 90.0, "Amount Due: $126.00")]);
  assert!(r.fields.items.is_empty());
}

#[test]
fn the_figures_in_line_that_come_to_the_total_are_the_lines() {
  // Jobs written out one under another, their amounts set flush: no table, and a column of
  // figures. What each job came to is under a label of a total, and is no line.
  let r = read(&[
    (
      640.0,
      50.0,
      "First job: the left brake was found worn and was replaced",
    ),
    flush(626.0, 300.0, "Labor 3.0 hrs at 95.00 285.00"),
    flush(612.0, 300.0, "Brake pad set 160.00"),
    flush(598.0, 300.0, "Total for this job: 445.00"),
    (570.0, 50.0, "Second job: the wheels were balanced"),
    flush(556.0, 300.0, "Labor 1.0 hrs at 95.00 95.00"),
    flush(542.0, 300.0, "Total for this job: 95.00"),
    (300.0, 380.0, "Total: $540.00"),
  ]);
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|t| t.value),
    Some(540.0)
  );
  assert_eq!(amounts(&r.fields.items), [285.0, 160.0, 95.0]);
  assert_eq!(
    descriptions(&r.fields.items),
    ["Labor 3.0 hrs at", "Brake pad set", "Labor 1.0 hrs at"]
  );
  assert_eq!(
    counted(&r.fields.items),
    [
      (Some(3.0), Some(95.0)),
      (None, None),
      (Some(1.0), Some(95.0))
    ]
  );
}

#[test]
fn a_figure_that_sums_up_the_lines_above_it_is_their_subtotal_whatever_it_is_called() {
  let r = read(&[
    flush(626.0, 300.0, "Labor 3.0 hrs at 95.00 285.00"),
    flush(612.0, 300.0, "Brake pad set 160.00"),
    flush(598.0, 300.0, "The first job came to 445.00"),
    flush(556.0, 300.0, "Wheel balance 95.00"),
    // One line, and under it what the job came to: the same figure, worded.
    flush(542.0, 300.0, "The second job came to 95.00"),
    (300.0, 380.0, "Total: $540.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [285.0, 160.0, 95.0]);
  assert_eq!(
    descriptions(&r.fields.items),
    ["Labor 3.0 hrs at", "Brake pad set", "Wheel balance"]
  );
}

#[test]
fn the_figures_that_close_their_rows_are_the_lines_where_no_column_adds_up() {
  // Amounts that end their rows wherever the words before them end.
  let r = read(&[
    (626.0, 50.0, "Inspect the left brake 190.00"),
    (612.0, 50.0, "Fit the tire and true the wheel 142.50"),
    (300.0, 380.0, "Total: $332.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [190.0, 142.5]);
  assert_eq!(
    descriptions(&r.fields.items),
    ["Inspect the left brake", "Fit the tire and true the wheel"]
  );
}

#[test]
fn what_the_invoice_states_and_what_it_owes_from_before_are_not_lines() {
  // Freight stated apart, and a balance from the month before, in the column of the lines.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(598.0, 300.0, "Freight: 25.00"),
    flush(584.0, 300.0, "Previous Balance 120.00"),
    (300.0, 380.0, "Total: $370.50"),
  ]);
  assert_eq!(r.fields.shipping_cost.as_ref().map(|f| f.value), Some(25.0));
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // Freight on two rows: the invoice states one freight, the total less it is no sum of the
  // lines, and every row of the column together is the total.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Freight inbound 25.00"),
    flush(598.0, 300.0, "Freight outbound 40.00"),
    (300.0, 380.0, "Total: $365.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 25.0, 40.0]);
}

#[test]
fn a_line_is_read_off_its_row_and_the_rows_of_words_about_it() {
  // A table set too close to cut: its headings, lines that number themselves and name a
  // part, and words under the first of them.
  let r = read(&[
    (640.0, 40.0, "Item Part No Description Qty Price Amount"),
    (626.0, 50.0, "1 MS28775-228 Seal, main gear 2 150.00 300.00"),
    (615.0, 60.0, "fitted to the left leg"),
    (598.0, 50.0, "2 AN6227-17 Filter element 1 45.50 45.50"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  let items = &r.fields.items;
  assert_eq!(amounts(items), [300.0, 45.5]);
  assert_eq!(
    descriptions(items),
    ["Seal, main gear fitted to the left leg", "Filter element"]
  );
  let parts: Vec<Option<&str>> = items
    .iter()
    .map(|item| item.product_code.as_ref().map(|code| code.value.as_str()))
    .collect();
  assert_eq!(parts, [Some("MS28775-228"), Some("AN6227-17")]);
  assert_eq!(
    counted(items),
    [(Some(2.0), Some(150.0)), (Some(1.0), Some(45.5))]
  );

  // An amount alone on its row is described by the row above it.
  let r = read(&[
    (626.0, 50.0, "Repair of the cabin window shade motor"),
    flush(612.0, 300.0, "950.00"),
    (300.0, 380.0, "Total: $950.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [950.0]);
  assert_eq!(
    descriptions(&r.fields.items),
    ["Repair of the cabin window shade motor"]
  );

  // Words under a line that end in a label, or run on as a paragraph does, are not its
  // description.
  let r = read(&[
    (626.0, 50.0, "Inspect the left brake 190.00"),
    (615.0, 50.0, "Released by: R. Okafor"),
    (598.0, 50.0, "Fit the tire 142.50"),
    (
      587.0,
      50.0,
      "The wheel was trued after fitting and the aircraft was returned to service the same day",
    ),
    (300.0, 380.0, "Total: $332.50"),
  ]);
  assert_eq!(
    descriptions(&r.fields.items),
    ["Inspect the left brake", "Fit the tire"]
  );

  // Nor is a row that opens on the label of a total, whatever follows it.
  let r = read(&[
    (626.0, 50.0, "Inspect the left brake 190.00"),
    (615.0, 50.0, "Total after the deposit received"),
    (300.0, 380.0, "Total: $190.00"),
  ]);
  assert_eq!(descriptions(&r.fields.items), ["Inspect the left brake"]);
}

#[test]
fn a_line_that_takes_money_back_does_so_in_its_price() {
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 2 150.00 300.00"),
    flush(612.0, 300.0, "Core returned 1 (40.00) (40.00)"),
    (300.0, 380.0, "Total: $260.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, -40.0]);
  assert_eq!(
    counted(&r.fields.items),
    [(Some(2.0), Some(150.0)), (Some(1.0), Some(-40.0))]
  );
}

#[test]
fn figures_that_come_to_nothing_the_invoice_states_give_no_items_and_it_is_said() {
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    (300.0, 380.0, "Total: $900.00"),
  ]);
  assert!(r.fields.items.is_empty());
  assert_eq!(
    r.warnings
      .iter()
      .filter(|w| w.starts_with("no line items"))
      .count(),
    1
  );
}

#[test]
fn a_serial_number_in_a_line_read_from_figures_is_ranked_as_any_other() {
  // A line stated in a sentence names the aircraft the work was done on. Only a table's rows
  // rank a serial among them below one that stands apart.
  let r = read(&[
    (700.0, 50.0, "Serial Number"),
    (686.0, 50.0, "77120"),
    (
      510.0,
      50.0,
      "Serial Number: 20311 18.5 hours x $61.20 each, annual inspection = 1132.2",
    ),
    (430.0, 90.0, "Amount Due: $ 1132.20"),
  ]);
  assert_eq!(amounts(&r.fields.items), [1132.2]);
  let serial = r
    .fields
    .aircraft
    .first()
    .and_then(|a| a.serial_number.as_ref())
    .map(|s| s.value.as_str());
  assert_eq!(serial, Some("20311"));
  assert!(
    r.warnings
      .iter()
      .all(|w| !w.contains("stands among the line items"))
  );
}

#[test]
fn lines_are_checked_against_a_total_no_label_points_at() {
  // No label of a total anywhere: the amount the page states twice is the reader's guess at
  // one, and the lines that come to it are the lines.
  let r = read(&[
    (626.0, 50.0, "Inspect the left brake 190.00"),
    (612.0, 50.0, "Fit the tire and true the wheel 142.50"),
    flush(560.0, 300.0, "332.50"),
    flush(300.0, 540.0, "USD 332.50"),
  ]);
  let total = r
    .fields
    .invoice_total
    .as_ref()
    .expect("a guess at the total");
  assert_eq!(total.value, 332.5);
  assert!(r.warnings.iter().any(|w| w.contains("is a last resort")));
  assert_eq!(amounts(&r.fields.items), [190.0, 142.5]);

  // A guess is often the largest of the lines: one line that "comes to" it says nothing, and
  // nothing is said of the lines either.
  let r = read(&[
    (626.0, 50.0, "Inspect the left brake 190.00"),
    (612.0, 50.0, "Fit the tire and true the wheel 142.50"),
  ]);
  assert!(r.fields.invoice_total.is_some());
  assert!(r.fields.items.is_empty(), "{:?}", amounts(&r.fields.items));
  assert!(r.warnings.iter().all(|w| !w.starts_with("no line items")));
}

#[test]
fn a_figure_is_no_line_under_a_label_of_a_total_at_the_head_or_the_foot_of_its_words() {
  // In the column of the lines: a total its label closes on, a balance its label opens on,
  // and a row that opens on a total and states it past a count.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(598.0, 300.0, "Charges and fees total: $ 500.00"),
    flush(584.0, 300.0, "Balance Due: 120.00"),
    flush(570.0, 300.0, "Total for the first visit, 2 items: 80.00"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // A row that multiplies out is a line, whatever stands in front of its amount.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 2 @ 150.00 Total: 300.00"),
    flush(612.0, 300.0, "Filter element 1 @ 45.50 Total: 45.50"),
    (300.0, 380.0, "Invoice Total: $345.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);
  assert_eq!(
    counted(&r.fields.items),
    [(Some(2.0), Some(150.0)), (Some(1.0), Some(45.5))]
  );
}

#[test]
fn the_amounts_the_reader_read_as_the_invoice_s_own_are_not_lines_wherever_their_labels_are() {
  // The total in a box at the head of the page, under its label, and the one line after it.
  let r = read(&[
    (640.0, 400.0, "Invoice Total"),
    (626.0, 400.0, "$190.00"),
    flush(570.0, 300.0, "Inspect the left brake 190.00"),
  ]);
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|t| t.value),
    Some(190.0)
  );
  assert_eq!(descriptions(&r.fields.items), ["Inspect the left brake"]);

  // The tax under its label, in the column of the lines: with it the lines would come to
  // the total, and it is the invoice's tax all the same.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    (590.0, 275.0, "Sales Tax"),
    flush(576.0, 300.0, "27.64"),
    (300.0, 380.0, "Total: $373.14"),
  ]);
  assert_eq!(r.fields.total_tax.as_ref().map(|t| t.value), Some(27.64));
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);
}

#[test]
fn what_is_a_figure_and_what_is_only_a_number() {
  // A number with a decimal that follows no equals sign, and a whole number that follows
  // one: neither is an amount, and the one line beside them is the invoice's.
  let r = read(&[
    flush(626.0, 300.0, "Inspect the left brake 190.00"),
    flush(612.0, 300.0, "Hours on the job 7.5"),
    flush(598.0, 300.0, "Crew on the job = 2"),
    (300.0, 380.0, "Total: $190.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [190.0]);
}

#[test]
fn two_numbers_multiply_to_an_amount_to_within_a_rounding_and_the_first_two_that_do_are_taken() {
  // A rate carried to four places.
  let r = read(&[
    (
      510.0,
      120.0,
      "27.5 hours x $19.4567 each, wiring repair = 535.059",
    ),
    (430.0, 90.0, "Amount Due: $ 535.06"),
  ]);
  assert_eq!(counted(&r.fields.items), [(Some(27.5), Some(19.4567))]);
  // A line's own number is no factor of its amount.
  let r = read(&[
    (626.0, 50.0, "1 Seal, main gear 2 150.00 300.00"),
    (612.0, 50.0, "2 Filter element 3 15.00 45.00"),
    (300.0, 380.0, "Total: $345.00"),
  ]);
  assert_eq!(
    counted(&r.fields.items),
    [(Some(2.0), Some(150.0)), (Some(3.0), Some(15.0))]
  );
  assert_eq!(
    descriptions(&r.fields.items),
    ["Seal, main gear", "Filter element"]
  );
}

#[test]
fn a_column_is_figures_whose_right_edges_are_in_line_and_the_one_furthest_right_comes_first() {
  // Two columns of figures six points apart, the lines in the left one and what was paid on
  // each in the right: set flush, each is a column of its own.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(626.0, 341.0, "10.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(612.0, 341.0, "10.00"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // Figures set by hand, their right edges a few points out of line, with a column after
  // them: they are a column still, and its lines come in the order they are read.
  let r = read(&[
    flush(626.0, 304.0, "Seal, main gear 300.00"),
    flush(626.0, 380.0, "10.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(612.0, 380.0, "10.00"),
    flush(598.0, 296.0, "Brake pad set 160.00"),
    flush(598.0, 380.0, "10.00"),
    (300.0, 420.0, "Total: $505.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5, 160.0]);

  // One of each: the price and the amount both come to the total, and the amount is the
  // one further right.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 150.00"),
    flush(626.0, 380.0, "150.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(612.0, 380.0, "45.50"),
    (300.0, 420.0, "Total: $195.50"),
  ]);
  let at: Vec<f64> = r
    .fields
    .items
    .iter()
    .map(|item| item.amount.as_ref().unwrap().span.as_ref().unwrap().x1)
    .collect();
  assert_eq!(at, [380.0, 380.0]);
}

#[test]
fn which_figures_sum_up_the_lines_above_them() {
  // A total in the column starts the count again: a line after it that equals the two lines
  // before it is a line.
  let r = read(&[
    flush(626.0, 300.0, "Labor 3.0 hrs at 95.00 285.00"),
    flush(612.0, 300.0, "Brake pad set 160.00"),
    flush(598.0, 300.0, "Total for this job: 445.00"),
    flush(570.0, 300.0, "Wheel, overhauled 445.00"),
    (300.0, 380.0, "Total: $890.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [285.0, 160.0, 445.0]);

  // Two lines of one amount, each alone on its row under what it is for, and a nought
  // between them: neither sums up the other.
  let r = read(&[
    flush(640.0, 300.0, "Labor 3.0 hrs at 95.00 285.00"),
    flush(626.0, 300.0, "Brake pad set 160.00"),
    flush(612.0, 300.0, "The first job came to 445.00"),
    (590.0, 50.0, "Wheel trued, left"),
    flush(579.0, 300.0, "95.00"),
    flush(565.0, 300.0, "Discount 0.00"),
    (551.0, 50.0, "Wheel trued, right"),
    flush(540.0, 300.0, "95.00"),
    (300.0, 380.0, "Total: $635.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [285.0, 160.0, 95.0, 95.0]);
  assert_eq!(
    descriptions(&r.fields.items)[2..],
    ["Wheel trued, left", "Wheel trued, right"]
  );

  // A subtotal printed alone under its one line is read as one only when nothing else
  // adds up.
  let r = read(&[
    flush(626.0, 300.0, "Wheel trued 95.00"),
    flush(612.0, 300.0, "95.00"),
    flush(598.0, 300.0, "Brake pad set 160.00"),
    (300.0, 380.0, "Total: $255.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [95.0, 160.0]);
}

#[test]
fn lines_come_to_the_total_give_or_take_the_cent_each_was_rounded_by_and_a_credit_s_do_too() {
  let r = read(&[
    flush(626.0, 300.0, "First share of the hangar fee 33.33"),
    flush(612.0, 300.0, "Second share of the hangar fee 33.33"),
    flush(598.0, 300.0, "Third share of the hangar fee 33.33"),
    (300.0, 380.0, "Total: $100.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [33.33, 33.33, 33.33]);

  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear returned (300.00)"),
    flush(612.0, 300.0, "Filter element returned (45.50)"),
    (300.0, 380.0, "Total: ($345.50)"),
  ]);
  assert_eq!(amounts(&r.fields.items), [-300.0, -45.5]);
}

#[test]
fn what_the_lines_of_a_column_may_come_to() {
  // The subtotal, where the total holds freight on two rows.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(598.0, 300.0, "Freight inbound 10.00"),
    flush(584.0, 300.0, "Freight outbound 15.00"),
    (314.0, 380.0, "Subtotal: $345.50"),
    (300.0, 380.0, "Total: $370.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);
  // The total less the tax; and the total less the tax and the freight.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(598.0, 300.0, "Sales Tax: 27.64"),
    (300.0, 380.0, "Total: $373.14"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(598.0, 300.0, "Sales Tax: 27.64"),
    flush(584.0, 300.0, "Freight: 25.00"),
    (300.0, 380.0, "Total: $398.14"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);
}

#[test]
fn the_one_row_that_closes_on_the_total_says_what_it_is_for() {
  // A row that closes on the total with no words before it, and one under a label of a
  // total, are not the invoice's one line.
  let r = read(&[
    (510.0, 120.0, "4.00 31.5 126"),
    (430.0, 90.0, "Amount Due: $126.00"),
  ]);
  assert!(r.fields.items.is_empty());
  let r = read(&[
    (510.0, 120.0, "Annual hangar inspection 126"),
    (470.0, 120.0, "Total Labor 126"),
    (430.0, 90.0, "Total: $126.00"),
  ]);
  assert_eq!(descriptions(&r.fields.items), ["Annual hangar inspection"]);
  // Nor is the row the reader read what is owed from, whatever words open it.
  let r = read(&[
    (510.0, 120.0, "Annual hangar inspection 126"),
    (470.0, 120.0, "Please remit the Balance Due 126"),
    (430.0, 90.0, "Total: $126.00"),
  ]);
  assert_eq!(r.fields.amount_due.as_ref().map(|d| d.value), Some(126.0));
  assert_eq!(descriptions(&r.fields.items), ["Annual hangar inspection"]);
  // A currency and a number say nothing of what they are for.
  let r = read(&[
    (510.0, 120.0, "Thank you for your business"),
    (496.0, 120.0, "USD 126"),
    (430.0, 90.0, "Total: $126.00"),
  ]);
  assert!(r.fields.items.is_empty());
  // A guess at the total, stated twice and with no lines that come to it: its second
  // stating is the total again, and no line.
  let r = read(&[
    flush(560.0, 300.0, "332.50"),
    flush(300.0, 540.0, "USD 332.50"),
  ]);
  assert!(r.fields.invoice_total.is_some());
  assert!(r.fields.items.is_empty());
}

#[test]
fn what_a_line_s_row_gives_besides_its_amount() {
  // No heading names a part: a word that looks like one is part of the description.
  let r = read(&[
    (626.0, 50.0, "MS28775-228 Seal, main gear 2 150.00 300.00"),
    (300.0, 380.0, "Total: $300.00"),
  ]);
  let item = &r.fields.items[0];
  assert_eq!(item.product_code, None);
  assert_eq!(
    item.description.as_ref().map(|d| d.value.as_str()),
    Some("MS28775-228 Seal, main gear")
  );
  // Under a heading that names parts, the word that begins near it is the part, and one that
  // begins far from it is not.
  let r = read(&[
    (640.0, 40.0, "Part No Description Qty Price Amount"),
    (
      626.0,
      50.0,
      "MS28775-228 Seal for gear 44B-7 2 150.00 300.00",
    ),
    (300.0, 380.0, "Total: $300.00"),
  ]);
  let item = &r.fields.items[0];
  assert_eq!(
    item.product_code.as_ref().map(|c| c.value.as_str()),
    Some("MS28775-228")
  );
  assert_eq!(
    item.description.as_ref().map(|d| d.value.as_str()),
    Some("Seal for gear 44B-7")
  );
  // The price is the one written as money, wherever it stands.
  let r = read(&[
    (626.0, 50.0, "Seal, main gear $150.00 2 300.00"),
    (300.0, 380.0, "Total: $300.00"),
  ]);
  assert_eq!(counted(&r.fields.items), [(Some(2.0), Some(150.0))]);
  // The same words under two headings are said once.
  let r = read(&[
    (626.0, 50.0, "Seal main gear Seal main gear 300.00"),
    (300.0, 380.0, "Total: $300.00"),
  ]);
  assert_eq!(descriptions(&r.fields.items), ["Seal main gear"]);
  // Three rows of words under a line: two carry its description on, and no more.
  let r = read(&[
    (626.0, 50.0, "Inspect the left brake 190.00"),
    (615.0, 50.0, "pads at half wear"),
    (604.0, 50.0, "disc within limits"),
    (593.0, 50.0, "nothing else found"),
    (300.0, 380.0, "Total: $190.00"),
  ]);
  assert_eq!(
    descriptions(&r.fields.items),
    ["Inspect the left brake pads at half wear disc within limits"]
  );
  // Words a good way under a line are not about it.
  let r = read(&[
    (626.0, 50.0, "Inspect the left brake 190.00"),
    (590.0, 50.0, "Thank you for your custom"),
    (300.0, 380.0, "Total: $190.00"),
  ]);
  assert_eq!(descriptions(&r.fields.items), ["Inspect the left brake"]);
}

#[test]
fn a_line_stated_again_less_the_discount_its_row_names_is_one_line() {
  // What the line is for and how many at what price, then what it comes to after the
  // discount: one line, whose amount is the second.
  let r = read(&[
    (
      510.0,
      120.0,
      "30 hours x $150.00 each, left engine = $4,500.00",
    ),
    (496.0, 120.0, "Less 12 % for the service plan = $3,960.00"),
    (430.0, 90.0, "Amount Due: $3,960.00"),
  ]);
  let items = &r.fields.items;
  assert_eq!(amounts(items), [3960.0]);
  assert_eq!(counted(items), [(Some(30.0), Some(150.0))]);
  assert_eq!(
    descriptions(items),
    ["hours x $150.00 each, left engine Less 12 % for the service plan"]
  );
  let discount = items[0].discount.as_ref().expect("what was taken off");
  assert_eq!((discount.value, discount.text.as_str()), (540.0, "12"));
  let span = items[0].span.as_ref().expect("where the line is");
  assert_eq!((span.y0, span.y1), (496.0, 520.0));

  // Two such lines: the amounts before their discounts are no lines beside them.
  let r = read(&[
    (
      538.0,
      120.0,
      "20 hours x $100.00 each, left engine = $2,000.00",
    ),
    (524.0, 120.0, "Less 10% for the service plan = $1,800.00"),
    (
      510.0,
      120.0,
      "10 hours x $50.00 each, right engine = $500.00",
    ),
    (496.0, 120.0, "Less 10% for the service plan = $450.00"),
    (430.0, 90.0, "Amount Due: $2,250.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [1800.0, 450.0]);
  assert_eq!(
    counted(&r.fields.items),
    [(Some(20.0), Some(100.0)), (Some(10.0), Some(50.0))]
  );

  // The rows above may be several, one of them alone not nought: its row says what the line
  // is for. Here the price is the one after the discount, and multiplies to the amount after.
  let r = read(&[
    (
      524.0,
      120.0,
      "48 hours x $75.00 each, left engine = $4,800.00",
    ),
    (510.0, 120.0, "hours x each, right engine = $ 0.00"),
    (496.0, 120.0, "Less 25 % for the service plan = $3,600.00"),
    (430.0, 90.0, "Amount Due: $3,600.00"),
  ]);
  let items = &r.fields.items;
  assert_eq!(amounts(items), [3600.0]);
  assert_eq!(counted(items), [(Some(48.0), Some(75.0))]);
  assert_eq!(
    descriptions(items),
    ["hours x $75.00 each, left engine Less 25 % for the service plan"]
  );
  assert_eq!(items[0].discount.as_ref().map(|d| d.value), Some(1200.0));

  // Two rows above that are not nought: the line is theirs together, and neither row alone
  // says what it is for.
  let r = read(&[
    (
      524.0,
      120.0,
      "20 hours x $100.00 each, left engine = $2,000.00",
    ),
    (
      510.0,
      120.0,
      "10 hours x $50.00 each, right engine = $500.00",
    ),
    (496.0, 120.0, "Less 10 % for the service plan = $2,250.00"),
    (430.0, 90.0, "Amount Due: $2,250.00"),
  ]);
  let items = &r.fields.items;
  assert_eq!(amounts(items), [2250.0]);
  assert_eq!(descriptions(items), ["Less 10 % for the service plan"]);
  assert_eq!(counted(items), [(None, None)]);
  assert_eq!(items[0].discount.as_ref().map(|d| d.value), Some(250.0));

  // A row whose amount is not the one above it less the percentage it names is a line of
  // its own, as it was.
  let r = read(&[
    (
      510.0,
      120.0,
      "30 hours x $150.00 each, left engine = $4,500.00",
    ),
    (496.0, 120.0, "Less 12 % for the service plan = $3,961.00"),
    (430.0, 90.0, "Amount Due: $3,961.00"),
  ]);
  let items = &r.fields.items;
  assert_eq!(descriptions(items), ["Less 12 % for the service plan"]);
  assert!(items[0].discount.is_none());
  // So is one whose row names a count and no percentage, and one that names a percentage
  // of nought.
  let r = read(&[
    (
      510.0,
      120.0,
      "30 hours x $150.00 each, left engine = $4,500.00",
    ),
    (496.0, 120.0, "Less 12 units returned = $3,960.00"),
    (430.0, 90.0, "Amount Due: $3,960.00"),
  ]);
  assert_eq!(descriptions(&r.fields.items), ["Less 12 units returned"]);
  assert!(r.fields.items[0].discount.is_none());
  let r = read(&[
    (
      510.0,
      120.0,
      "30 hours x $150.00 each, left engine = $4,500.00",
    ),
    (496.0, 120.0, "At 0 % markup = $4,500.00"),
    (430.0, 90.0, "Amount Due: $4,500.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [4500.0]);
  assert!(r.fields.items[0].discount.is_none());

  // Set flush in one column, the amounts before the discounts are no lines beside those
  // after them; and what was taken off is given to the cent.
  let r = read(&[
    flush(538.0, 400.0, "Wash and wax, left engine = $100.10"),
    flush(524.0, 400.0, "Less 10% for the service plan = $90.09"),
    flush(510.0, 400.0, "Wash and wax, right engine = $200.00"),
    flush(496.0, 400.0, "Less 10% for the service plan = $180.00"),
    (430.0, 90.0, "Amount Due: $270.09"),
  ]);
  assert_eq!(amounts(&r.fields.items), [90.09, 180.0]);
  let off: Vec<f64> = r
    .fields
    .items
    .iter()
    .map(|item| item.discount.as_ref().expect("what was taken off").value)
    .collect();
  assert_eq!(off, [10.01, 20.0]);
  let said = r.fields.items[0]
    .description
    .as_ref()
    .and_then(|d| d.span.as_ref())
    .expect("where it is said");
  assert_eq!((said.y0, said.y1), (524.0, 548.0));

  // A total that names a discount is the total, and the lines above it are lines still:
  // here they come to the subtotal the page states over them.
  let r = read(&[
    (700.0, 380.0, "Subtotal: $300.00"),
    flush(626.0, 300.0, "Seal, main gear 100.00"),
    flush(612.0, 300.0, "Filter element 200.00"),
    flush(598.0, 300.0, "Total after 10 % discount: 270.00"),
  ]);
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|t| t.value),
    Some(270.0)
  );
  assert_eq!(amounts(&r.fields.items), [100.0, 200.0]);
}

/// Pages of one document, numbered from one: each its lines, as `invoice` takes them, without
/// the head of an invoice.
fn pages(each: &[&[(f64, f64, &str)]]) -> Vec<PageLayout> {
  each
    .iter()
    .zip(1u32..)
    .map(|(lines, number)| {
      let runs: Vec<(f64, f64, f64, bool, &str)> = lines
        .iter()
        .map(|&(y, x, text)| (x, y, 10.0, false, text))
        .collect();
      let mut made = page(&runs);
      made.page = number;
      made
    })
    .collect()
}

fn warned(r: &InvoiceResult) -> bool {
  r.warnings.iter().any(|w| w.starts_with("no line items"))
}

#[test]
fn a_figure_s_label_is_the_words_since_the_number_before_it() {
  // A word that is a label elsewhere opens the row, and a count stands between it and the
  // amount: the amount is the line's.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Balance weights, set of 4 fitted 45.50"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // A row of totals states them all along it, each under its column: none is a line, though
  // only the first has the label in front of it.
  let r = read(&[
    (640.0, 50.0, "Total 480.00 260.00 740.00"),
    (626.0, 50.0, "Brake 285.00 160.00 445.00"),
    (612.0, 50.0, "Wheel 195.00 100.00 295.00"),
    (300.0, 380.0, "Invoice Total: $740.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [445.0, 295.0]);
}

#[test]
fn which_words_make_a_figure_a_total_or_a_charge() {
  // A total's label closes the words, with only a currency after it.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(598.0, 300.0, "Shop supplies total USD 20.00"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // A word like a label's, and a total's label in the midst of the words: both are lines.
  let r = read(&[
    flush(626.0, 300.0, "Repaired total loss of pressure 300.00"),
    flush(612.0, 300.0, "Imported gasket set 45.50"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // A subtotal stated twice, above the lines and under them: the reader takes one as the
  // invoice's, and the other is no line by the label its words close on.
  let r = read(&[
    flush(654.0, 300.0, "Parts and labor subtotal 345.50"),
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(598.0, 300.0, "Subtotal 345.50"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // Two taxes, of which the reader states one: the other is a charge by its label, and
  // the two are lines only together, where the lines need them to add up.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    flush(598.0, 300.0, "GST 15.00"),
    flush(584.0, 300.0, "PST 12.64"),
    (300.0, 380.0, "Total: $373.14"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5, 15.0, 12.64]);

  // A charge's label in the midst of the words makes no charge of them: here on a page the
  // reader takes no amounts from, with the tax and the total on the last.
  let r = extract_from_pages(
    &pages(&[
      &[(700.0, 50.0, "Invoice No: A-10045")],
      &[
        flush(626.0, 300.0, "Seal, main gear 300.00"),
        flush(612.0, 300.0, "Replace freight door seal 45.50"),
      ],
      &[
        (314.0, 380.0, "Sales Tax: $27.64"),
        (300.0, 380.0, "Total: $373.14"),
      ],
    ]),
    None,
  );
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);
}

#[test]
fn a_figure_stands_where_the_reader_read_an_amount_only_on_that_page_and_in_that_place() {
  // The total on the first page, and on the second a line's amount at the same place.
  let r = extract_from_pages(
    &pages(&[
      &[
        (700.0, 50.0, "Invoice No: A-10045"),
        (300.0, 380.0, "Total: $345.50"),
      ],
      &[
        (300.0, 380.0, "Fitted: $300.00"),
        (286.0, 380.0, "Filter element 45.50"),
      ],
    ]),
    None,
  );
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // A line and the tax on one baseline: the line's amount is not the tax's.
  let r = read(&[
    (626.0, 50.0, "Seal, main gear 300.00"),
    (612.0, 50.0, "Filter element 45.50"),
    (612.0, 400.0, "Sales Tax: 27.64"),
    (300.0, 380.0, "Total: $373.14"),
  ]);
  assert_eq!(r.fields.total_tax.as_ref().map(|t| t.value), Some(27.64));
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // The subtotal and the freight under their labels, above the lines and in their column.
  let r = read(&[
    (690.0, 275.0, "Subtotal"),
    flush(676.0, 300.0, "345.50"),
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(r.fields.sub_total.as_ref().map(|s| s.value), Some(345.5));
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);
  let r = read(&[
    (690.0, 275.0, "Freight"),
    flush(676.0, 300.0, "25.00"),
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    (300.0, 380.0, "Total: $370.50"),
  ]);
  assert_eq!(r.fields.shipping_cost.as_ref().map(|f| f.value), Some(25.0));
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);
}

#[test]
fn figures_set_flush_are_a_column_before_those_only_near_in_line() {
  // A figure that is no line, six points out of line with the lines and closing its own row:
  // flush columns are asked first, and the lines are one.
  let r = read(&[
    flush(640.0, 294.0, "Hours since overhaul 1,204.50"),
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // A column that drifts, each figure two points right of the one above: every one is in
  // line with the one before it, and the last is twelve points from the first.
  let said: Vec<String> = (0..7)
    .map(|n| format!("Shim, size {} 10.00", n + 1))
    .collect();
  let mut lines: Vec<(f64, f64, &str)> = said
    .iter()
    .enumerate()
    .map(|(n, text)| flush(626.0 - 14.0 * n as f64, 300.0 + 2.0 * n as f64, text))
    .collect();
  lines.push(flush(660.0, 200.0, "Hours since overhaul 1,204.50"));
  lines.push((300.0, 380.0, "Total: $70.00"));
  assert_eq!(read(&lines).fields.items.len(), 7);

  // Each line once, at a price that is its amount: both columns come to the total, and the
  // amounts are the one further right, with the price and the count before them.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 1 300.00 300.00"),
    flush(612.0, 300.0, "Filter element 1 145.50 145.50"),
    (300.0, 380.0, "Total: $445.50"),
  ]);
  assert_eq!(
    counted(&r.fields.items),
    [(Some(1.0), Some(300.0)), (Some(1.0), Some(145.5))]
  );
}

#[test]
fn which_figures_are_subtotals_and_which_only_look_like_one() {
  // After a total of a part, the count starts again: a line that equals the two lines of the
  // job before it is a line.
  let r = read(&[
    flush(640.0, 300.0, "Brake labor 100.00"),
    flush(626.0, 300.0, "Brake pad set 50.00"),
    flush(612.0, 300.0, "The brake job came to 150.00"),
    flush(598.0, 300.0, "Total Labor 150.00"),
    flush(584.0, 300.0, "Wheel alignment 150.00"),
    (300.0, 380.0, "Total: $300.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [100.0, 50.0, 150.0]);

  // A line two dollars off what the lines before it come to is a line.
  let r = read(&[
    flush(640.0, 300.0, "Brake labor 100.00"),
    flush(626.0, 300.0, "Brake pad set 50.00"),
    flush(612.0, 300.0, "The brake job came to 150.00"),
    flush(598.0, 300.0, "Wheel alignment 152.00"),
    flush(584.0, 300.0, "Valve cap 10.00"),
    (300.0, 380.0, "Total: $312.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [100.0, 50.0, 152.0, 10.0]);

  // What repeats the one line before it is its subtotal when words say so, and a line of
  // the same amount when it stands bare.
  let r = read(&[
    flush(640.0, 300.0, "Seal, main gear 100.00"),
    flush(626.0, 300.0, "Seal, as quoted 100.00"),
    flush(612.0, 300.0, "Filter element 50.00"),
    flush(598.0, 300.0, "50.00"),
    (300.0, 380.0, "Total: $200.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [100.0, 50.0, 50.0]);

  // What sums up several lines is their subtotal though it stands bare.
  let r = read(&[
    flush(640.0, 300.0, "Brake labor 100.00"),
    flush(626.0, 300.0, "Brake pad set 50.00"),
    flush(612.0, 300.0, "150.00"),
    flush(598.0, 300.0, "Valve cap 30.00"),
    flush(584.0, 300.0, "30.00"),
    (300.0, 380.0, "Total: $210.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [100.0, 50.0, 30.0, 30.0]);
}

#[test]
fn how_near_the_lines_come_to_what_the_invoice_states() {
  // Six lines each rounded up a third of a cent: two cents over the total between them.
  let said: Vec<String> = (0..6)
    .map(|n| format!("Share {} of the hangar fee 16.67", n + 1))
    .collect();
  let mut lines: Vec<(f64, f64, &str)> = said
    .iter()
    .enumerate()
    .map(|(n, text)| flush(626.0 - 14.0 * n as f64, 300.0, text))
    .collect();
  lines.push((300.0, 380.0, "Total: $100.00"));
  assert_eq!(read(&lines).fields.items.len(), 6);

  // One line a cent under the total.
  let r = read(&[
    flush(626.0, 300.0, "Inspect the left brake 150.00"),
    (300.0, 380.0, "Total: $150.01"),
  ]);
  assert_eq!(amounts(&r.fields.items), [150.0]);

  // Charges read as lines may come to the subtotal: freight on two rows, and a tax apart.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Freight inbound 25.00"),
    flush(598.0, 300.0, "Freight outbound 40.00"),
    (328.0, 380.0, "Subtotal: $365.00"),
    (314.0, 380.0, "Sales Tax: $29.20"),
    (300.0, 380.0, "Total: $394.20"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 25.0, 40.0]);

  // Amounts before the tax in one column and after it in the next: both add up, to the
  // total less the tax and to the total, and the column further right is the lines'.
  let r = read(&[
    flush(626.0, 380.0, "Seal, main gear 100.00 110.00"),
    flush(612.0, 380.0, "Filter element 200.00 220.00"),
    (314.0, 420.0, "Sales Tax: $30.00"),
    (300.0, 420.0, "Total: $330.00"),
  ]);
  assert_eq!(amounts(&r.fields.items), [110.0, 220.0]);

  // A subtotal of nought is come to by no lines at all: a column that holds only totals
  // does not stand for the lines.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Filter element 45.50"),
    (314.0, 380.0, "Subtotal: $0.00"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);

  // A line of nought is no line.
  let r = read(&[
    flush(626.0, 300.0, "Seal, main gear 300.00"),
    flush(612.0, 300.0, "Core charge 0.00"),
    flush(598.0, 300.0, "Filter element 45.50"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [300.0, 45.5]);
}

#[test]
fn what_is_said_where_no_lines_are_found() {
  // Nothing but the total: there was nothing to read as a line, and nothing is said.
  let r = read(&[(430.0, 90.0, "Amount Due: $126.00")]);
  assert!(r.fields.items.is_empty() && !warned(&r));
  // Nor where the only figure that is no total is nought.
  let r = read(&[
    flush(626.0, 300.0, "Core charge 0.00"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert!(r.fields.items.is_empty() && !warned(&r));
}

#[test]
fn which_row_is_an_invoice_s_one_line() {
  // A total of nought has no one line.
  let r = read(&[
    (510.0, 120.0, "Warranty repair of the latch 0"),
    (430.0, 90.0, "Total: $0.00"),
  ]);
  assert!(r.fields.items.is_empty());
  // A row that closes on another number than the total is not it.
  let r = read(&[
    (510.0, 120.0, "Annual hangar inspection 150"),
    (430.0, 90.0, "Total: $126.00"),
  ]);
  assert!(r.fields.items.is_empty());
  // One letter in front of the number says nothing.
  let r = read(&[(510.0, 120.0, "N 126"), (430.0, 90.0, "Total: $126.00")]);
  assert!(r.fields.items.is_empty());
  // A long row that opens on a total's label states the total, however many words follow.
  let r = read(&[
    (
      510.0,
      120.0,
      "Total of the work carried out on the left main gear 126",
    ),
    (430.0, 90.0, "Amount Due: $126.00"),
  ]);
  assert!(r.fields.items.is_empty());
  // A credit's one line: the total is given without its sign, and the row takes it back.
  let r = read(&[
    (510.0, 120.0, "Hangar deposit returned -126"),
    (430.0, 90.0, "Total: -$126.00"),
  ]);
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|t| t.value),
    Some(126.0)
  );
  assert_eq!(amounts(&r.fields.items), [-126.0]);
  // Two lines stated in sentences that close on whole numbers: neither is the other's words.
  let r = read(&[
    (510.0, 120.0, "4 hours x $25 each, first visit = 100"),
    (499.0, 120.0, "2 hours x $13 each, second visit = 26"),
    (430.0, 90.0, "Amount Due: $126.00"),
  ]);
  assert_eq!(
    descriptions(&r.fields.items),
    [
      "hours x $25 each, first visit",
      "hours x $13 each, second visit"
    ]
  );
}

#[test]
fn two_numbers_multiply_to_an_amount_to_within_a_cent_or_a_twentieth_of_a_percent() {
  // A price printed to the cent that was carried further: two and a half cents out in ten
  // thousand dollars.
  let r = read(&[
    (
      510.0,
      120.0,
      "7.5 hours x $1,333.33 each, engine wash = $10,000.00",
    ),
    (430.0, 90.0, "Amount Due: $10,000.00"),
  ]);
  assert_eq!(counted(&r.fields.items), [(Some(7.5), Some(1333.33))]);
  // A cent out in twelve dollars.
  let r = read(&[
    (510.0, 120.0, "3 seals x $4.11 each = $12.34"),
    (430.0, 90.0, "Amount Due: $12.34"),
  ]);
  assert_eq!(counted(&r.fields.items), [(Some(3.0), Some(4.11))]);
}

#[test]
fn a_number_is_a_figure_when_it_is_written_to_the_cent_or_follows_an_equals_sign() {
  // A rate carried to four places, in the column of the lines, is no amount.
  let r = read(&[
    flush(626.0, 300.0, "Inspect the left brake 190.00"),
    flush(612.0, 300.0, "Fit the tire 142.50"),
    flush(598.0, 300.0, "Rate for each hour 19.4567"),
    (300.0, 380.0, "Total: $332.50"),
  ]);
  assert_eq!(amounts(&r.fields.items), [190.0, 142.5]);
}

#[test]
fn which_word_of_a_row_is_its_part_number() {
  let part = |lines: &[(f64, f64, &str)]| {
    let r = read(lines);
    let item = r.fields.items[0].clone();
    (
      item.product_code.map(|code| code.value),
      item.description.map(|d| d.value).unwrap_or_default(),
    )
  };
  let total = (300.0, 380.0, "Total: $300.00");
  let headings = (640.0, 40.0, "Part No Description Qty Price Amount");
  // A word under the heading with no digit in it, and one with a digit far from the heading.
  assert_eq!(
    part(&[
      headings,
      (626.0, 50.0, "Seal for gear 44B-7 2 150.00 300.00"),
      total
    ]),
    (None, "Seal for gear 44B-7".to_string())
  );
  // Two characters are no part number; nor is a word with a bracket in it; nor a figure.
  assert_eq!(
    part(&[
      headings,
      (626.0, 50.0, "A1 Seal, main gear 2 150.00 300.00"),
      total
    ]),
    (None, "A1 Seal, main gear".to_string())
  );
  assert_eq!(
    part(&[
      headings,
      (626.0, 50.0, "(R2) Seal, main gear 2 150.00 300.00"),
      total
    ]),
    (None, "(R2) Seal, main gear".to_string())
  );
  assert_eq!(
    part(&[
      headings,
      (626.0, 50.0, "12.50 gallons of fluid 300.00"),
      total
    ])
    .0,
    None
  );
  // A heading with a sign on it names parts as well, and so does one with a colon after it;
  // two words that head columns are a row of headings.
  for headings in [
    "Part# Description Qty Price Amount",
    "Part: Details Qty: Each",
  ] {
    assert_eq!(
      part(&[
        (640.0, 40.0, headings),
        (626.0, 50.0, "MS28775-228 Seal, main gear 2 150.00 300.00"),
        total
      ]),
      (
        Some("MS28775-228".to_string()),
        "Seal, main gear".to_string()
      ),
      "{headings}"
    );
  }
  // One such word in a row of words is no row of headings.
  assert_eq!(
    part(&[
      (640.0, 40.0, "Part numbers are given below"),
      (626.0, 50.0, "MS28775-228 Seal, main gear 2 150.00 300.00"),
      total
    ])
    .0,
    None
  );
  // Of two rows of headings, the nearer above the line is its own.
  assert_eq!(
    part(&[
      (654.0, 40.0, "Part No Description Qty Price Amount"),
      (640.0, 40.0, "Description Part No Qty Price Amount"),
      (626.0, 20.0, "Seal, main gear MS28775-228 2 150.00 300.00"),
      total
    ]),
    (
      Some("MS28775-228".to_string()),
      "Seal, main gear".to_string()
    )
  );
  // Headings more than fourteen rows above the line are another table's.
  let said: Vec<String> = (0..15)
    .map(|n| format!("Remark {} on the work order", n + 1))
    .collect();
  let mut lines: Vec<(f64, f64, &str)> =
    vec![(750.0, 40.0, "Part No Description Qty Price Amount")];
  lines.extend(
    said
      .iter()
      .enumerate()
      .map(|(n, text)| (736.0 - 12.0 * n as f64, 320.0, text.as_str())),
  );
  lines.push((540.0, 50.0, "MS28775-228 Seal, main gear 2 150.00 300.00"));
  lines.push(total);
  assert_eq!(part(&lines).0, None);
}

#[test]
fn the_number_that_opens_a_line_is_its_own_only_in_a_table_that_numbers_them() {
  // One line, and no heading: the count that opens it is part of what it says.
  let r = read(&[
    (626.0, 50.0, "2 Seal, main gear 300.00"),
    (300.0, 380.0, "Total: $300.00"),
  ]);
  assert_eq!(descriptions(&r.fields.items), ["2 Seal, main gear"]);
  // One line under headings that open on a heading for the lines' numbers.
  let r = read(&[
    (640.0, 40.0, "Item Description Qty Price Amount"),
    (626.0, 50.0, "7 Seal, main gear 300.00"),
    (300.0, 380.0, "Total: $300.00"),
  ]);
  assert_eq!(descriptions(&r.fields.items), ["Seal, main gear"]);
  // Under such headings a letter is no number, and stays.
  let r = read(&[
    (640.0, 40.0, "Item Description Qty Price Amount"),
    (626.0, 50.0, "A Seal, main gear 300.00"),
    (300.0, 380.0, "Total: $300.00"),
  ]);
  assert_eq!(descriptions(&r.fields.items), ["A Seal, main gear"]);
  // Lines that every one open on a number are numbered, with a point after it or without;
  // where one of them does not, none is.
  let r = read(&[
    (626.0, 50.0, "1. Seal, main gear 300.00"),
    (612.0, 50.0, "2. Filter element 45.50"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(
    descriptions(&r.fields.items),
    ["Seal, main gear", "Filter element"]
  );
  let r = read(&[
    (626.0, 50.0, "2 Seal, main gear 300.00"),
    (612.0, 50.0, "Filter element 45.50"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(
    descriptions(&r.fields.items),
    ["2 Seal, main gear", "Filter element"]
  );
  // A number of four digits is a code, and no line's number.
  let r = read(&[
    (626.0, 50.0, "1001 Seal, main gear 300.00"),
    (612.0, 50.0, "1002 Filter element 45.50"),
    (300.0, 380.0, "Total: $345.50"),
  ]);
  assert_eq!(
    descriptions(&r.fields.items),
    ["1001 Seal, main gear", "1002 Filter element"]
  );
}

#[test]
fn which_rows_of_words_carry_a_line_s_description_on() {
  let said = |under: &str| {
    let r = read(&[
      (626.0, 50.0, "Inspect the left brake 190.00"),
      (615.0, 50.0, under),
      (300.0, 380.0, "Total: $190.00"),
    ]);
    descriptions(&r.fields.items)[0].to_string()
  };
  // A row that opens on a subtotal's label is not the line's.
  assert_eq!(
    said("Subtotal before the deposit"),
    "Inspect the left brake"
  );
  // A total's label in the midst of a row, and a word like a label's at its head, are words.
  assert_eq!(
    said("Fitted the total pressure probe"),
    "Inspect the left brake Fitted the total pressure probe"
  );
  assert_eq!(
    said("Imported under bond"),
    "Inspect the left brake Imported under bond"
  );
  // A row of signs and a count is not words.
  assert_eq!(said("* * * 12 * * *"), "Inspect the left brake");

  // An amount alone on its row with words under it is described by those, and not by the
  // row above it as well.
  let r = read(&[
    (626.0, 50.0, "Hangar rent for March"),
    flush(612.0, 300.0, "950.00"),
    (601.0, 50.0, "paid by transfer"),
    (300.0, 380.0, "Total: $950.00"),
  ]);
  assert_eq!(descriptions(&r.fields.items), ["paid by transfer"]);
}

#[test]
fn a_line_says_where_it_stands_how_sure_it_is_and_in_what_currency() {
  let mut made = invoice(&[
    (640.0, 40.0, "Part No Description Qty Price Amount"),
    (626.0, 50.0, "MS28775-228 Seal, main gear 2 150.00 300.00"),
    (612.0, 50.0, "Filter element 1 45.50 45.50"),
    (300.0, 380.0, "Total: USD 345.50"),
  ]);
  let read_it = |made: &PageLayout| extract_from_pages(std::slice::from_ref(made), None);
  let r = read_it(&made);
  let items = &r.fields.items;
  assert_eq!(amounts(items), [300.0, 45.5]);
  // A line's box opens on its part number, or on its first word where it names no part, and
  // closes on its amount; its description's box is its words'.
  let boxed = |item: &InvoiceItem| {
    let span = item.span.as_ref().expect("a box");
    let said = item
      .description
      .as_ref()
      .and_then(|d| d.span.as_ref())
      .expect("a box");
    (span.x0, span.x1, said.x0, said.x1)
  };
  assert_eq!(boxed(&items[0]), (50.0, 265.0, 110.0, 185.0));
  assert_eq!(boxed(&items[1]), (50.0, 190.0, 50.0, 120.0));
  // The amounts are in the document's currency, and as sure as a checked line is.
  for item in items {
    let amount = item.amount.as_ref().unwrap();
    let price = item.unit_price.as_ref().unwrap();
    assert_eq!(amount.currency_code.as_deref(), Some("USD"));
    assert_eq!(price.currency_code.as_deref(), Some("USD"));
    assert_eq!((amount.confidence, price.confidence), (0.9, 0.9));
  }
  // A recognized word is as sure as the recognizer was of it, at the most.
  let at = made
    .words
    .iter()
    .position(|word| word.text == "300.00")
    .expect("the first line's amount");
  made.words[at].confidence = Some(0.5);
  let r = read_it(&made);
  assert_eq!(r.fields.items[0].amount.as_ref().unwrap().confidence, 0.45);
}

#[test]
fn a_line_of_a_page_that_claims_more_words_than_the_page_holds_does_not_stop_the_reading() {
  // Pages come from callers too. A line that runs past the page's words is read as far as
  // they go: here it is the line of the total, so no lines can be checked, and none are
  // returned.
  let mut made = invoice(&[
    (626.0, 50.0, "Inspect the left brake 190.00"),
    (300.0, 380.0, "Total: $190.00"),
  ]);
  let last = made.lines.len() - 1;
  made.lines[last].word_count += 5;
  let r = extract_from_pages(&[made], None);
  assert!(r.fields.items.is_empty());
}
