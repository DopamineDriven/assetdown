use super::super::amounts::Separator;
use super::super::dates::Order;
use super::super::segments::label_hits;
use super::super::testing::{page, segments_at};
use super::*;
use crate::invoice::types::{CurrencySource, InvoiceOptions};

fn infer_of(segs: &[Segment], opts: Option<&InvoiceOptions>) -> Priors {
  infer(segs, &label_hits(segs), opts)
}

#[test]
fn currency_comes_from_the_page_then_the_option_then_nothing() {
  let usd = segments_at(&page(&[(
    400.0,
    700.0,
    10.0,
    false,
    "Sub Total USD $50.00",
  )]));
  let p = infer_of(&usd, None);
  assert_eq!(p.currency.as_deref(), Some("USD"));
  assert_eq!(p.currency_source, CurrencySource::Page);

  let glyph = segments_at(&page(&[(400.0, 700.0, 10.0, false, "Total $93.50")]));
  let p = infer_of(&glyph, None);
  assert_eq!(p.currency, None);
  assert_eq!(p.currency_source, CurrencySource::Unknown);
  let opts = InvoiceOptions {
    currency: Some("USD".into()),
    ..Default::default()
  };
  let p = infer_of(&glyph, Some(&opts));
  assert_eq!(p.currency.as_deref(), Some("USD"));
  assert_eq!(p.currency_source, CurrencySource::Option);

  let euro = segments_at(&page(&[(
    400.0,
    700.0,
    10.0,
    false,
    "Gesamtbetrag 1.234,56 €",
  )]));
  let p = infer_of(&euro, None);
  assert_eq!(p.currency.as_deref(), Some("EUR"));
  assert_eq!(p.currency_source, CurrencySource::Page);
}

#[test]
fn separator_and_order_come_from_unambiguous_tokens() {
  let es = segments_at(&page(&[
    (400.0, 700.0, 10.0, false, "FECHA: 08/07/2014"),
    (400.0, 686.0, 10.0, false, "CLIENTE: Skyline Charter"),
    (400.0, 300.0, 10.0, false, "TOTAL: 400.00"),
  ]));
  let p = infer(&es, &label_hits(&es), None);
  assert_eq!(
    p.order,
    Order::Dmy,
    "Spanish labels read an ambiguous date day-first"
  );
  let shared = segments_at(&page(&[
    (400.0, 700.0, 10.0, false, "FECHA: 08/07/2014"),
    (400.0, 686.0, 10.0, false, "CLIENTE: Skyline Charter"),
    (400.0, 400.0, 10.0, false, "TOTAL MANO DE OBRA 400.00"),
    (400.0, 386.0, 10.0, false, "TOTAL HORAS 0.00"),
    (400.0, 372.0, 10.0, false, "TOTAL OTROS 0.00"),
    (400.0, 358.0, 10.0, false, "TOTAL 400.00"),
  ]));
  assert_eq!(
    infer(&shared, &label_hits(&shared), None).order,
    Order::Dmy,
    "`Total` is the same word in several languages and does not vote"
  );
  let en = segments_at(&page(&[
    (400.0, 700.0, 10.0, false, "Date: 08/07/2014"),
    (400.0, 686.0, 10.0, false, "Bill To: Skyline Charter"),
  ]));
  assert_eq!(infer(&en, &label_hits(&en), None).order, Order::Mdy);
  let de = segments_at(&page(&[
    (400.0, 700.0, 10.0, false, "Zwischensumme 1.234,56"),
    (400.0, 686.0, 10.0, false, "MwSt. 234,57"),
    (400.0, 672.0, 10.0, false, "Datum: 31.08.2015"),
  ]));
  let p = infer_of(&de, None);
  assert_eq!(p.separator, Separator::Comma);
  assert_eq!(p.order, Order::Dmy);
  let us = segments_at(&page(&[(
    400.0,
    700.0,
    10.0,
    false,
    "Date: 06/23/2018 Total $93.50",
  )]));
  let p = infer_of(&us, None);
  assert_eq!(p.separator, Separator::Point);
  assert_eq!(p.order, Order::Mdy);
}

