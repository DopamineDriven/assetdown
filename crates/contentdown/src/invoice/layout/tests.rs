use super::super::testing::acme_page;
use super::*;
use crate::invoice::types::CurrencySource;

#[test]
fn repeated_page_numbers_never_abort_the_host() {
  let mut empty = acme_page();
  empty.words.clear();
  empty.lines.clear();
  let r = extract_from_pages(&[empty, acme_page()], None);
  assert_eq!(r.fields.invoice_id.unwrap().value, "A-10045");
  assert!(
    r.warnings.iter().any(|w| w.contains("page number")),
    "{:?}",
    r.warnings
  );
}

#[test]
fn everyday_lines_do_not_fabricate_fields() {
  use super::super::testing::page;
  let r = extract_from_pages(
    &[page(&[
      (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
      (380.0, 744.0, 10.0, false, "Due Date: 01/31/2016"),
      (380.0, 730.0, 10.0, false, "Invoice Date: 01/25/2016"),
      (380.0, 716.0, 10.0, false, "Invoice No: A-1"),
      (380.0, 702.0, 10.0, false, "Vendor #: 4471"),
      (380.0, 688.0, 10.0, false, "Customer No: 10045"),
      (50.0, 660.0, 10.0, false, "Terms: Net 30"),
      (50.0, 640.0, 10.0, false, "Total hours worked on site 12"),
      (400.0, 300.0, 10.0, false, "Total"),
      (500.0, 300.0, 10.0, false, "$93.50"),
      (400.0, 286.0, 10.0, false, "Amount Due"),
      (500.0, 286.0, 10.0, false, "-$12.50"),
    ])],
    None,
  );
  assert_eq!(r.fields.invoice_date.unwrap().value, "2016-01-25");
  assert_eq!(r.fields.due_date.unwrap().value, "2016-01-31");
  assert_eq!(
    r.fields.vendor_name.unwrap().value,
    "ACME AVIATION SERVICES"
  );
  assert_eq!(r.fields.customer_id.unwrap().value, "10045");
  assert!(r.fields.customer_name.is_none());
  assert!(
    r.fields.sub_total.is_none(),
    "`Net 30` is terms, not a subtotal"
  );
  assert_eq!(
    r.fields.invoice_total.unwrap().value,
    93.5,
    "prose with a trailing number is not a total"
  );
  assert_eq!(
    r.document_type,
    InvoiceDocumentType::Invoice,
    "an overpaid balance is not a credit note"
  );
  assert!(r.credit_signals.is_empty());
}

#[test]
fn a_bare_title_anchors_nothing_below_or_beside_it() {
  use super::super::testing::page;
  let r = extract_from_pages(
    &[page(&[
      (50.0, 760.0, 12.0, true, "INVOICE"),
      (50.0, 744.0, 10.0, false, "1200 Hangar Road"),
      (300.0, 760.0, 10.0, false, "03/14/2024"),
      (50.0, 700.0, 14.0, true, "ACME AVIATION SERVICES"),
    ])],
    None,
  );
  assert!(r.fields.invoice_id.is_none(), "{:?}", r.fields.invoice_id);
  assert!(r.fields.total_tax.is_none());
  let r = extract_from_pages(
    &[page(&[
      (50.0, 760.0, 12.0, true, "TAX INVOICE"),
      (50.0, 744.0, 10.0, false, "123 Main Street"),
    ])],
    None,
  );
  assert!(r.fields.invoice_id.is_none());
  assert!(r.fields.total_tax.is_none());
}

#[test]
fn a_two_thousand_word_line_is_read_in_well_under_a_second() {
  use super::super::testing::page;
  let text: String = (0..400)
    .map(|i| format!("word{i} alpha beta Date gamma"))
    .collect::<Vec<_>>()
    .join(" ");
  let p = page(&[(10.0, 700.0, 10.0, false, &text)]);
  let started = std::time::Instant::now();
  let _ = extract_from_pages(&[p], None);
  assert!(
    started.elapsed().as_millis() < 1000,
    "{} ms",
    started.elapsed().as_millis()
  );
}

#[test]
fn a_cover_page_summary_outranks_the_itemization_pages() {
  use super::super::testing::page;
  // A cover page: a three-column summary (Time & Materials, Flat Rate, Total) whose totals
  // labels sit left of three amounts, then a "Total Amount" line; the last page is a job card
  // with its own section total and the only "Bill To" line.
  let cover = page(&[
    (50.0, 760.0, 14.0, true, "INVOICE 2048811"),
    (330.0, 700.0, 10.0, false, "Invoice Date: 11/06/2026"),
    (180.0, 306.0, 10.0, false, "Time & Materials"),
    (306.0, 306.0, 10.0, false, "Flat Rate"),
    (418.0, 306.0, 10.0, false, "Total"),
    (81.0, 297.0, 10.0, false, "Labor:"),
    (197.0, 297.0, 10.0, false, "$1,200.00"),
    (323.0, 297.0, 10.0, false, "$300.00"),
    (413.0, 297.0, 10.0, false, "$1,500.00"),
    (81.0, 249.0, 10.0, false, "Sub Total:"),
    (191.0, 249.0, 10.0, false, "$1,200.00"),
    (299.0, 249.0, 10.0, false, "$300.00"),
    (407.0, 249.0, 10.0, false, "$1,500.00"),
    (81.0, 210.0, 10.0, false, "Tax:"),
    (191.0, 210.0, 10.0, false, "$0.00"),
    (299.0, 210.0, 10.0, false, "$0.00"),
    (407.0, 210.0, 10.0, false, "$0.00"),
    (270.0, 172.0, 10.0, false, "Total Amount:"),
    (411.0, 172.0, 10.0, false, "$1,500.00"),
  ]);
  let mut last = page(&[
    (5.0, 661.0, 10.0, false, "Bill To: Skyline Charter LLC"),
    (448.0, 661.0, 10.0, false, "Work Order: 771234"),
    (49.0, 613.0, 10.0, false, "Labor"),
    (400.0, 498.0, 10.0, false, "Total:"),
    (533.0, 498.0, 10.0, false, "$412.80"),
  ]);
  last.page = 2;
  let r = extract_from_pages(&[cover, last], None);
  let f = &r.fields;
  assert_eq!(f.invoice_id.as_ref().unwrap().value, "2048811");
  assert_eq!(
    f.sub_total.as_ref().unwrap().value,
    1500.0,
    "the last column of the summary, not the first"
  );
  let total = f.invoice_total.as_ref().unwrap();
  assert_eq!(
    total.value, 1500.0,
    "the cover page's total, not the last job card's"
  );
  assert_eq!(total.span.as_ref().unwrap().page, 1);
  assert_eq!(
    f.customer_name.as_ref().unwrap().value,
    "Skyline Charter LLC",
    "Bill To from the last page when the cover has none"
  );
  assert_eq!(
    f.customer_name
      .as_ref()
      .unwrap()
      .span
      .as_ref()
      .unwrap()
      .page,
    2
  );
}

#[test]
fn a_spanish_quote_reads_through_the_spanish_rows() {
  use super::super::testing::page;
  // A Latin American estimate: the title row carries the number, the customer and the
  // aircraft sit under one-word labels, and the amounts are written `US$ 400.00`.
  let p = page(&[
    (470.0, 760.0, 11.0, true, "PRESUPUESTO: F-10001"),
    (640.0, 760.0, 9.0, false, "FECHA: 23/07/2014"),
    (640.0, 720.0, 9.0, false, "SIGLAS: N123AB"),
    (640.0, 706.0, 9.0, false, "CLIENTE: Skyline Charter"),
    (60.0, 600.0, 9.0, false, "SERIAL MOTOR: P-100200"),
    (60.0, 586.0, 9.0, false, "MOTOR TIPO: TPE-9000"),
    (60.0, 572.0, 9.0, false, "HORAS: 4.00"),
    (420.0, 300.0, 9.0, false, "Sub-Total ...."),
    (560.0, 300.0, 9.0, false, "US$"),
    (620.0, 300.0, 9.0, false, "400.00"),
    (420.0, 260.0, 9.0, false, "TOTAL PRESUPUESTO:"),
    (560.0, 260.0, 9.0, false, "US$"),
    (620.0, 260.0, 9.0, false, "400.00"),
  ]);
  let r = extract_from_pages(&[p], None);
  let f = &r.fields;
  assert_eq!(
    f.invoice_id.as_ref().unwrap().value,
    "F-10001",
    "{:?}",
    f.invoice_id
  );
  assert_eq!(f.invoice_date.as_ref().unwrap().value, "2014-07-23");
  assert_eq!(f.customer_name.as_ref().unwrap().value, "Skyline Charter");
  assert_eq!(f.aircraft[0].registration.as_ref().unwrap().value, "N123AB");
  assert_eq!(
    f.aircraft[0].engine_serial_number.as_ref().unwrap().value,
    "P-100200"
  );
  assert_eq!(f.sub_total.as_ref().unwrap().value, 400.0);
  assert_eq!(f.invoice_total.as_ref().unwrap().value, 400.0);
  assert_eq!(f.currency_code.as_deref(), Some("USD"));
  assert!(
    f.aircraft[0].serial_number.is_none(),
    "`Serial` inside `Serial Motor` is not the aircraft serial: {:?}",
    f.aircraft[0].serial_number
  );
}

fn purchase_order_page() -> PageLayout {
  use super::super::testing::page;
  let mut p = page(&[
    (50.0, 760.0, 14.0, true, "PURCHASE ORDER"),
    (380.0, 730.0, 10.0, false, "P.O. Number: PO-990011"),
    (380.0, 716.0, 10.0, false, "Date: 05/01/2024"),
    (50.0, 690.0, 10.0, false, "Ship To:"),
    (50.0, 676.0, 10.0, false, "Skyline Charter LLC"),
    (400.0, 300.0, 10.0, false, "Total"),
    (500.0, 300.0, 10.0, false, "$99.00"),
  ]);
  p.page = 2;
  p
}

#[test]
fn an_appended_purchase_order_page_is_not_the_invoice() {
  use super::super::testing::{acme_page, page};
  let alone = extract_from_pages(&[acme_page()], None);
  let with_po = extract_from_pages(&[acme_page(), purchase_order_page()], None);
  let f = &with_po.fields;
  assert_eq!(f.invoice_id.as_ref().unwrap().value, "A-10045");
  assert_eq!(f.invoice_date.as_ref().unwrap().value, "2024-03-14");
  assert_eq!(
    f.invoice_total.as_ref().unwrap().value,
    alone.fields.invoice_total.as_ref().unwrap().value,
    "the invoice's total, not the purchase order's"
  );
  assert_eq!(
    f.purchase_order.as_ref().unwrap().value,
    "PO-778812",
    "the invoice's own PO line outranks the appended order"
  );
  assert!(
    with_po
      .warnings
      .iter()
      .any(|w| w.contains("page 2 is a purchase order")),
    "{:?}",
    with_po.warnings
  );

  // Without a PO line on the invoice, the appended order supplies its number.
  let mut bare = page(&[
    (450.0, 760.0, 12.0, true, "INVOICE"),
    (380.0, 730.0, 10.0, false, "Invoice No: A-10046"),
    (380.0, 716.0, 10.0, false, "Invoice Date: 03/14/2024"),
    (400.0, 300.0, 10.0, false, "Total Due"),
    (500.0, 300.0, 10.0, false, "$50.00"),
  ]);
  bare.page = 1;
  let r = extract_from_pages(&[bare, purchase_order_page()], None);
  assert_eq!(r.fields.invoice_id.as_ref().unwrap().value, "A-10046");
  assert_eq!(r.fields.purchase_order.as_ref().unwrap().value, "PO-990011");
  assert_eq!(
    r.fields
      .purchase_order
      .as_ref()
      .unwrap()
      .span
      .as_ref()
      .unwrap()
      .page,
    2
  );
  assert_eq!(r.fields.invoice_total.as_ref().unwrap().value, 50.0);
}

#[test]
fn a_purchase_order_alone_is_read_as_it_stands_with_a_warning() {
  let r = extract_from_pages(&[purchase_order_page()], None);
  assert_eq!(r.fields.purchase_order.as_ref().unwrap().value, "PO-990011");
  assert_eq!(r.fields.invoice_total.as_ref().unwrap().value, 99.0);
  assert!(
    r.warnings
      .iter()
      .any(|w| w.contains("titled as a purchase order")),
    "{:?}",
    r.warnings
  );
}

#[test]
fn a_boxed_form_header_cell_is_not_a_page_title() {
  use super::super::testing::page;
  // A one-page invoice whose boxed header row has a `PURCHASE ORDER` cell in body-sized text.
  let p = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (50.0, 700.0, 10.0, false, "PURCHASE ORDER"),
    (200.0, 700.0, 10.0, false, "DATE"),
    (350.0, 700.0, 10.0, false, "TERMS"),
    (50.0, 686.0, 10.0, false, "PO-778812"),
    (200.0, 686.0, 10.0, false, "03/14/2024"),
    (350.0, 686.0, 10.0, false, "Net 30"),
    (380.0, 640.0, 10.0, false, "Invoice No: A-10045"),
    (400.0, 300.0, 10.0, false, "Total Due"),
    (500.0, 300.0, 10.0, false, "$50.00"),
  ]);
  let r = extract_from_pages(&[p], None);
  assert_eq!(r.fields.invoice_id.as_ref().unwrap().value, "A-10045");
  assert_eq!(r.fields.invoice_total.as_ref().unwrap().value, 50.0);
  assert!(
    !r.warnings.iter().any(|w| w.contains("purchase order")),
    "{:?}",
    r.warnings
  );
}

