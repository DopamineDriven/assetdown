use super::*;

#[test]
fn pieces_of_one_line_are_one_line() {
  // A rule drawn a cell at a time: end to end, overlapping, and with a hair between two.
  let pieces = vec![
    Ruling::across(500.0, 100.0, 200.0),
    Ruling::across(500.0, 200.0, 320.0),
    Ruling::across(500.0, 300.0, 400.0),
    Ruling::across(500.0, 400.8, 480.0),
  ];
  assert_eq!(join_rulings(pieces), [Ruling::across(500.0, 100.0, 480.0)]);
  let pieces = vec![
    Ruling::up(72.0, 300.0, 400.0),
    Ruling::up(72.0, 400.0, 520.0),
  ];
  assert_eq!(join_rulings(pieces), [Ruling::up(72.0, 300.0, 520.0)]);
  // A short piece drawn over a long one ends where the long one does.
  let pieces = vec![
    Ruling::across(500.0, 100.0, 400.0),
    Ruling::across(500.0, 150.0, 200.0),
  ];
  assert_eq!(join_rulings(pieces), [Ruling::across(500.0, 100.0, 400.0)]);
}

#[test]
fn a_line_drawn_again_is_one_line() {
  let twice = vec![
    Ruling::across(500.0, 100.0, 400.0),
    Ruling::across(500.0, 100.0, 400.0),
    // The edge of a thin filled box and the stroke along it, half a point apart.
    Ruling::across(500.5, 100.0, 400.0),
  ];
  assert_eq!(join_rulings(twice), [Ruling::across(500.0, 100.0, 400.0)]);
}

#[test]
fn lines_that_do_not_meet_stay_apart() {
  // Two rules on one line with a gap between them wider than a hair.
  let gapped = vec![
    Ruling::across(500.0, 100.0, 200.0),
    Ruling::across(500.0, 201.5, 300.0),
  ];
  assert_eq!(join_rulings(gapped.clone()), gapped);
  // A double rule: two lines, three points apart.
  let double = vec![
    Ruling::across(500.0, 100.0, 300.0),
    Ruling::across(497.0, 100.0, 300.0),
  ];
  assert_eq!(join_rulings(double.clone()), double);
  // One that runs across and one that runs up, crossing.
  let crossing = vec![
    Ruling::across(500.0, 100.0, 300.0),
    Ruling::up(200.0, 400.0, 600.0),
  ];
  assert_eq!(join_rulings(crossing.clone()), crossing);
}

#[test]
fn a_joined_line_lies_where_its_longest_piece_does() {
  let pieces = vec![
    Ruling::across(500.4, 100.0, 130.0),
    Ruling::across(500.0, 130.0, 400.0),
    Ruling::across(500.9, 400.0, 420.0),
  ];
  assert_eq!(join_rulings(pieces), [Ruling::across(500.0, 100.0, 420.0)]);
}

#[test]
fn a_box_is_its_four_sides_and_the_lines_come_out_in_reading_order() {
  // Given in no order: a box and a rule under it.
  let drawn = vec![
    Ruling::up(300.0, 600.0, 700.0),
    Ruling::across(550.0, 100.0, 300.0),
    Ruling::across(600.0, 100.0, 300.0),
    Ruling::up(100.0, 600.0, 700.0),
    Ruling::across(700.0, 100.0, 300.0),
    // A second line up the page under the box's left side, not touching it.
    Ruling::up(100.0, 400.0, 500.0),
  ];
  assert_eq!(
    join_rulings(drawn),
    [
      Ruling::across(700.0, 100.0, 300.0),
      Ruling::across(600.0, 100.0, 300.0),
      Ruling::across(550.0, 100.0, 300.0),
      Ruling::up(100.0, 600.0, 700.0),
      Ruling::up(100.0, 400.0, 500.0),
      Ruling::up(300.0, 600.0, 700.0),
    ]
  );
}

#[test]
fn the_ends_of_a_line_come_in_order_however_they_are_given() {
  assert_eq!(
    Ruling::across(500.0, 400.0, 100.0),
    Ruling::across(500.0, 100.0, 400.0)
  );
  assert_eq!(
    Ruling::up(72.0, 520.0, 300.0),
    Ruling::up(72.0, 300.0, 520.0)
  );
  assert!(Ruling::across(500.0, 100.0, 400.0).runs_across());
  assert!(!Ruling::up(72.0, 300.0, 520.0).runs_across());
  assert_eq!(Ruling::across(500.0, 100.0, 400.0).length(), 300.0);
  assert_eq!(Ruling::up(72.0, 300.0, 520.0).length(), 220.0);
}
