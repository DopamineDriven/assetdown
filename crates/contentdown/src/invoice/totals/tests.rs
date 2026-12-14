use super::super::amounts::Amount;
use super::super::lexicon::Field;
use super::*;
use crate::invoice::types::FieldSpan;

fn cand(field: Field, value: f64, y: f64) -> TotalCandidate {
  TotalCandidate {
    field,
    amount: Amount {
      value: value.abs(),
      negative: value < 0.0,
      code: None,
      symbol: Some("$".into()),
    },
    text: format!("${value:.2}"),
    span: FieldSpan {
      page: 1,
      x0: 400.0,
      y0: y,
      x1: 500.0,
      y1: y + 10.0,
    },
    base: 0.76,
  }
}

/// A candidate as well labeled as `base` says.
fn labeled(field: Field, value: f64, y: f64, base: f64) -> TotalCandidate {
  TotalCandidate {
    base,
    ..cand(field, value, y)
  }
}

#[test]
fn subtotal_plus_tax_reconciles_and_lifts_every_participant() {
  let t = resolve(
    &[
      cand(Field::SubTotal, 85.0, 400.0),
      cand(Field::Tax, 8.5, 388.0),
      cand(Field::Total, 93.5, 376.0),
      cand(Field::AmountDue, 93.5, 300.0),
    ],
    None,
  );
  assert!(t.reconciled);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 93.5);
  assert_eq!(t.amount_due.as_ref().unwrap().value, 93.5);
  assert_eq!(t.sub_total.as_ref().unwrap().value, 85.0);
  assert_eq!(t.total_tax.as_ref().unwrap().value, 8.5);
  for f in [&t.sub_total, &t.total_tax, &t.invoice_total, &t.amount_due] {
    assert!(
      (f.as_ref().unwrap().confidence - 0.96).abs() < 1e-9,
      "{}",
      f.as_ref().unwrap().confidence
    );
  }
  assert_eq!(
    t.invoice_total.as_ref().unwrap().currency_symbol.as_deref(),
    Some("$")
  );
  assert!(!t.negative);
}

#[test]
fn several_tax_lines_sum_and_a_due_amount_stands_in_for_a_missing_total() {
  let t = resolve(
    &[
      cand(Field::SubTotal, 4500.0, 300.0),
      cand(Field::Tax, 225.0, 286.0),
      cand(Field::Tax, 448.88, 272.0),
      cand(Field::Total, 5173.88, 256.0),
    ],
    Some("CAD"),
  );
  assert!(t.reconciled);
  assert!((t.total_tax.as_ref().unwrap().value - 673.88).abs() < 1e-9);
  assert_eq!(
    t.invoice_total.as_ref().unwrap().currency_code.as_deref(),
    Some("CAD")
  );

  let t = resolve(
    &[
      cand(Field::SubTotal, 12450.0, 300.0),
      cand(Field::Tax, 871.5, 286.0),
      cand(Field::AmountDue, 13321.5, 270.0),
    ],
    None,
  );
  assert!(t.reconciled);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 13321.5);
  assert_eq!(
    t.invoice_total.as_ref().unwrap().span.as_ref().unwrap().y0,
    270.0,
    "the due amount's span"
  );
  assert_eq!(t.amount_due.as_ref().unwrap().value, 13321.5);
}

#[test]
fn exact_reconciliation_beats_one_within_a_percent_and_a_due_line_alone_is_the_total() {
  let t = resolve(
    &[
      cand(Field::SubTotal, 85.0, 400.0),
      cand(Field::Tax, 8.0, 500.0),
      cand(Field::Tax, 8.5, 388.0),
      cand(Field::Total, 93.5, 376.0),
    ],
    None,
  );
  assert_eq!(
    t.total_tax.as_ref().unwrap().value,
    8.5,
    "the exact tax, not the column item within 1%"
  );

  let mut page1 = cand(Field::Total, 10.0, 100.0);
  page1.span.page = 1;
  let mut page2 = cand(Field::Total, 250.0, 400.0);
  page2.span.page = 2;
  let t = resolve(&[page1, page2], None);
  assert_eq!(
    t.invoice_total.as_ref().unwrap().value,
    250.0,
    "the last page's total, not page 1's"
  );

  let t = resolve(
    &[
      cand(Field::Total, 93.5, 300.0),
      cand(Field::AmountDue, -12.5, 280.0),
    ],
    None,
  );
  assert!(!t.negative, "an overpaid balance is not a credit note");

  let t = resolve(&[cand(Field::AmountDue, 93.5, 300.0)], None);
  assert_eq!(
    t.invoice_total.as_ref().unwrap().value,
    93.5,
    "an amount due alone is the total"
  );
  assert_eq!(t.amount_due.as_ref().unwrap().value, 93.5);
}