#[test]
fn the_header_fields_come_off_the_acme_page() {
  let r = extract_from_pages(&[acme_page()], None);
  let id = r.fields.invoice_id.expect("invoice id");
  assert_eq!(id.value, "A-10045");
  assert_eq!(id.span.unwrap().page, 1);
  assert!(id.confidence >= 0.8, "{}", id.confidence);
  assert_eq!(r.fields.invoice_date.unwrap().value, "2024-03-14");
  assert_eq!(r.fields.purchase_order.unwrap().value, "PO-778812");
  assert_eq!(r.fields.work_order.unwrap().value, "WO-5521");
  assert_eq!(
    r.fields.vendor_name.unwrap().value,
    "ACME AVIATION SERVICES"
  );
  assert_eq!(r.fields.customer_name.unwrap().value, "Skyline Charter LLC");
  assert_eq!(r.fields.aircraft.len(), 1);
  assert_eq!(
    r.fields.aircraft[0].registration.as_ref().unwrap().value,
    "N417SK"
  );
  assert_eq!(
    r.fields.aircraft[0].serial_number.as_ref().unwrap().value,
    "20311"
  );
  assert_eq!(r.currency_source, Some(CurrencySource::Unknown));
  assert!(!r.warnings.iter().any(|w| w.contains("not implemented")));
}

