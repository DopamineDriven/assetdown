//! Dates as the corpus prints them, to ISO `YYYY-MM-DD`, and the day/month order inferred from
//! the dates that cannot be read two ways.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
  Mdy,
  Dmy,
}

const MONTHS: [&str; 12] = [
  "january",
  "february",
  "march",
  "april",
  "may",
  "june",
  "july",
  "august",
  "september",
  "october",
  "november",
  "december",
];

fn month_number(name: &str) -> Option<u32> {
  let lower = name.to_ascii_lowercase();
  let lower = lower.trim_end_matches('.');
  if lower.len() < 3 {
    return None;
  }
  MONTHS
    .iter()
    .position(|m| m.starts_with(lower) || (lower == "sept" && *m == "september"))
    .map(|i| i as u32 + 1)
}

fn year_of(text: &str) -> Option<i32> {
  let y: i32 = text.parse().ok()?;
  Some(match text.len() {
    2 => 2000 + y,
    4 => y,
    _ => return None,
  })
}

/// How many days a month of a year has; nought for a month there is not.
fn days_in(y: i32, m: u32) -> u32 {
  match m {
    1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
    4 | 6 | 9 | 11 => 30,
    2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
    2 => 28,
    _ => 0,
  }
}

/// Whether a year, month, and day are a day there was: a thirty-first of April is not one.
fn valid(y: i32, m: u32, d: u32) -> bool {
  (1900..=2099).contains(&y) && (1..=days_in(y, m)).contains(&d)
}

fn iso(y: i32, m: u32, d: u32) -> String {
  format!("{y:04}-{m:02}-{d:02}")
}

/// What a year, a month, and a day are admitted as: the day to write down, or none.
type Admit = fn(i32, u32, u32) -> Option<u32>;

/// A day there was, as it is written.
fn as_written(y: i32, m: u32, d: u32) -> Option<u32> {
  valid(y, m, d).then_some(d)
}

/// A day past the end of its month, of those a month could be thought to have (a thirty-first
/// of April, a thirtieth of February): the month's last day, which in February is the
/// twenty-ninth of a leap year and the twenty-eighth of any other.
fn the_month_s_last(y: i32, m: u32, d: u32) -> Option<u32> {
  let last = days_in(y, m);
  ((1900..=2099).contains(&y) && last > 0 && (last + 1..=31).contains(&d)).then_some(last)
}

/// Three numeric parts in `order`: `(iso, unambiguous)`; a day over 12 decides the order itself.
fn numeric(a: &str, b: &str, c: &str, order: Order, admit: Admit) -> Option<(String, bool)> {
  if a.len() == 4 {
    let (y, m, d) = (year_of(a)?, b.parse().ok()?, c.parse().ok()?);
    return admit(y, m, d).map(|d| (iso(y, m, d), true));
  }
  let first: u32 = a.parse().ok()?;
  let second: u32 = b.parse().ok()?;
  let y = year_of(c)?;
  let (m, d, unambiguous) = if first > 12 && second <= 12 {
    (second, first, true)
  } else if second > 12 && first <= 12 {
    (first, second, true)
  } else if first > 12 && second > 12 {
    return None;
  } else {
    match order {
      Order::Dmy => (second, first, false),
      Order::Mdy => (first, second, false),
    }
  };
  admit(y, m, d).map(|d| (iso(y, m, d), unambiguous))
}

/// `(ISO date, unambiguous)` for the shapes the corpus prints, or `None`.
pub(crate) fn parse_date(text: &str, order: Order) -> Option<(String, bool)> {
  read(text, order, as_written)
}

/// The date a text would be but for its day, which is past the end of its month: the month's
/// last day, as `(ISO date, unambiguous)`. None for a text that is a date as written, and for
/// one that is no date at all. What is read this way is a guess at a slip of the hand, and
/// whoever takes it says so.
pub(crate) fn past_month_end(text: &str, order: Order) -> Option<(String, bool)> {
  read(text, order, the_month_s_last)
}

const WEEKDAYS: [&str; 7] = [
  "monday",
  "tuesday",
  "wednesday",
  "thursday",
  "friday",
  "saturday",
  "sunday",
];

/// Whether a word is a day of the week, in full or cut to three letters or more (`Tue`,
/// `Thurs`), whatever follows it by way of a comma or a point.
fn is_weekday(word: &str) -> bool {
  let lower = word
    .trim_end_matches(|c: char| !c.is_ascii_alphabetic())
    .to_ascii_lowercase();
  lower.len() >= 3 && WEEKDAYS.iter().any(|day| day.starts_with(lower.as_str()))
}