#[test]
fn a_total_beside_a_totals_block_outranks_a_lone_total_on_a_later_page() {
  let sub = cand(Field::SubTotal, 900.0, 300.0);
  let total = cand(Field::Total, 1000.0, 250.0);
  let mut lone = cand(Field::Total, 412.8, 500.0);
  lone.span.page = 2;
  let t = resolve(&[sub, total, lone], None);
  assert!(!t.reconciled, "900 is not 1000");
  assert_eq!(
    t.invoice_total.as_ref().unwrap().value,
    1000.0,
    "the page with the totals block, not the later page"
  );
}

#[test]
fn without_a_reconciliation_the_lowest_total_wins_and_a_negative_total_is_flagged() {
  let t = resolve(
    &[
      cand(Field::Total, 10.0, 500.0),
      cand(Field::Total, 250.0, 300.0),
    ],
    None,
  );
  assert!(!t.reconciled);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 250.0);
  assert!(
    (t.invoice_total.as_ref().unwrap().confidence - 0.76).abs() < 1e-9,
    "no bonus"
  );

  let t = resolve(&[cand(Field::Total, -1200.0, 300.0)], None);
  assert!(t.negative);
  assert_eq!(
    t.invoice_total.as_ref().unwrap().value,
    1200.0,
    "credit amounts are absolute"
  );
}

#[test]
fn noughts_that_add_up_to_nought_do_not_outrank_a_total_that_is_printed() {
  // A subtotal and a tax of nought beside a total that is not (carriage alone, say), with a
  // payment of nought under it: `0 + 0 = 0` reconciles nothing.
  let under = resolve(
    &[
      cand(Field::SubTotal, 0.0, 400.0),
      cand(Field::Tax, 0.0, 388.0),
      cand(Field::Total, 64.15, 376.0),
      cand(Field::AmountDue, 0.0, 364.0),
    ],
    None,
  );
  assert_eq!(under.invoice_total.as_ref().unwrap().value, 64.15);
  assert!(!under.reconciled);
  // The same when the nought is itself read as a total, above the printed one or below it.
  for y in [382.0, 352.0] {
    let t = resolve(
      &[
        cand(Field::SubTotal, 0.0, 400.0),
        cand(Field::Tax, 0.0, 388.0),
        cand(Field::Total, 64.15, 376.0),
        cand(Field::Total, 0.0, y),
      ],
      None,
    );
    assert_eq!(t.invoice_total.as_ref().unwrap().value, 64.15, "y {y}");
    assert!(!t.reconciled, "y {y}");
  }
}

#[test]
fn a_due_amount_that_is_not_nought_stands_in_before_one_that_is() {
  let nought = cand(Field::AmountDue, 0.0, 300.0);
  let owed = cand(Field::AmountDue, 212.4, 340.0);
  for dues in [
    [nought.clone(), owed.clone()],
    [owed.clone(), nought.clone()],
  ] {
    let t = resolve(&dues, None);
    assert_eq!(t.invoice_total.as_ref().unwrap().value, 212.4);
  }
}

#[test]
fn a_page_of_nothing_but_noughts_still_has_a_total_of_nought() {
  let t = resolve(
    &[
      cand(Field::SubTotal, 0.0, 400.0),
      cand(Field::Tax, 0.0, 388.0),
      cand(Field::Total, 0.0, 376.0),
    ],
    None,
  );
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 0.0);
  assert!(!t.reconciled, "noughts reconcile nothing");
}