#[test]
fn a_document_is_as_sure_as_its_key_fields_and_surer_when_its_totals_reconcile() {
  use crate::invoice::types::MoneyField;
  let money = |confidence: f64| MoneyField {
    value: 1.0,
    text: "1.00".to_string(),
    confidence,
    span: None,
    currency_code: None,
    currency_symbol: None,
  };
  let fields = InvoiceFields {
    invoice_total: Some(money(0.8)),
    amount_due: Some(money(0.6)),
    // Not a key field: it does not count.
    sub_total: Some(money(0.1)),
    ..InvoiceFields::default()
  };
  assert!((document_confidence(&fields, false) - 0.7).abs() < 1e-12);
  assert!((document_confidence(&fields, true) - 0.8).abs() < 1e-12);
  // No key field read: nothing to be sure of, reconciled or not.
  assert_eq!(document_confidence(&InvoiceFields::default(), true), 0.0);
  // Never quite certain.
  let sure = InvoiceFields {
    invoice_total: Some(money(0.99)),
    ..InvoiceFields::default()
  };
  assert_eq!(document_confidence(&sure, true), 0.99);
}

/// A page whose only total is the one line given, under an invented letterhead.
fn page_with_total_line(line: &str) -> PageLayout {
  use super::super::testing::page;
  page(&[
    (50.0, 760.0, 14.0, true, "NORTHFIELD AVIONICS"),
    (380.0, 730.0, 10.0, false, "Invoice No: N-2207"),
    (50.0, 300.0, 10.0, false, line),
  ])
}

#[test]
fn a_total_followed_by_more_words_is_read_from_the_token_after_its_label() {
  for (line, value, text) in [
    ("Total: 48,250 payable by March 3, 2021", 48_250.0, "48,250"),
    (
      "Total: $48,250.00 payable by March 3, 2021",
      48_250.0,
      "$48,250.00",
    ),
    (
      "Total: 915.40 payable within thirty days of receipt",
      915.4,
      "915.40",
    ),
    (
      "Total: 48,250, payable by March 3, 2021",
      48_250.0,
      "48,250",
    ),
  ] {
    let r = extract_from_pages(&[page_with_total_line(line)], None);
    let total = r
      .fields
      .invoice_total
      .unwrap_or_else(|| panic!("no total from `{line}`"));
    assert_eq!(total.value, value, "{line}");
    assert_eq!(total.text, text, "{line}");
  }
}

#[test]
fn a_bare_count_after_a_total_label_is_still_not_a_total() {
  for line in [
    "Total: 12 hours worked on site this week",
    "Total: 3 engines inspected at the main base",
  ] {
    let r = extract_from_pages(&[page_with_total_line(line)], None);
    assert!(r.fields.invoice_total.is_none(), "{line}");
  }
}

#[test]
fn the_last_amount_of_a_long_row_still_outranks_the_one_after_the_label() {
  let r = extract_from_pages(
    &[page_with_total_line("Total 1,200.00 300.00 0.00 1,500.00")],
    None,
  );
  assert_eq!(r.fields.invoice_total.unwrap().value, 1_500.0);
}

#[test]
fn a_paragraph_under_a_totals_label_is_not_read_for_the_amount_it_opens_with() {
  use super::super::testing::page;
  let r = extract_from_pages(
    &[page(&[
      (50.0, 760.0, 14.0, true, "NORTHFIELD AVIONICS"),
      (380.0, 730.0, 10.0, false, "Invoice No: N-2207"),
      (50.0, 300.0, 10.0, false, "Total"),
      (400.0, 300.0, 10.0, false, "$1,280.00"),
      (
        50.0,
        286.0,
        10.0,
        false,
        "$500 is charged for each day a rented part comes back late, without notice",
      ),
    ])],
    None,
  );
  assert_eq!(r.fields.invoice_total.unwrap().value, 1_280.0);
}

#[test]
fn a_letter_spaced_amount_after_a_label_is_not_read_as_its_first_piece() {
  for line in ["Total: $8 1 5 . 3 0", "Total: €2 4 9 0 , 0 0"] {
    let r = extract_from_pages(&[page_with_total_line(line)], None);
    let read = r.fields.invoice_total.map(|total| total.value);
    assert!(read != Some(8.0) && read != Some(2.0), "{line}: {read:?}");
  }
}

/// A page with no totals label on it: a letterhead, an invoice number, and the lines given.
fn unlabeled_page(lines: &[(f64, f64, &str)]) -> PageLayout {
  use super::super::testing::{Run, page};
  let mut runs: Vec<Run<'_>> = vec![
    (50.0, 760.0, 14.0, true, "NORTHFIELD AVIONICS"),
    (380.0, 730.0, 10.0, false, "Invoice No: N-2207"),
  ];
  runs.extend(lines.iter().map(|&(x, y, text)| (x, y, 10.0, false, text)));
  page(&runs)
}

#[test]
fn with_no_label_the_largest_amount_stated_twice_is_a_last_resort_and_says_so() {
  let r = extract_from_pages(
    &[unlabeled_page(&[
      (50.0, 600.0, "Engine wash and borescope inspection"),
      (450.0, 600.0, "1,150.00"),
      (50.0, 586.0, "Shop supplies"),
      (450.0, 586.0, "86.40"),
      (450.0, 560.0, "1,236.40"),
      (50.0, 500.0, "Cover held on this airframe 4,410.00"),
      (
        50.0,
        300.0,
        "1,236.40 falls to the operator under the lease",
      ),
    ])],
    None,
  );
  let total = r.fields.invoice_total.expect("a last resort");
  assert_eq!(total.value, 1_236.4);
  assert_eq!(total.text, "1,236.40");
  // Three other amounts stand on the page beside it.
  assert_eq!(total.confidence, Contest::Several.confidence());
  assert!(total.confidence > CONFIDENCE_FLOOR);
  assert!(total.span.is_some());
  assert!(
    r.warnings.iter().any(|w| w.contains("last resort")),
    "{:?}",
    r.warnings
  );
}

#[test]
fn the_last_resort_ranks_a_currency_then_decimals_and_twice_before_once() {
  // A currency beside the amount and stated twice, before a larger one with decimals alone.
  let twice = extract_from_pages(
    &[unlabeled_page(&[
      (450.0, 600.0, "$75.20"),
      (450.0, 586.0, "640.00"),
      (50.0, 300.0, "$75.20"),
      (50.0, 286.0, "640.00"),
    ])],
    None,
  );
  assert_eq!(twice.fields.invoice_total.unwrap().value, 75.2);
  // Decimals stated twice, before a currency stated once.
  let once = extract_from_pages(
    &[unlabeled_page(&[
      (450.0, 600.0, "$900"),
      (450.0, 586.0, "640.00"),
      (50.0, 286.0, "640.00"),
    ])],
    None,
  );
  assert_eq!(once.fields.invoice_total.unwrap().value, 640.0);
  // Digits grouped in threes are the least of it, and still an amount.
  let grouped = extract_from_pages(
    &[unlabeled_page(&[
      (450.0, 600.0, "3,300"),
      (450.0, 586.0, "12,800"),
    ])],
    None,
  );
  assert_eq!(grouped.fields.invoice_total.unwrap().value, 12_800.0);
}

