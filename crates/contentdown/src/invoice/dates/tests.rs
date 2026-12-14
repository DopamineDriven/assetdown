use super::*;

fn iso(text: &str, order: Order) -> Option<(String, bool)> {
  parse_date(text, order)
}

#[test]
fn every_shape_the_corpus_prints() {
  assert_eq!(
    iso("January 25, 2016", Order::Mdy),
    Some(("2016-01-25".into(), true))
  );
  assert_eq!(
    iso("06/23/2018", Order::Mdy),
    Some(("2018-06-23".into(), true))
  );
  assert_eq!(
    iso("31.08.2015", Order::Mdy),
    Some(("2015-08-31".into(), true)),
    "a day over 12 overrides the order"
  );
  assert_eq!(
    iso("03/04/2024", Order::Mdy),
    Some(("2024-03-04".into(), false))
  );
  assert_eq!(
    iso("03/04/2024", Order::Dmy),
    Some(("2024-04-03".into(), false))
  );
  assert_eq!(
    iso("2022-09-15", Order::Dmy),
    Some(("2022-09-15".into(), true))
  );
  assert_eq!(
    iso("27MAR2026", Order::Mdy),
    Some(("2026-03-27".into(), true))
  );
  assert_eq!(
    iso("01-Nov-26", Order::Mdy),
    Some(("2026-11-01".into(), true))
  );
  assert_eq!(
    iso("1 Nov 2026", Order::Mdy),
    Some(("2026-11-01".into(), true))
  );
  assert_eq!(
    iso("November 1st, 2026", Order::Mdy),
    Some(("2026-11-01".into(), true))
  );
  assert_eq!(
    iso("2026/11/01", Order::Mdy),
    Some(("2026-11-01".into(), true))
  );
  assert_eq!(iso("Net 30", Order::Mdy), None);
  assert_eq!(iso("13/13/2024", Order::Mdy), None);
  assert_eq!(iso("12345", Order::Mdy), None);
}

#[test]
fn the_order_is_inferred_from_unambiguous_dates() {
  assert_eq!(
    infer_order(&["03/04/2024", "31/08/2015"], Order::Mdy),
    Order::Dmy
  );
  assert_eq!(infer_order(&["03/04/2024"], Order::Mdy), Order::Mdy);
  assert_eq!(infer_order(&["06/23/2018"], Order::Dmy), Order::Mdy);
}

#[test]
fn a_day_its_month_does_not_have_is_not_a_date() {
  assert_eq!(
    iso("4/30/2011", Order::Mdy),
    Some(("2011-04-30".into(), true))
  );
  assert_eq!(iso("4/31/2011", Order::Mdy), None);
  assert_eq!(iso("31/04/2011", Order::Dmy), None);
  assert_eq!(iso("31 April 2011", Order::Mdy), None);
  assert_eq!(iso("31APR2011", Order::Mdy), None);
  // February has a twenty-ninth day in a leap year, and 1900 was not one.
  assert_eq!(
    iso("02/29/2024", Order::Mdy),
    Some(("2024-02-29".into(), true))
  );
  assert_eq!(iso("02/29/2023", Order::Mdy), None);
  assert_eq!(
    iso("29FEB2000", Order::Mdy),
    Some(("2000-02-29".into(), true))
  );
  assert_eq!(iso("29FEB1900", Order::Mdy), None);
}

fn last(text: &str) -> Option<String> {
  past_month_end(text, Order::Mdy).map(|(date, _)| date)
}

