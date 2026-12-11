use super::*;

fn label(field: HeaderField, weight: usize) -> Option<HeaderLabel> {
  Some(HeaderLabel { field, weight })
}

#[test]
fn a_text_that_is_wholly_a_label_names_its_field_and_a_longer_label_says_more() {
  assert_eq!(
    header_label("Invoice Date:"),
    label(HeaderField::InvoiceDate, 11)
  );
  assert_eq!(header_label("Date"), label(HeaderField::InvoiceDate, 4));
  assert_eq!(header_label("DATE:"), label(HeaderField::InvoiceDate, 4));
  assert_eq!(
    header_label("Invoice No."),
    label(HeaderField::InvoiceId, 9)
  );
  assert_eq!(
    header_label("Invoice No:"),
    label(HeaderField::InvoiceId, 9)
  );
  assert_eq!(header_label("INVOICE #"), label(HeaderField::InvoiceId, 8));
  assert_eq!(header_label("Invoice#"), label(HeaderField::InvoiceId, 8));
}

#[test]
fn a_label_with_its_value_a_title_and_another_field_s_label_are_no_header_label() {
  assert_eq!(
    header_label("Invoice No: A-10045"),
    None,
    "the value is in it"
  );
  assert_eq!(header_label("Invoice"), None, "a title heads the page");
  assert_eq!(header_label("Due Date"), None, "another field's label");
  assert_eq!(
    header_label("Ship Date"),
    None,
    "a label of nothing read here"
  );
  assert_eq!(header_label("Event Date"), None, "a date of something else");
  assert_eq!(
    header_label("PO #:"),
    None,
    "the order's number, not the invoice's"
  );
  assert_eq!(header_label("Total"), None);
  assert_eq!(
    header_label("Invoce Date"),
    None,
    "a near miss is not a label"
  );
  assert_eq!(header_label(""), None);
}

#[test]
fn a_text_that_opens_with_any_field_s_label_is_a_key_of_its_own() {
  assert!(opens_with_label("Due Date:"));
  assert!(opens_with_label("PO #: 77-1"));
  assert!(opens_with_label("Invoice Date"));
  assert!(opens_with_label("Total"));
  assert!(!opens_with_label("ACME_Inspection_14March2024"));
  assert!(!opens_with_label("03/04/24"));
  assert!(!opens_with_label(""));
}

#[test]
fn the_whole_of_a_text_is_an_identifier_with_its_spaces_when_it_holds_a_digit() {
  assert_eq!(
    identifier_in_full("A-10045 REV 2").as_deref(),
    Some("A-10045 REV 2")
  );
  assert_eq!(
    identifier_in_full("  ACME  001-2024B ").as_deref(),
    Some("ACME 001-2024B"),
    "spaces between its parts are one each"
  );
  assert_eq!(identifier_in_full("7").as_deref(), Some("7"));
  assert_eq!(
    identifier_in_full("ACME_Inspection_Annual_14March2024").as_deref(),
    Some("ACME_Inspection_Annual_14March2024"),
    "a text that ends where its source says is as long as it is"
  );
}

#[test]
fn a_text_with_no_digit_a_date_and_a_run_of_prose_are_no_identifier() {
  assert_eq!(identifier_in_full("TBD"), None, "no digit");
  assert_eq!(identifier_in_full("03/04/2031"), None, "a date");
  assert_eq!(
    identifier_in_full("4th March 2031"),
    None,
    "a date in words"
  );
  assert_eq!(identifier_in_full("03/04/9031"), None, "shaped as a date");
  assert_eq!(
    identifier_in_full("November 31, 2031"),
    None,
    "a date with a slip in its day is still a date"
  );
  assert_eq!(identifier_in_full("see 1\nbelow"), None, "more than a line");
  assert_eq!(
    identifier_in_full("the 13 words of this cell say only where to send a remittance"),
    None,
    "prose"
  );
  assert_eq!(identifier_in_full("   "), None);
}

#[test]
fn a_text_of_nothing_but_noughts_is_a_number_not_yet_filled_in() {
  assert_eq!(identifier_in_full("0"), None);
  assert_eq!(identifier_in_full("000"), None);
  assert_eq!(identifier_in_full("0.00"), None);
  assert_eq!(identifier_in_full("100").as_deref(), Some("100"));
  assert_eq!(
    identifier_in_full("A-0").as_deref(),
    Some("A-0"),
    "a letter beside it is something written"
  );
}