#[test]
fn the_last_resort_stands_aside_for_a_labeled_total_and_makes_nothing_of_counts() {
  let labeled = extract_from_pages(&[super::super::testing::acme_page()], None);
  assert_eq!(labeled.fields.invoice_total.unwrap().value, 13_321.5);
  assert!(!labeled.warnings.iter().any(|w| w.contains("last resort")));
  let counts = extract_from_pages(
    &[unlabeled_page(&[
      (50.0, 600.0, "Hours flown this month 46"),
      (50.0, 586.0, "Landings 112"),
      (50.0, 572.0, "0.00"),
      (50.0, 558.0, "$0.00"),
    ])],
    None,
  );
  assert!(
    counts.fields.invoice_total.is_none(),
    "{:?}",
    counts.fields.invoice_total
  );
}

#[test]
fn the_last_resort_is_surer_the_less_there_is_to_mistake_its_pick_for() {
  let sure = |amounts: &[&str]| {
    let lines: Vec<(f64, f64, &str)> = amounts
      .iter()
      .enumerate()
      .map(|(at, amount)| (450.0, 640.0 - 20.0 * at as f64, *amount))
      .collect();
    extract_from_pages(&[unlabeled_page(&lines)], None)
      .fields
      .invoice_total
      .expect("a last resort")
      .confidence
  };
  let alone_twice = sure(&["2,480.00", "2,480.00"]);
  let alone = sure(&["2,480.00"]);
  let few_twice = sure(&["2,480.00", "2,480.00", "310.00"]);
  let few = sure(&["2,480.00", "310.00", "96.25"]);
  let several = sure(&["2,480.00", "2,480.00", "310.00", "96.25", "41.10", "18.00"]);
  let many = sure(&[
    "2,480.00", "2,480.00", "310.00", "96.25", "41.10", "18.00", "7.75", "64.30", "120.00",
  ]);
  assert_eq!(alone_twice, Contest::AloneRepeated.confidence());
  assert_eq!(alone, Contest::Alone.confidence());
  assert_eq!(few_twice, Contest::FewRepeated.confidence());
  assert_eq!(few, Contest::Few.confidence());
  assert_eq!(several, Contest::Several.confidence());
  assert_eq!(many, Contest::Many.confidence());
  assert!(alone_twice > alone && alone >= few_twice && few_twice > few);
  assert!(few >= several && several > many && many > CONFIDENCE_FLOOR);
}

#[test]
fn a_reading_says_which_of_the_pages_given_its_header_fields_came_from() {
  let mut empty = acme_page();
  empty.words.clear();
  empty.lines.clear();
  assert_eq!(read_pages(&[acme_page()], None).header_page, Some(0));
  assert_eq!(
    read_pages(&[empty.clone(), acme_page()], None).header_page,
    Some(1),
    "a page with no words is passed over"
  );
  let mut invoice = acme_page();
  invoice.page = 3;
  assert_eq!(
    read_pages(&[purchase_order_page(), invoice], None).header_page,
    Some(1),
    "the page's place among those given, not its number, and not a purchase order before it"
  );
  assert_eq!(read_pages(&[empty], None).header_page, None);
}

#[test]
fn a_reading_says_whether_its_amounts_were_found_to_add_up() {
  // The subtotal and the tax of the page come to its total.
  let read = read_pages(&[acme_page()], None);
  assert!(read.reconciled);
  assert_eq!(
    read.result.confidence,
    document_confidence(&read.result.fields, true),
    "what a reader that changes a key field afterward asks again with"
  );
  let read = read_pages(&[page_with_total_line("Total: $50.00")], None);
  assert!(!read.reconciled, "a total alone adds up to nothing");
}

#[test]
fn the_day_an_invoice_says_it_was_submitted_on_is_its_date() {
  use super::super::testing::page;
  let submitted = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (50.0, 730.0, 10.0, false, "Submitted on 03/14/2031"),
    (380.0, 700.0, 10.0, false, "Due date"),
    (380.0, 686.0, 10.0, false, "04/14/2031"),
    // A table of work done, each line with a date of its own.
    (50.0, 640.0, 10.0, false, "Work"),
    (300.0, 640.0, 10.0, false, "Job Date"),
    (50.0, 626.0, 10.0, false, "Inspection"),
    (300.0, 626.0, 10.0, false, "02/20/2031"),
    (400.0, 300.0, 10.0, false, "Total"),
    (500.0, 300.0, 10.0, false, "$50.00"),
  ]);
  let r = extract_from_pages(&[submitted], None);
  assert_eq!(
    r.fields.invoice_date.as_ref().map(|d| d.value.as_str()),
    Some("2031-03-14"),
    "not the date of a line of work"
  );
  assert_eq!(
    r.fields.due_date.as_ref().map(|d| d.value.as_str()),
    Some("2031-04-14")
  );
}

#[test]
fn a_date_written_as_a_day_its_month_does_not_have_is_read_as_the_last_and_said_to_be() {
  use super::super::testing::page;
  let slip = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (380.0, 730.0, 10.0, false, "Invoice Date: 03/14/2031"),
    (380.0, 700.0, 10.0, false, "Due date"),
    (380.0, 686.0, 10.0, false, "4/31/2031"),
    (400.0, 300.0, 10.0, false, "Total"),
    (500.0, 300.0, 10.0, false, "$50.00"),
  ]);
  let r = extract_from_pages(&[slip], None);
  let due = r.fields.due_date.as_ref().expect("a due date");
  assert_eq!(due.value, "2031-04-30");
  assert_eq!(due.text, "4/31/2031");
  assert_eq!(due.confidence, 0.7);
  assert!(
    r.warnings.iter().any(|w| w
      == "the due date is written `4/31/2031`, a day its month does not have; it was read as the month's last day, 2031-04-30"),
    "{:?}",
    r.warnings
  );
  // A date written as a day there is, is as sure as it was, and nothing is said of it.
  let date = r.fields.invoice_date.as_ref().expect("an invoice date");
  assert_eq!(date.value, "2031-03-14");
  assert!(date.confidence > 0.9);
  assert_eq!(
    r.warnings
      .iter()
      .filter(|w| w.contains("does not have"))
      .count(),
    1
  );
}

#[test]
fn a_date_written_as_a_day_there_is_comes_before_one_read_as_its_month_s_last() {
  use super::super::testing::page;
  let both = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (380.0, 730.0, 10.0, false, "Due Date: 2/30/2031"),
    (50.0, 700.0, 10.0, false, "Due date"),
    (50.0, 686.0, 10.0, false, "03/31/2031"),
    (400.0, 300.0, 10.0, false, "Total"),
    (500.0, 300.0, 10.0, false, "$50.00"),
  ]);
  let r = extract_from_pages(&[both], None);
  let due = r.fields.due_date.as_ref().expect("a due date");
  assert_eq!(due.value, "2031-03-31");
  assert!(due.confidence > 0.9);
  assert!(
    !r.warnings.iter().any(|w| w.contains("does not have")),
    "{:?}",
    r.warnings
  );
}