#[test]
fn a_day_past_the_end_of_its_month_is_no_date_until_it_is_asked_for_as_the_month_s_last() {
  // As written it is no day at all.
  assert_eq!(iso("4/31/2031", Order::Mdy), None);
  assert_eq!(last("4/31/2031").as_deref(), Some("2031-04-30"));
  assert_eq!(last("6/31/2031").as_deref(), Some("2031-06-30"));
  // Whichever way round, and however it is written.
  assert_eq!(last("31/4/2031").as_deref(), Some("2031-04-30"));
  assert_eq!(last("2031-09-31").as_deref(), Some("2031-09-30"));
  assert_eq!(last("31-Apr-31").as_deref(), Some("2031-04-30"));
  assert_eq!(last("31NOV2031").as_deref(), Some("2031-11-30"));
  assert_eq!(last("November 31, 2031").as_deref(), Some("2031-11-30"));
  assert_eq!(last("31 November 2031").as_deref(), Some("2031-11-30"));
}

#[test]
fn february_ends_on_its_twenty_eighth_or_in_a_leap_year_its_twenty_ninth() {
  for day in ["29", "30", "31"] {
    assert_eq!(
      last(&format!("2/{day}/2031")).as_deref(),
      Some("2031-02-28"),
      "{day} February of a year that is not a leap year"
    );
  }
  for day in ["30", "31"] {
    assert_eq!(
      last(&format!("2/{day}/2032")).as_deref(),
      Some("2032-02-29"),
      "{day} February of a leap year"
    );
  }
  assert_eq!(
    iso("2/29/2032", Order::Mdy),
    Some(("2032-02-29".into(), true)),
    "the twenty-ninth of a leap year is a day as written"
  );
  assert_eq!(last("2/29/2032"), None);
  assert_eq!(
    last("February 30, 2100"),
    None,
    "a year no date is read from"
  );
}

#[test]
fn only_a_day_a_month_could_be_thought_to_have_is_taken_for_its_last() {
  assert_eq!(
    last("4/30/2031"),
    None,
    "a day as written is not past the end"
  );
  assert_eq!(last("4/32/2031"), None, "no month has a thirty-second");
  assert_eq!(last("13/31/2031"), None, "no thirteenth month");
  assert_eq!(last("31/31/2031"), None);
  assert_eq!(last("0/31/2031"), None);
  assert_eq!(last("A-10045"), None);
  assert_eq!(last(""), None);
}

#[test]
fn a_month_by_name_between_dots_or_strokes_a_timestamp_and_a_weekday_before_the_date() {
  let date = |text: &str| iso(text, Order::Mdy).map(|(date, _)| date);
  // The month by name, set off by whatever sets off the numbers.
  assert_eq!(date("05.Sep.2031").as_deref(), Some("2031-09-05"));
  assert_eq!(date("05/Sep/2031").as_deref(), Some("2031-09-05"));
  assert_eq!(date("5.September.31").as_deref(), Some("2031-09-05"));
  // A moment: the day it falls on, as the text gives it, whatever zone it names.
  assert_eq!(date("2031-09-05T10:00:00").as_deref(), Some("2031-09-05"));
  assert_eq!(
    date("2031-09-05T23:59:59.123Z").as_deref(),
    Some("2031-09-05")
  );
  assert_eq!(
    date("2031-09-05T10:00:00+02:00").as_deref(),
    Some("2031-09-05")
  );
  // The day of the week said first.
  assert_eq!(
    date("Friday 05 September 2031").as_deref(),
    Some("2031-09-05")
  );
  assert_eq!(date("Fri, 5 Sep 2031").as_deref(), Some("2031-09-05"));
  assert_eq!(
    date("Friday, September 5, 2031").as_deref(),
    Some("2031-09-05")
  );
  assert_eq!(date("Fri 05/09/2031").as_deref(), Some("2031-05-09"));

  // What only looks like one of these.
  assert_eq!(date("05.Sip.2031"), None, "no such month");
  assert_eq!(date("2031-09-05Tuesday"), None);
  assert_eq!(date("2031-13-05T10:00:00"), None, "no such month");
  assert_eq!(date("Friday"), None);
  assert_eq!(date("Friday the fifth"), None);
  assert_eq!(date("Sunday best 2031"), None);
  assert_eq!(
    date("T 05/09/2031"),
    None,
    "a letter is not a day of the week"
  );
}