#[test]
fn freight_is_part_of_what_a_subtotal_and_its_tax_come_to() {
  let t = resolve(
    &[
      // The amount of the invoice's one line, under a column headed `Total`.
      labeled(Field::Total, 241.30, 440.0, 0.70),
      cand(Field::SubTotal, 241.30, 162.0),
      cand(Field::Tax, 0.0, 151.0),
      cand(Field::Shipping, 63.45, 122.0),
      cand(Field::Total, 304.75, 107.0),
    ],
    None,
  );
  assert!(t.reconciled);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 304.75);
  assert_eq!(t.sub_total.as_ref().unwrap().value, 241.30);
  assert_eq!(t.shipping_cost.as_ref().unwrap().value, 63.45);
  assert!((t.shipping_cost.as_ref().unwrap().confidence - 0.96).abs() < 1e-9);

  // Freight that takes no part in a sum is still the freight the page states.
  let t = resolve(
    &[
      cand(Field::Shipping, 15.0, 122.0),
      cand(Field::Total, 90.0, 107.0),
    ],
    None,
  );
  assert!(!t.reconciled);
  assert_eq!(t.shipping_cost.as_ref().unwrap().value, 15.0);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 90.0);
}

#[test]
fn a_subtotal_that_only_equals_a_total_does_not_set_aside_a_larger_one_as_well_labeled() {
  // The freight line prints nought while the total holds a charge the page does not break
  // out: nothing adds up to it, and it is the total all the same.
  let t = resolve(
    &[
      labeled(Field::Total, 181.0, 440.0, 0.70),
      cand(Field::SubTotal, 181.0, 166.0),
      cand(Field::Tax, 0.0, 151.0),
      cand(Field::Shipping, 0.0, 122.0),
      cand(Field::Total, 196.0, 107.0),
    ],
    None,
  );
  assert!(!t.reconciled, "two amounts being equal reconciles nothing");
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 196.0);
  assert_eq!(t.sub_total.as_ref().unwrap().value, 181.0);

  // An amount due stands against it the same way: `Total Due`, whose opening `Total` points
  // at the same amount.
  let t = resolve(
    &[
      cand(Field::SubTotal, 507.42, 468.0),
      labeled(Field::Total, 507.42, 158.0, 0.70),
      labeled(Field::Total, 1534.28, 121.0, 0.86),
      labeled(Field::AmountDue, 1534.28, 121.0, 0.96),
    ],
    None,
  );
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 1534.28);
}

#[test]
fn a_subtotal_equal_to_the_total_is_the_total_where_nothing_better_says_otherwise() {
  // No tax: the subtotal and the total are the same amount, and that is the invoice's.
  let plain = [
    cand(Field::SubTotal, 100.0, 400.0),
    cand(Field::Tax, 0.0, 388.0),
    cand(Field::Total, 100.0, 376.0),
  ];
  let t = resolve(&plain, None);
  assert!(t.reconciled);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 100.0);

  // A smaller total, and a larger one less well labeled, change nothing.
  for other in [
    cand(Field::Total, 20.0, 200.0),
    labeled(Field::Total, 500.0, 200.0, 0.5),
  ] {
    let mut with = plain.to_vec();
    with.push(other);
    let t = resolve(&with, None);
    assert!(t.reconciled);
    assert_eq!(t.invoice_total.as_ref().unwrap().value, 100.0);
  }
}