#[test]
fn a_date_is_withheld_once_or_not_at_all_whichever_way_it_was_read() {
  use super::super::testing::page;
  let withheld = |r: &InvoiceResult| -> Vec<String> {
    r.warnings
      .iter()
      .filter(|w| w.contains("withheld"))
      .cloned()
      .collect()
  };
  // A date as written and one past its month's end, each recognized too faintly to report.
  let mut faint = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (380.0, 730.0, 10.0, false, "Due Date: 2/30/2031"),
    (50.0, 700.0, 10.0, false, "Due date"),
    (50.0, 686.0, 10.0, false, "03/31/2031"),
  ]);
  for word in &mut faint.words {
    word.confidence = Some(0.2);
  }
  let r = extract_from_pages(&[faint.clone()], None);
  assert_eq!(r.fields.due_date, None);
  assert_eq!(
    withheld(&r),
    ["1 field(s) withheld under the 0.3 confidence floor"],
    "one field, not one for each way of reading it"
  );

  // The one past its month's end recognized well: it is read, so nothing is withheld.
  for word in faint.words.iter_mut().filter(|w| w.text != "03/31/2031") {
    word.confidence = Some(1.0);
  }
  let r = extract_from_pages(&[faint], None);
  assert_eq!(
    r.fields.due_date.as_ref().map(|d| d.value.as_str()),
    Some("2031-02-28")
  );
  assert_eq!(withheld(&r), Vec::<String>::new());
}

#[test]
fn the_candidates_for_each_money_field_are_listed_when_asked_for() {
  let asked = InvoiceOptions {
    include_candidates: Some(true),
    ..InvoiceOptions::default()
  };
  let listed = |r: &InvoiceResult, field: &str| -> Option<String> {
    let opening = format!("candidates for {field}: ");
    r.warnings
      .iter()
      .find_map(|w| w.strip_prefix(&opening).map(str::to_string))
  };
  let r = extract_from_pages(&[acme_page()], Some(&asked));
  assert_eq!(listed(&r, "SubTotal").as_deref(), Some("$12,450.00 (0.94)"));
  assert_eq!(listed(&r, "Tax").as_deref(), Some("$871.50 (0.94)"));
  assert_eq!(
    listed(&r, "AmountDue").as_deref(),
    Some("$13,321.50 (0.99)"),
    "each as the page prints it, with how well its label and its place speak for it"
  );
  assert_eq!(
    listed(&r, "Total").as_deref(),
    Some("$13,321.50 (0.90)"),
    "the same amount, as the `Total` that opens `Total Amount Due` points at it"
  );

  // Every amount a label of the field points at, not only the one taken.
  let two = super::super::testing::page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (400.0, 300.0, 10.0, false, "Total: $50.00"),
    (400.0, 260.0, 10.0, false, "Total: $75.00"),
  ]);
  let r = extract_from_pages(&[two], Some(&asked));
  assert_eq!(
    listed(&r, "Total").as_deref(),
    Some("$50.00 (0.99) | $75.00 (0.99)")
  );
  assert_eq!(listed(&r, "Tax"), None, "a field with none is not listed");

  // Not asked for, nothing is listed.
  let r = extract_from_pages(&[acme_page()], None);
  assert!(!r.warnings.iter().any(|w| w.starts_with("candidates for")));
}

#[test]
fn freight_is_read_and_a_total_that_needs_it_is_the_total() {
  use super::super::testing::page;
  // One line of goods, whose amount stands under a column headed `Total Amt`, and a totals
  // block whose total is the subtotal and the freight together.
  let parts = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (380.0, 730.0, 10.0, false, "Invoice No: A-10045"),
    (
      40.0,
      480.0,
      10.0,
      false,
      "Item Description Shipped Unit Price",
    ),
    (480.0, 480.0, 10.0, false, "Total Amt"),
    (40.0, 440.0, 10.0, false, "1 Seal, main gear 1.00 $241.30"),
    (480.0, 440.0, 10.0, false, "$241.30"),
    (420.0, 162.0, 10.0, false, "SubTotal: $241.30"),
    (420.0, 151.0, 10.0, false, "Tax Total: $0.00"),
    (420.0, 122.0, 10.0, false, "Freight: $63.45"),
    (420.0, 107.0, 10.0, false, "Total: $304.75"),
  ]);
  let r = extract_from_pages(&[parts], None);
  let value = |field: &Option<MoneyField>| field.as_ref().map(|f| f.value);
  assert_eq!(value(&r.fields.invoice_total), Some(304.75));
  assert_eq!(value(&r.fields.sub_total), Some(241.30));
  assert_eq!(value(&r.fields.shipping_cost), Some(63.45));
  assert_eq!(
    r.fields.shipping_cost.as_ref().map(|f| f.text.as_str()),
    Some("$63.45")
  );
}

#[test]
fn a_total_that_says_what_it_is_the_total_of_is_not_the_invoice_s() {
  use super::super::testing::page;
  let value = |r: &InvoiceResult| r.fields.invoice_total.as_ref().map(|f| f.value);
  // A work order: what each kind of charge comes to, and what is owed in all.
  let order = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (50.0, 600.0, 10.0, false, "Total Balance Due $913.47"),
    (300.0, 300.0, 10.0, false, "Total Labor: $0.00"),
    (300.0, 286.0, 10.0, false, "Total Parts: $861.12"),
    (300.0, 272.0, 10.0, false, "Total Shipping: $52.35"),
  ]);
  assert_eq!(value(&extract_from_pages(&[order], None)), Some(913.47));

  // One job's total, lower on the page than the invoice's.
  let jobs = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (300.0, 400.0, 10.0, false, "Total Charges: $ 5,214.61"),
    (
      300.0,
      200.0,
      10.0,
      false,
      "Total For This Discrepancy: $ 291.15",
    ),
  ]);
  assert_eq!(value(&extract_from_pages(&[jobs], None)), Some(5214.61));

  // The same, with each amount set apart at the right of its line, a count that a line
  // opening with `Total` ends in, and the invoice's own total on the page after.
  let first = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (50.0, 560.0, 10.0, false, "Total Time: 8,215.4"),
    (400.0, 560.0, 10.0, false, "Cycles: 5,307"),
    (300.0, 400.0, 10.0, false, "Total For This Discrepancy:"),
    (520.0, 400.0, 10.0, false, "$ 180.00"),
    (300.0, 80.0, 10.0, false, "Total Labor - 4.25 Hours:"),
    (520.0, 80.0, 10.0, false, "$ 361.25"),
    (300.0, 54.0, 10.0, false, "SubTotal:"),
    (520.0, 54.0, 10.0, false, "$ 547.19"),
  ]);
  let mut second = page(&[
    (300.0, 675.0, 10.0, false, "Total Charges:"),
    (520.0, 675.0, 10.0, false, "$ 547.19"),
  ]);
  second.page = 2;
  assert_eq!(
    value(&extract_from_pages(&[first, second], None)),
    Some(547.19)
  );

  // A currency's code between the label and the amount is not a word of that kind.
  let coded = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (300.0, 400.0, 10.0, false, "Total: USD 90.00"),
    (300.0, 200.0, 10.0, false, "Total EUR 75.00"),
  ]);
  assert_eq!(value(&extract_from_pages(&[coded], None)), Some(75.0));
}

