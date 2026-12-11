use super::*;

fn missing(character: char, count: u32) -> MissingCharacter {
  MissingCharacter { character, count }
}

#[test]
fn only_letters_and_digits_count_and_case_does_not() {
  assert_eq!(Counts::of("Crate 7, crate 7!"), Counts::of("CRATE7crate7"));
  assert_eq!(Counts::of("Crate 7").total(), 6);
  assert_eq!(Counts::of(" \t\n.,;:!?()[]{}'\"-–—…•©").total(), 0);
}

#[test]
fn a_ligature_and_a_wide_digit_are_the_letters_and_digits_they_stand_for() {
  assert_eq!(Counts::of("o\u{FB03}ce \u{FF17}"), Counts::of("office 7"));
  // A letter and the accent after it are the one letter with the accent on it.
  assert_eq!(Counts::of("cafe\u{301}"), Counts::of("caf\u{E9}"));
}

#[test]
fn what_is_lacking_is_listed_most_first_and_extra_is_fine() {
  let lacking = Counts::of("balance 2,904.15").lacking(&Counts::of("blnce 2904 owing owing"));
  assert_eq!(lacking, [missing('a', 2), missing('1', 1), missing('5', 1)]);
  // The other way about, the page has more than was asked for, and that is no loss.
  assert_eq!(Counts::of("owing").lacking(&Counts::of("owing owing")), []);
}

#[test]
fn the_larger_of_two_readings_keeps_each_character_at_its_higher_count() {
  assert_eq!(
    Counts::of("aab").larger(&Counts::of("abb")),
    Counts::of("aabb")
  );
  assert_eq!(
    Counts::of("overleaf").larger(&Counts::default()),
    Counts::of("overleaf")
  );
}

#[test]
fn text_is_counted_as_it_is_added() {
  let mut counts = Counts::of("Delivery");
  counts.add(" Note 60418");
  assert_eq!(counts, Counts::of("Delivery Note 60418"));
  assert_eq!(counts.total(), 17);
}