#[test]
fn only_a_total_on_the_subtotal_s_page_and_in_its_currency_stands_against_it() {
  let plain = [
    cand(Field::SubTotal, 405.0, 98.0),
    cand(Field::Tax, 0.0, 85.0),
    cand(Field::Total, 405.0, 73.0),
  ];
  // A statement of several invoices on a later page, with its own total and amount due.
  let mut later = [
    cand(Field::Total, 4124.0, 405.0),
    cand(Field::AmountDue, 4124.0, 365.0),
  ];
  for candidate in &mut later {
    candidate.span.page = 3;
  }
  let mut with = plain.to_vec();
  with.extend(later);
  let t = resolve(&with, None);
  assert!(t.reconciled);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 405.0);

  // The same total again in another currency, which is a larger number and no larger amount.
  let coded = |field: Field, value: f64, y: f64, code: &str| {
    let mut c = cand(field, value, y);
    c.amount.symbol = None;
    c.amount.code = Some(code.to_string());
    c
  };
  let t = resolve(
    &[
      coded(Field::SubTotal, 1530.2, 434.0, "USD"),
      coded(Field::Total, 1530.2, 415.0, "USD"),
      coded(Field::Total, 6791.26, 391.0, "AED"),
    ],
    None,
  );
  assert!(t.reconciled);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 1530.2);

  // An amount that names no currency is in the page's.
  let t = resolve(
    &[
      cand(Field::SubTotal, 1530.2, 434.0),
      cand(Field::Total, 1530.2, 415.0),
      coded(Field::Total, 6791.26, 391.0, "AED"),
    ],
    Some("USD"),
  );
  assert!(t.reconciled);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 1530.2);
}

#[test]
fn an_amount_due_a_cent_over_the_total_is_the_same_total_and_sets_nothing_aside() {
  let t = resolve(
    &[
      cand(Field::SubTotal, 1000.0, 162.0),
      cand(Field::Total, 1000.0, 120.0),
      cand(Field::AmountDue, 1000.01, 107.0),
    ],
    None,
  );
  assert!(t.reconciled);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 1000.0);
}

#[test]
fn a_sum_that_takes_in_the_freight_is_believed_before_two_amounts_that_are_equal() {
  let t = resolve(
    &[
      // The goods and their freight together, labeled as a subtotal further up the page.
      cand(Field::SubTotal, 120.0, 180.0),
      cand(Field::SubTotal, 100.0, 162.0),
      cand(Field::Shipping, 20.0, 122.0),
      cand(Field::Total, 120.0, 107.0),
    ],
    None,
  );
  assert!(t.reconciled);
  assert_eq!(t.sub_total.as_ref().unwrap().value, 100.0);
  assert_eq!(t.shipping_cost.as_ref().unwrap().value, 20.0);
}

#[test]
fn freight_that_takes_no_part_in_a_sum_that_adds_up_is_returned_and_is_no_surer_for_it() {
  let t = resolve(
    &[
      cand(Field::SubTotal, 100.0, 162.0),
      cand(Field::Tax, 10.0, 151.0),
      cand(Field::Shipping, 5.0, 122.0),
      cand(Field::Total, 110.0, 107.0),
    ],
    None,
  );
  assert!(t.reconciled);
  let freight = t.shipping_cost.as_ref().unwrap();
  assert_eq!(freight.value, 5.0);
  assert!(
    (freight.confidence - 0.76).abs() < 1e-9,
    "as its label left it"
  );
  assert!(t.sub_total.as_ref().unwrap().confidence > 0.9);
}

#[test]
fn a_subtotal_of_nought_adds_up_to_nothing() {
  // A subtotal left at nought in one block, the freight, a line's amount under a column
  // headed `Total` that is the freight's, and the invoice's own subtotal and amount due.
  let t = resolve(
    &[
      cand(Field::SubTotal, 0.0, 431.0),
      cand(Field::Shipping, 85.0, 400.0),
      labeled(Field::Total, 85.0, 500.0, 0.96),
      cand(Field::SubTotal, 1930.0, 375.0),
      labeled(Field::AmountDue, 1930.0, 339.0, 0.96),
    ],
    None,
  );
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 1930.0);
  assert_eq!(t.sub_total.as_ref().unwrap().value, 1930.0);
  // With nothing else to go by, nought and the freight are still no sum.
  let t = resolve(
    &[
      cand(Field::SubTotal, 0.0, 431.0),
      cand(Field::Shipping, 85.0, 400.0),
      cand(Field::Total, 85.0, 380.0),
    ],
    None,
  );
  assert!(!t.reconciled);
}