/// The day of a moment written as a day, a `T`, and a time of day (`2031-09-05T10:00:00Z`):
/// the text before the `T`. The day is the one the text gives, whatever zone it names.
fn day_of_a_moment(text: &str) -> Option<&str> {
  let (day, time) = text.split_once('T')?;
  let clock = time.starts_with(|c: char| c.is_ascii_digit()) && time.contains(':');
  (day.len() == 10 && clock).then_some(day)
}

fn read(text: &str, order: Order, admit: Admit) -> Option<(String, bool)> {
  let t = text.trim().trim_end_matches(['.', ',', ';']);
  if t.is_empty() {
    return None;
  }
  // The day of the week said first is passed over: `Friday 05 September 2031`, `Fri, 05/09/31`.
  if let Some((first, rest)) = t.split_once(char::is_whitespace)
    && is_weekday(first)
  {
    return read(rest, order, admit);
  }
  let t = day_of_a_moment(t).unwrap_or(t);
  // Numeric with one separator kind: 06/23/2018, 31.08.2015, 2022-09-15, 2026/11/01, 01-11-26.
  for sep in ['/', '.', '-'] {
    let parts: Vec<&str> = t.split(sep).collect();
    if parts.len() == 3
      && parts
        .iter()
        .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    {
      return numeric(parts[0], parts[1], parts[2], order, admit);
    }
  }
  // The month by name between the same marks: 01-Nov-26, 1-Nov-2026, 05.Sep.2031, 05/Sep/2031.
  for sep in ['-', '.', '/'] {
    let named: Vec<&str> = t.split(sep).collect();
    if named.len() == 3
      && named[0].chars().all(|c| c.is_ascii_digit())
      && let (Ok(d), Some(m), Some(y)) = (
        named[0].parse::<u32>(),
        month_number(named[1]),
        year_of(named[2]),
      )
    {
      return admit(y, m, d).map(|d| (iso(y, m, d), true));
    }
  }
  // Compact 27MAR2026 / 27MAR26
  if t.len() >= 7 && t.len() <= 9 {
    let digits_end = t.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
    let letters_end = t[digits_end..]
      .find(|c: char| !c.is_ascii_alphabetic())
      .map(|i| i + digits_end)
      .unwrap_or(t.len());
    if digits_end > 0
      && letters_end > digits_end
      && letters_end < t.len()
      && let (Ok(d), Some(m), Some(y)) = (
        t[..digits_end].parse::<u32>(),
        month_number(&t[digits_end..letters_end]),
        year_of(&t[letters_end..]),
      )
    {
      return admit(y, m, d).map(|d| (iso(y, m, d), true));
    }
  }
  // Worded: January 25, 2016 · Nov 1 2026 · 1 Nov 2026 · November 1st, 2026
  let words: Vec<String> = t
    .split(|c: char| c.is_whitespace() || c == ',')
    .filter(|w| !w.is_empty())
    .map(|w| {
      w.trim_end_matches(|c: char| !c.is_ascii_alphanumeric())
        .to_string()
    })
    .collect();
  if words.len() == 3 {
    let ordinal = |w: &str| -> Option<u32> {
      let digits: String = w.chars().take_while(|c| c.is_ascii_digit()).collect();
      let suffix = &w[digits.len()..];
      if digits.is_empty() || !matches!(suffix, "" | "st" | "nd" | "rd" | "th") {
        return None;
      }
      digits.parse().ok()
    };
    if let (Some(m), Some(d), Some(y)) = (
      month_number(&words[0]),
      ordinal(&words[1]),
      year_of(&words[2]),
    ) {
      return admit(y, m, d).map(|d| (iso(y, m, d), true));
    }
    if let (Some(d), Some(m), Some(y)) = (
      ordinal(&words[0]),
      month_number(&words[1]),
      year_of(&words[2]),
    ) {
      return admit(y, m, d).map(|d| (iso(y, m, d), true));
    }
  }
  None
}

/// The order the unambiguous numeric dates vote for, else `fallback`.
pub(crate) fn infer_order(texts: &[&str], fallback: Order) -> Order {
  let mut dmy = 0usize;
  let mut mdy = 0usize;
  for t in texts {
    let t = t.trim();
    for sep in ['/', '.', '-'] {
      let parts: Vec<&str> = t.split(sep).collect();
      if parts.len() == 3
        && parts
          .iter()
          .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
        && parts[0].len() != 4
      {
        let (Ok(a), Ok(b)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>()) else {
          break;
        };
        if a > 12 && b <= 12 {
          dmy += 1;
        } else if b > 12 && a <= 12 {
          mdy += 1;
        }
        break;
      }
    }
  }
  match dmy.cmp(&mdy) {
    std::cmp::Ordering::Greater => Order::Dmy,
    std::cmp::Ordering::Less => Order::Mdy,
    std::cmp::Ordering::Equal => fallback,
  }
}

#[cfg(test)]
mod tests;