#[test]
fn a_total_with_its_amount_on_its_own_line_has_no_second_amount_on_the_line_below() {
  use super::super::testing::page;
  // The amount stands apart at the right of its label's line, and a remark under the label
  // ends in another amount.
  let remarked = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (120.0, 358.0, 10.0, false, "Subtotal:"),
    (400.0, 358.0, 10.0, false, "$14.35"),
    (120.0, 329.0, 10.0, false, "Total:"),
    (400.0, 329.0, 10.0, false, "$14.35"),
    (
      120.0,
      303.0,
      10.0,
      false,
      "Comments: order approved for $23.80",
    ),
  ]);
  let r = extract_from_pages(&[remarked], None);
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|f| f.value),
    Some(14.35)
  );

  // A label with nothing on its own line still takes the amount under it.
  let under = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (120.0, 329.0, 10.0, false, "Total"),
    (120.0, 303.0, 10.0, false, "$23.80"),
  ]);
  let r = extract_from_pages(&[under], None);
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|f| f.value),
    Some(23.80)
  );
}

#[test]
fn a_total_stated_again_in_another_currency_is_not_a_larger_total() {
  use super::super::testing::page;
  // Each line's currency stands in a column of its own, between the label and the amount.
  let twice = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (250.0, 434.0, 10.0, false, "NET TOTAL"),
    (380.0, 434.0, 10.0, false, "USD"),
    (480.0, 434.0, 10.0, false, "1,530.20"),
    (250.0, 415.0, 10.0, false, "GROSS TOTAL"),
    (380.0, 415.0, 10.0, false, "USD"),
    (480.0, 415.0, 10.0, false, "1,530.20"),
    (250.0, 391.0, 10.0, false, "TOTAL"),
    (380.0, 391.0, 10.0, false, "AED"),
    (480.0, 391.0, 10.0, false, "5,620.16"),
  ]);
  let r = extract_from_pages(&[twice], None);
  let total = r.fields.invoice_total.as_ref().expect("a total");
  assert_eq!(total.value, 1530.2);
  assert_eq!(total.currency_code.as_deref(), Some("USD"));

  // A label that names its currency gives it to the amount beside it.
  let labeled = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (250.0, 415.0, 10.0, false, "Total EUR"),
    (480.0, 415.0, 10.0, false, "75.00"),
  ]);
  let r = extract_from_pages(&[labeled], None);
  assert_eq!(
    r.fields
      .invoice_total
      .as_ref()
      .and_then(|f| f.currency_code.as_deref()),
    Some("EUR")
  );
}

#[test]
fn a_date_that_does_not_open_its_value_is_read_where_no_label_has_one_that_does() {
  use super::super::testing::page;
  let date = |r: &InvoiceResult| r.fields.invoice_date.as_ref().map(|d| d.value.clone());
  // The place the invoice was written in, then the day.
  let placed = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (380.0, 716.0, 10.0, false, "Date: Springfield, 25.06.2031"),
  ]);
  let r = extract_from_pages(&[placed], None);
  assert_eq!(date(&r).as_deref(), Some("2031-06-25"));
  let read = r.fields.invoice_date.as_ref().unwrap();
  assert_eq!(
    read.text, "25.06.2031",
    "the date's own words, not the place's"
  );

  // The number and the date under one label, the date last.
  let joined = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (
      380.0,
      716.0,
      10.0,
      false,
      "Invoice No. / Date: A-10045 / 14.03.2031",
    ),
  ]);
  let r = extract_from_pages(&[joined], None);
  assert_eq!(date(&r).as_deref(), Some("2031-03-14"));

  // A date that opens its value is taken before one that does not, whichever label is the
  // better: what a page gave before, it gives still.
  let both = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (
      380.0,
      730.0,
      10.0,
      false,
      "Invoice Date: as agreed on 02/01/2031",
    ),
    (380.0, 716.0, 10.0, false, "Date 03/04/2031"),
  ]);
  assert_eq!(
    date(&extract_from_pages(&[both], None)).as_deref(),
    Some("2031-03-04")
  );
}

fn number_on(lines: &[(f64, f64, &str)]) -> Option<String> {
  use super::super::testing::page;
  let mut runs = vec![(50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES")];
  runs.extend(lines.iter().map(|&(x, y, text)| (x, y, 10.0, false, text)));
  extract_from_pages(&[page(&runs)], None)
    .fields
    .invoice_id
    .map(|id| id.value)
}

#[test]
fn an_invoice_number_is_read_under_each_way_a_page_writes_its_label() {
  // The ordinal sign for the degree sign.
  assert_eq!(
    number_on(&[(380.0, 716.0, "INVOICE N\u{ba} : 530218-01")]).as_deref(),
    Some("530218-01")
  );
  assert_eq!(
    number_on(&[(380.0, 716.0, "Invoice N\u{b0} 530218-01")]).as_deref(),
    Some("530218-01")
  );
  // The title and then the number.
  assert_eq!(
    number_on(&[(380.0, 716.0, "TAX INVOICE AE31-00215")]).as_deref(),
    Some("AE31-00215")
  );
  // A credit note's.
  assert_eq!(
    number_on(&[(380.0, 716.0, "Cr. Note : CN-0042")]).as_deref(),
    Some("CN-0042")
  );
}

#[test]
fn a_number_in_two_words_is_one_number_when_capitals_open_it() {
  assert_eq!(
    number_on(&[(380.0, 716.0, "Invoice No: AC 40718")]).as_deref(),
    Some("AC 40718")
  );
  assert_eq!(
    number_on(&[(380.0, 716.0, "Invoice no. LTN 3090417 | Date: 14-May-31")]).as_deref(),
    Some("LTN 3090417")
  );
  // Not a word and a number, an amount, or a page.
  assert_eq!(number_on(&[(380.0, 716.0, "Invoice No: Page 12")]), None);
  assert_eq!(number_on(&[(380.0, 716.0, "Invoice No: USD 250.00")]), None);
  assert_eq!(
    number_on(&[(380.0, 716.0, "Invoice No: PENDING 2031")]),
    None
  );
}

#[test]
fn a_reference_or_a_bare_number_label_is_the_invoice_s_only_where_no_other_label_gives_one() {
  assert_eq!(
    number_on(&[(380.0, 716.0, "Reference Number: 41-2031-SC2045")]).as_deref(),
    Some("41-2031-SC2045")
  );
  assert_eq!(
    number_on(&[(380.0, 716.0, "No. : 4471902")]).as_deref(),
    Some("4471902")
  );
  assert_eq!(
    number_on(&[(380.0, 716.0, "N\u{ba} 0001-00000265")]).as_deref(),
    Some("0001-00000265")
  );
  // The invoice's own label is believed before either, wherever each stands.
  assert_eq!(
    number_on(&[
      (380.0, 730.0, "Reference Number: 41-2031-SC2045"),
      (380.0, 716.0, "No. : 4471902"),
      (380.0, 702.0, "Invoice No: A-10045"),
    ])
    .as_deref(),
    Some("A-10045")
  );
  // A bare label that does not open its line labels something else.
  assert_eq!(number_on(&[(380.0, 716.0, "Ph No. 555-0142-7700")]), None);
  assert_eq!(
    number_on(&[(380.0, 716.0, "Registered in England No. 7701552")]),
    None
  );
  assert_eq!(
    number_on(&[(50.0, 400.0, "NO. 2 PROPELLER - BLADE DRESSED")]),
    None
  );
}

#[test]
fn a_bare_number_label_gives_the_one_word_after_it() {
  use super::super::testing::page;
  // A colon that stands by itself is no part of the number's own text.
  let r = extract_from_pages(
    &[page(&[
      (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
      (380.0, 716.0, 10.0, false, "No. : 4471902"),
    ])],
    None,
  );
  let id = r.fields.invoice_id.as_ref().expect("a number");
  assert_eq!(id.text, "4471902");
  assert!((id.confidence - 0.80).abs() < 1e-9, "{}", id.confidence);
  // A word between the label and a number says what is numbered, and it is not the invoice.
  assert_eq!(number_on(&[(380.0, 716.0, "NO. ORDER 4500012")]), None);
  assert_eq!(number_on(&[(380.0, 716.0, "No. AB 10045")]), None);
}

#[test]
fn every_total_of_a_part_the_vocabulary_names_is_passed_over() {
  use super::super::testing::page;
  for label in [
    "Total Labor",
    "Total Labour",
    "Total Parts",
    "Total Material",
    "Total Materials",
    "Total Shipping",
    "Total Freight",
    "Total Misc",
    "Total Miscellaneous",
    "Total Outside Repair",
    "Total Outside Services",
    "Total Hours",
    "Total Hrs",
    "Total Time",
    "Total Cycles",
    "Total Landings",
    "Total For This",
    "Total This",
    "Labor Total",
    "Labour Total",
    "Parts Total",
    "Materials Total",
    "Total To Pay by Credit Card",
  ] {
    let part = format!("{label}: 40.00");
    let r = extract_from_pages(
      &[page(&[
        (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
        (300.0, 400.0, 10.0, false, "Invoice Total: 90.00"),
        (300.0, 200.0, 10.0, false, part.as_str()),
      ])],
      None,
    );
    assert_eq!(
      r.fields.invoice_total.as_ref().map(|f| f.value),
      Some(90.0),
      "{label}"
    );
  }
}

#[test]
fn a_label_with_its_amount_below_keeps_it_whatever_another_label_has_on_its_line() {
  use super::super::testing::page;
  // The total in a box at the head of the page, and a totals block left blank at its foot.
  let boxed = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (450.0, 700.0, 10.0, false, "Invoice Total"),
    (450.0, 686.0, 10.0, false, "$120.00"),
    (300.0, 200.0, 10.0, false, "Total: $0.00"),
  ]);
  let r = extract_from_pages(&[boxed], None);
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|f| f.value),
    Some(120.0)
  );
}