#[test]
fn a_code_in_a_column_of_its_own_beside_an_amount_is_the_pages_currency() {
  // A currency column and an amount column: the code and the amount stand apart on the line.
  let columns = segments_at(&page(&[
    (60.0, 700.0, 10.0, false, "Wheel bearing overhaul"),
    (380.0, 700.0, 10.0, false, "GBP"),
    (480.0, 700.0, 10.0, false, "912.40"),
  ]));
  let p = infer_of(&columns, None);
  assert_eq!(p.currency.as_deref(), Some("GBP"));
  assert_eq!(p.currency_source, CurrencySource::Page);

  // The same kind of letters with no amount on their line are a word, not a currency.
  let word = segments_at(&page(&[
    (60.0, 700.0, 10.0, false, "ALL"),
    (60.0, 680.0, 10.0, false, "Wheel bearing overhaul"),
    (480.0, 660.0, 10.0, false, "912.40"),
  ]));
  assert_eq!(infer_of(&word, None).currency, None);
}

#[test]
fn letters_that_spell_a_code_are_a_currency_only_right_beside_an_amount_written_as_money() {
  // An abbreviation in a column of its own, with a description between it and the amount.
  let apart = segments_at(&page(&[
    (60.0, 700.0, 10.0, false, "SVC"),
    (140.0, 700.0, 10.0, false, "Engine wash"),
    (480.0, 700.0, 10.0, false, "1,200.00"),
  ]));
  assert_eq!(infer_of(&apart, None).currency, None);

  // Right beside a count, which is not written as money.
  let count = segments_at(&page(&[
    (60.0, 700.0, 10.0, false, "CUP"),
    (140.0, 700.0, 10.0, false, "4"),
    (480.0, 700.0, 10.0, false, "1,200.00"),
  ]));
  assert_eq!(infer_of(&count, None).currency, None);
}

#[test]
fn a_code_in_a_column_of_its_own_gives_way_to_one_the_page_states_outright() {
  let both = segments_at(&page(&[
    (60.0, 700.0, 10.0, false, "CAD"),
    (140.0, 700.0, 10.0, false, "64.00"),
    (60.0, 300.0, 10.0, false, "Total EUR 300.00"),
  ]));
  let p = infer_of(&both, None);
  assert_eq!(p.currency.as_deref(), Some("EUR"));
}

#[test]
fn a_page_that_says_what_it_is_payable_in_is_in_that_currency_where_nothing_else_says() {
  let currency = |lines: &[&str]| {
    let runs: Vec<_> = lines
      .iter()
      .enumerate()
      .map(|(n, text)| (60.0, 700.0 - 40.0 * n as f64, 10.0, false, *text))
      .collect();
    infer_of(&segments_at(&page(&runs)), None).currency
  };
  // A dollar sign is any dollar; the page says which.
  assert_eq!(
    currency(&["Total: $870.35", "Payable in USD"]).as_deref(),
    Some("USD")
  );
  assert_eq!(
    currency(&["Total: 870.35", "All amounts are in EUR."]).as_deref(),
    Some("EUR")
  );
  assert_eq!(
    currency(&["Total: 870.35", "Prices quoted in GBP"]).as_deref(),
    Some("GBP")
  );
  assert_eq!(
    currency(&["Total: 990,71", "Pagadero en MXN"]).as_deref(),
    Some("MXN")
  );
  // Each word of paying or of prices the reader knows.
  for word in [
    "payable", "payment", "payments", "pay", "remit", "amount", "amounts", "price", "prices",
    "priced", "invoiced", "billed", "charges", "pagadero", "pagar", "precios", "payer", "prix",
    "zahlbar", "preise",
  ] {
    let line = format!("{word} in CHF");
    assert_eq!(
      currency(&["Total: 870.35", line.as_str()]).as_deref(),
      Some("CHF"),
      "{word}"
    );
  }
  // Letters that spell a code after `in`, on a line that says nothing of paying or prices.
  assert_eq!(currency(&["Total: 870.35", "PACKED IN ALL CASES"]), None);
  assert_eq!(
    currency(&["Total: 870.35", "Payable to USD Holdings"]),
    None
  );
  // What the amounts themselves are written in comes first.
  assert_eq!(
    currency(&["Total EUR 300.00", "Payable in USD"]).as_deref(),
    Some("EUR")
  );
  assert_eq!(
    currency(&["Payable in USD", "Total 300.00 \u{20ac}"]).as_deref(),
    Some("EUR")
  );
}