#[test]
fn the_totals_of_the_parts_that_come_to_the_amount_due_leave_it_the_invoice_s_total() {
  // What the charges came to and what the labor came to, side by side, and under them what
  // is owed: no subtotal, and no sum of one.
  let parts = |due: f64| {
    resolve(
      &[
        labeled(Field::Total, 240.0, 731.0, 0.90),
        labeled(Field::Total, 3105.0, 731.0, 0.99),
        cand(Field::Total, 0.0, 702.0),
        labeled(Field::AmountDue, due, 663.0, 0.99),
      ],
      None,
    )
  };
  let t = parts(3345.0);
  assert!(!t.reconciled);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 3345.0);
  assert_eq!(t.amount_due.as_ref().unwrap().value, 3345.0);
  // An amount due they do not come to (a balance brought forward in it, say) is not the
  // invoice's total: that is still a total the page states.
  let t = parts(5000.0);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 3105.0);
  // Nor is one they come to only within a few dollars.
  let t = parts(3347.0);
  assert_eq!(t.invoice_total.as_ref().unwrap().value, 3105.0);
  // One total under the amount due is a total, not parts: it is read where it stands.
  let t = resolve(
    &[
      labeled(Field::Total, 3105.0, 731.0, 0.99),
      labeled(Field::AmountDue, 3105.0, 663.0, 0.99),
    ],
    None,
  );
  let total = t.invoice_total.as_ref().unwrap();
  assert_eq!(total.span.as_ref().map(|span| span.y0), Some(731.0));
  // Parts on another page than the amount due say nothing of it.
  let mut elsewhere = labeled(Field::AmountDue, 3345.0, 663.0, 0.99);
  elsewhere.span.page = 2;
  let t = resolve(
    &[
      labeled(Field::Total, 240.0, 731.0, 0.90),
      labeled(Field::Total, 3105.0, 731.0, 0.99),
      elsewhere,
    ],
    None,
  );
  assert_ne!(t.invoice_total.as_ref().unwrap().value, 3345.0);
}

#[test]
fn of_the_totals_two_pages_state_the_larger_is_the_invoice_s() {
  let on = |page: u32, value: f64, y: f64| {
    let mut c = labeled(Field::Total, value, y, 0.94);
    c.span.page = page;
    c
  };
  let total = |items: &[TotalCandidate]| {
    let t = resolve(items, None);
    let total = t.invoice_total.expect("a total");
    (total.value, total.span.expect("where it is").page)
  };
  // The first page states the whole, and the last closes on the total of one of its parts.
  assert_eq!(
    total(&[on(1, 8420.0, 211.0), on(4, 310.0, 592.0)]),
    (8420.0, 1)
  );
  // The other way about: the last page's, where an invoice of several pages totals up.
  assert_eq!(
    total(&[on(1, 310.0, 211.0), on(4, 8420.0, 592.0)]),
    (8420.0, 4)
  );
  // A page's own total is the lowest it states, whatever stands above that: a larger amount
  // higher up a page is not weighed against another page's.
  assert_eq!(
    total(&[
      on(1, 9000.0, 600.0),
      on(1, 310.0, 211.0),
      on(4, 8420.0, 592.0)
    ]),
    (8420.0, 4)
  );
  // A total on a page that also states a tax, a subtotal, or an amount due comes before one
  // on a page that states none, whichever is the larger.
  let mut tax = labeled(Field::Tax, 40.0, 225.0, 0.94);
  tax.span.page = 1;
  assert_eq!(
    total(&[on(1, 540.0, 211.0), tax, on(4, 8420.0, 592.0)]),
    (540.0, 1)
  );
  // The sheets of a workbook are not pages of one document: the last sheet's total stands,
  // whatever a sheet before it states.
  let sheets = resolve_among(
    &[on(1, 8420.0, 211.0), on(4, 310.0, 592.0)],
    None,
    Pages::Sheets,
  );
  assert_eq!(sheets.invoice_total.map(|t| t.value), Some(310.0));
  // Two pages that state one amount: it is read where the invoice ends.
  assert_eq!(
    total(&[on(1, 8420.0, 211.0), on(4, 8420.0, 592.0)]),
    (8420.0, 4)
  );
}