#[test]
fn an_amount_takes_the_currency_that_follows_it_or_that_its_label_names() {
  use super::super::testing::page;
  let currency = |r: &InvoiceResult| {
    r.fields
      .invoice_total
      .as_ref()
      .and_then(|f| f.currency_code.clone())
  };
  // The page is in dollars by what else it says; its total is in what stands beside it.
  let after = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (50.0, 600.0, 10.0, false, "Labor at USD 95.00 an hour"),
    (50.0, 586.0, 10.0, false, "Parts at cost, USD 40.00"),
    (250.0, 415.0, 10.0, false, "TOTAL"),
    (380.0, 415.0, 10.0, false, "5,620.16"),
    (480.0, 415.0, 10.0, false, "AED"),
  ]);
  let r = extract_from_pages(&[after], None);
  assert_eq!(r.fields.currency_code.as_deref(), Some("USD"));
  assert_eq!(currency(&r).as_deref(), Some("AED"));

  let named = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (50.0, 600.0, 10.0, false, "Labor at USD 95.00 an hour"),
    (50.0, 586.0, 10.0, false, "Parts at cost, USD 40.00"),
    // The label heads its amount, so no code stands beside the amount on its own line.
    (450.0, 415.0, 10.0, false, "Total EUR"),
    (450.0, 401.0, 10.0, false, "75.00"),
  ]);
  let r = extract_from_pages(&[named], None);
  assert_eq!(r.fields.currency_code.as_deref(), Some("USD"));
  assert_eq!(currency(&r).as_deref(), Some("EUR"));
}

#[test]
fn freight_is_read_from_the_last_of_the_cells_to_its_label_s_right() {
  use super::super::testing::page;
  let carried = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (300.0, 162.0, 10.0, false, "Subtotal"),
    (480.0, 162.0, 10.0, false, "$100.00"),
    (300.0, 148.0, 10.0, false, "Freight"),
    (380.0, 148.0, 10.0, false, "By road"),
    (480.0, 148.0, 10.0, false, "$20.00"),
    (300.0, 134.0, 10.0, false, "Total"),
    (480.0, 134.0, 10.0, false, "$120.00"),
  ]);
  let read = read_pages(&[carried], None);
  assert_eq!(
    read.result.fields.shipping_cost.as_ref().map(|f| f.value),
    Some(20.0)
  );
  assert!(
    read.reconciled,
    "the subtotal and the freight come to the total"
  );
}

#[test]
fn a_field_read_by_a_later_reading_is_not_also_counted_as_withheld() {
  use super::super::testing::page;
  let withheld = |r: &InvoiceResult| -> Vec<String> {
    r.warnings
      .iter()
      .filter(|w| w.contains("withheld"))
      .cloned()
      .collect()
  };
  // A date that opens its value, recognized too faintly to report, and one further along
  // in its value that is clear.
  let mut dated = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (380.0, 730.0, 10.0, false, "Date: Springfield, 25.06.2031"),
    (50.0, 700.0, 10.0, false, "Invoice date"),
    (50.0, 686.0, 10.0, false, "03/04/2031"),
  ]);
  for word in dated.words.iter_mut().filter(|w| w.text == "03/04/2031") {
    word.confidence = Some(0.2);
  }
  let r = extract_from_pages(&[dated], None);
  assert_eq!(
    r.fields.invoice_date.as_ref().map(|d| d.value.as_str()),
    Some("2031-06-25")
  );
  assert_eq!(withheld(&r), Vec::<String>::new());

  // A number in one word, faint, and one in two words that is clear.
  let mut numbered = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (380.0, 716.0, 10.0, false, "Invoice No: A-10045"),
    (380.0, 702.0, 10.0, false, "Invoice No: AC 40718"),
  ]);
  for word in numbered.words.iter_mut().filter(|w| w.y0 == 716.0) {
    word.confidence = Some(0.2);
  }
  let r = extract_from_pages(&[numbered.clone()], None);
  assert_eq!(
    r.fields.invoice_id.as_ref().map(|id| id.value.as_str()),
    Some("AC 40718")
  );
  assert_eq!(withheld(&r), Vec::<String>::new());

  // Every number faint: it is withheld once, not once for each way of reading it.
  for word in &mut numbered.words {
    word.confidence = Some(0.2);
  }
  let r = extract_from_pages(&[numbered], None);
  assert_eq!(r.fields.invoice_id, None);
  assert_eq!(
    withheld(&r),
    ["1 field(s) withheld under the 0.3 confidence floor"]
  );
}

#[test]
fn a_number_after_a_shipping_label_that_is_not_written_as_money_is_not_the_freight() {
  use super::super::testing::page;
  let freight = |lines: &[(f64, &str)]| {
    let mut runs = vec![
      (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
      (380.0, 300.0, 10.0, false, "Total: $370.50"),
    ];
    runs.extend(lines.iter().map(|&(y, text)| (50.0, y, 10.0, false, text)));
    extract_from_pages(&[page(&runs)], None)
      .fields
      .shipping_cost
      .map(|f| f.value)
  };
  // A waybill's number, and an account's, after a label of shipping.
  assert_eq!(freight(&[(600.0, "Shipping: 884022190755")]), None);
  assert_eq!(freight(&[(600.0, "Shipping Acct 60418")]), None);
  // The freight, written to the cent, with the waybill on the line above it.
  assert_eq!(
    freight(&[
      (600.0, "Shipping: 884022190755"),
      (586.0, "Freight: $25.00")
    ]),
    Some(25.0)
  );
  assert_eq!(freight(&[(600.0, "Freight: 25.00")]), Some(25.0));
}

#[test]
fn an_amount_a_page_draws_twice_over_is_that_amount_once() {
  use super::super::testing::page;
  // Bold made by drawing every word twice: the label twice, and the amount twice.
  let twice = page(&[
    (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
    (300.0, 365.0, 10.0, false, "FREIGHT FREIGHT 68.35 68.35"),
    (300.0, 340.0, 10.0, false, "TOTAL TOTAL 517.65 517.65"),
  ]);
  let r = extract_from_pages(&[twice], None);
  assert_eq!(
    r.fields.shipping_cost.as_ref().map(|f| f.value),
    Some(68.35)
  );
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|f| f.value),
    Some(517.65)
  );
  assert_eq!(
    r.fields.invoice_total.as_ref().map(|f| f.text.as_str()),
    Some("517.65")
  );
}

#[test]
fn a_summary_between_the_first_page_and_the_last_gives_the_total_its_parts_come_to() {
  use super::super::testing::page;
  let numbered = |number: u32, lines: &[(f64, &str)]| {
    let runs: Vec<(f64, f64, f64, bool, &str)> = lines
      .iter()
      .map(|&(y, text)| (300.0, y, 10.0, false, text))
      .collect();
    let mut made = page(&runs);
    made.page = number;
    made
  };
  let cover = || {
    page(&[
      (50.0, 760.0, 14.0, true, "INVOICE 2048811"),
      (330.0, 700.0, 10.0, false, "Invoice Date: 11/06/2026"),
    ])
  };
  let total = |pages: &[PageLayout]| {
    let r = extract_from_pages(pages, None);
    let total = r.fields.invoice_total.expect("a total");
    (total.value, total.span.expect("where it is").page)
  };
  // The last page closes on the total of its freight. The page before it states that amount
  // among the parts it sums, and what they come to.
  let closing = numbered(
    3,
    &[
      (640.0, "Seal, main gear 1 1,205.00"),
      (626.0, "Freight Total: 43.00"),
    ],
  );
  let pages = [
    cover(),
    numbered(
      2,
      &[
        (640.0, "Labor Total: 1,205.00"),
        (626.0, "Freight Total: 43.00"),
        (600.0, "Subtotal: 1,248.00"),
        (586.0, "Tax: 106.08"),
        (572.0, "Total: 1,354.08"),
      ],
    ),
    closing.clone(),
  ];
  assert_eq!(total(&pages), (1354.08, 2));
  let r = extract_from_pages(&pages, None);
  assert_eq!(r.fields.sub_total.as_ref().map(|s| s.value), Some(1248.0));
  assert_eq!(r.fields.total_tax.as_ref().map(|t| t.value), Some(106.08));
  // The sheets of a workbook are read by their labels alone, and a sheet between the first
  // and the last is not asked: it is as likely another document.
  let sheets = read_pages_by_labels(&pages, None).settled();
  assert_eq!(
    sheets.fields.invoice_total.as_ref().map(|t| t.value),
    Some(43.0)
  );

  // A page between that adds up to more and does not state what the last page gave is a
  // part of the invoice with a sum of its own: what the last page gave stands.
  let pages = [
    cover(),
    numbered(
      2,
      &[
        (600.0, "Subtotal: 1,248.00"),
        (586.0, "Tax: 106.08"),
        (572.0, "Total: 1,354.08"),
      ],
    ),
    closing,
  ];
  assert_eq!(total(&pages), (43.0, 3));

  // One that states it and adds up to less is no summary of it either.
  let pages = [
    cover(),
    numbered(
      2,
      &[
        (626.0, "Freight Total: 2,000.00"),
        (600.0, "Subtotal: 1,248.00"),
        (586.0, "Tax: 106.08"),
        (572.0, "Total: 1,354.08"),
      ],
    ),
    numbered(3, &[(626.0, "Freight Total: 2,000.00")]),
  ];
  assert_eq!(total(&pages), (2000.0, 3));

  // Nor is one that states it under a larger total that nothing on the page adds up to.
  let pages = [
    cover(),
    numbered(
      2,
      &[(626.0, "Freight Total: 43.00"), (572.0, "Total: 1,354.08")],
    ),
    numbered(3, &[(626.0, "Freight Total: 43.00")]),
  ];
  assert_eq!(total(&pages), (43.0, 3));

  // Where the first and the last page state amounts that agree, no page between is asked.
  let pages = [
    cover(),
    numbered(
      2,
      &[
        (626.0, "Freight Total: 54.00"),
        (600.0, "Subtotal: 1,248.00"),
        (586.0, "Tax: 106.08"),
        (572.0, "Total: 1,354.08"),
      ],
    ),
    numbered(3, &[(626.0, "Subtotal: 54.00"), (598.0, "Total: 54.00")]),
  ];
  assert_eq!(total(&pages), (54.0, 3));
}

#[test]
fn a_number_after_a_tax_label_that_is_not_written_as_money_is_not_the_tax() {
  use super::super::testing::page;
  let tax = |lines: &[(f64, &str)]| {
    let mut runs = vec![
      (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
      (380.0, 300.0, 10.0, false, "Total: $370.50"),
    ];
    runs.extend(lines.iter().map(|&(y, text)| (50.0, y, 10.0, false, text)));
    extract_from_pages(&[page(&runs)], None)
      .fields
      .total_tax
      .map(|f| f.value)
  };
  // The number the seller is taxed under, and a rate, after a label of tax.
  assert_eq!(tax(&[(600.0, "Tax ID: 774120355")]), None);
  assert_eq!(tax(&[(600.0, "Sales Tax 8")]), None);
  // The tax, written to the cent, with that number on the line above it.
  assert_eq!(
    tax(&[(600.0, "Tax ID: 774120355"), (586.0, "Sales Tax: 27.44")]),
    Some(27.44)
  );
}

#[test]
fn what_remains_to_be_paid_is_the_amount_due() {
  use super::super::testing::page;
  let r = extract_from_pages(
    &[page(&[
      (50.0, 760.0, 14.0, true, "ACME AVIATION SERVICES"),
      (300.0, 400.0, 10.0, false, "Total Charges: $412.50"),
      (300.0, 386.0, 10.0, false, "Amount Remaining: $412.50"),
    ])],
    None,
  );
  assert_eq!(
    r.fields.amount_due.as_ref().map(|due| due.value),
    Some(412.5)
  );
}
