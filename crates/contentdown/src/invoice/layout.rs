//! The layout track: invoice fields read from `PageLayout` pages, whatever produced them (a
//! native PDF, the OCR cascade, a workbook's logical pages, or a consumer's own layout call).
//! This file is the engine's entry; the modules beside it do the reading.

use super::amounts::{Amount, CODES, Separator, has_decimals, parse_amount, written_as_money};
use super::anchors::{Candidate, MAX_VALUE_TOKENS, Seat, candidates, score};
use super::dates::{parse_date, past_month_end};
use super::identifiers::{
  parse_identifier, parse_invoice_number, parse_registration, parse_serial,
};
use super::lexicon::Hit;
use super::lexicon::{Field, PageRole, role_of_title};
use super::parties::{Party, party_block, vendor};
use super::priors::{Priors, infer};
use super::segments::{Segment, label_hits, segments, span_of};
use super::totals::{Pages, TotalCandidate, Totals, resolve_among};
use crate::invoice::types::{
  AddressField, AircraftReference, DateField, FieldSpan, InvoiceDocumentType, InvoiceFields,
  InvoiceOptions, InvoiceResult, InvoiceSource, MoneyField, StringField,
};
use crate::layout::{PageLayout, TextSource};
use std::collections::HashMap;

pub(crate) const NO_WORDS_WARNING: &str = "no words on the first page; nothing to read";
/// A field scoring under this is withheld (counted in a warning) rather than reported.
pub(crate) const CONFIDENCE_FLOOR: f64 = 0.3;
/// The most a date is sure of being when it is written as a day its month does not have and
/// was read as the month's last. The month and the year are as written, and the day is what
/// was almost certainly meant: whoever meant the first of the next month would have typed
/// that month.
const PAST_MONTH_END: f64 = 0.7;

/// The tier the pages with words came from: one tier when they agree, `Mixed` when they differ,
/// `None` when no page has a word.
fn source_of(pages: &[PageLayout]) -> InvoiceSource {
  let mut tiers: Vec<TextSource> = pages
    .iter()
    .filter(|p| !p.words.is_empty())
    .map(|p| p.source)
    .collect();
  tiers.sort_by_key(|t| *t as u8);
  tiers.dedup();
  match tiers.as_slice() {
    [] => InvoiceSource::None,
    [TextSource::Native] => InvoiceSource::Native,
    [TextSource::Ocr] => InvoiceSource::Ocr,
    [TextSource::Rendered] => InvoiceSource::Rendered,
    _ => InvoiceSource::Mixed,
  }
}

/// How far below one that stands apart from the line items a serial number among them is
/// ranked: by what a label under its value loses to one beside it, and half as much again.
const AMONG_LINES: f64 = 0.1;

/// A value a validator accepted from a candidate: the normalized value, the validator's score,
/// and which tokens of the candidate it is, by the first of them and how many.
struct Accepted {
  value: String,
  validator: f64,
  from: usize,
  tokens_used: usize,
}

/// What a field's value must read as: the text of a candidate in, the value out.
type Reads<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Where in a candidate's text its value may stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Within {
  /// At its opening: the text itself, or its leading tokens.
  Opening,
  /// Wherever it is first met, behind words that are not it (`Springfield, 25.06.2031`).
  Anywhere,
}

/// How an amount on the page is written, most like money first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Written {
  /// With a currency symbol or code beside it.
  Currency,
  /// With two decimals and no currency.
  Decimals,
  /// With no more than its digits grouped in threes.
  Grouped,
}

/// How much an amount is written like a total, most like one first: the order of the variants
/// is the order the last resort takes them in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Standing {
  CurrencyRepeated,
  DecimalsRepeated,
  Currency,
  Decimals,
  GroupedRepeated,
  Grouped,
}

/// How much else the pages state beside the last resort's pick. The fewer other amounts there
/// are to mistake it for, the surer the pick; and stating it twice counts for much while they
/// are few, and for nothing once they are many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Contest {
  /// No other amount, and the pick stated twice or more.
  AloneRepeated,
  /// No other amount.
  Alone,
  /// One or two other amounts, and the pick stated twice or more.
  FewRepeated,
  /// One or two other amounts.
  Few,
  /// Three to five other amounts.
  Several,
  /// Six or more other amounts.
  Many,
}

impl Contest {
  fn of(others: usize, repeated: bool) -> Self {
    match others {
      0 if repeated => Contest::AloneRepeated,
      0 => Contest::Alone,
      1..=2 if repeated => Contest::FewRepeated,
      1..=2 => Contest::Few,
      3..=5 => Contest::Several,
      _ => Contest::Many,
    }
  }

  /// How sure the pick is. Every grade is over the floor, so the total is always returned; the
  /// warning beside it is what says it was no label's reading.
  fn confidence(self) -> f64 {
    match self {
      Contest::AloneRepeated => 0.9,
      Contest::Alone | Contest::FewRepeated => 0.8,
      Contest::Few | Contest::Several => 0.5,
      Contest::Many => 0.35,
    }
  }
}

/// An amount the pages state, as the last resort weighs it: how it is written, and how often.
struct Stated {
  amount: Amount,
  text: String,
  times: usize,
  /// The most like money any statement of it is written.
  written: Written,
  /// Where it is first stated: the page's position among the pages, and the word's on it.
  at: (usize, usize),
}

impl Stated {
  /// An amount stated twice or more stands before one stated once, except that digits grouped
  /// in threes and nothing more stand last either way.
  fn standing(&self) -> Standing {
    let repeated = self.times >= 2;
    match self.written {
      Written::Currency if repeated => Standing::CurrencyRepeated,
      Written::Decimals if repeated => Standing::DecimalsRepeated,
      Written::Currency => Standing::Currency,
      Written::Decimals => Standing::Decimals,
      Written::Grouped if repeated => Standing::GroupedRepeated,
      Written::Grouped => Standing::Grouped,
    }
  }
}

/// The engine's working state for one document.
struct Reader<'a> {
  pages: &'a [PageLayout],
  first: Vec<Segment>,
  hits: Vec<Vec<Hit>>,
  /// The last page with words when it is not the first: where multi-page invoices total up.
  last: Vec<Segment>,
  last_hits: Vec<Vec<Hit>>,
  /// The readable pages between the first and the last, by their places among the pages.
  between: Vec<usize>,
  /// What the pages are to each other: the pages of a document, or a workbook's sheets.
  among: Pages,
  priors: Priors,
  opts: Option<&'a InvoiceOptions>,
  warnings: Vec<String>,
  withheld: usize,
  /// Where the rows of the invoice's line items lie, each with its page's place among the
  /// pages: a serial number that stands there may be a part's.
  lines: Vec<(usize, [f64; 4])>,
}

impl<'a> Reader<'a> {
  fn page(&self, index: usize) -> Option<&'a PageLayout> {
    self.pages.get(index)
  }

  fn preferred_lang(&self, lang: &str) -> bool {
    match self.opts.and_then(|o| o.languages.as_ref()) {
      Some(langs) => langs.iter().any(|l| l.eq_ignore_ascii_case(lang)),
      None => lang == "en",
    }
  }

  /// The best candidate for `field` under `validate`, which may accept the whole candidate text
  /// or a shorter run of its leading tokens. Returns the value, its text, score and span.
  fn best(
    &mut self,
    field: Field,
    validate: &dyn Fn(&str) -> Option<(String, f64)>,
  ) -> Option<(String, String, f64, FieldSpan)> {
    self.best_within(field, validate, Within::Opening)
  }

  /// Whether a candidate stands among the rows of the invoice's line items.
  fn among_the_lines(&self, c: &Candidate) -> bool {
    let Some(page) = self.page(c.page_index) else {
      return false;
    };
    let at = span_of(page, &c.words);
    let (x, y) = ((at.x0 + at.x1) / 2.0, (at.y0 + at.y1) / 2.0);
    self.lines.iter().any(|&(index, [x0, y0, x1, y1])| {
      index == c.page_index && x0 <= x && x <= x1 && y0 <= y && y <= y1
    })
  }

  /// The same, with the value allowed to stand where `within` says in its candidate's text.
  fn best_within(
    &mut self,
    field: Field,
    validate: &dyn Fn(&str) -> Option<(String, f64)>,
    within: Within,
  ) -> Option<(String, String, f64, FieldSpan)> {
    let cands = candidates(&self.first, &self.hits, field);
    // (what it is ranked by, its score, the candidate, what was accepted)
    let mut picked: Option<(f64, f64, &Candidate, Accepted)> = None;
    let mut seen: Vec<String> = Vec::new();
    for c in &cands {
      // A serial number among the line items may be a part's: one that stands apart from
      // them is believed before it unless it scores well below it.
      let among_lines = field == Field::Serial && self.among_the_lines(c);
      // A value is a handful of tokens at most; try the runs from the longest down, those
      // that open the text first.
      let tokens: Vec<&str> = c.text.split_whitespace().take(MAX_VALUE_TOKENS).collect();
      let starts = match within {
        Within::Opening => 1.min(tokens.len()),
        Within::Anywhere => tokens.len(),
      };
      let accepted = (0..starts).find_map(|from| {
        (1..=tokens.len() - from).rev().find_map(|k| {
          let (value, validator) = validate(&tokens[from..from + k].join(" "))?;
          Some(Accepted {
            value,
            validator,
            from,
            tokens_used: k,
          })
        })
      });
      let Some(a) = accepted else { continue };
      let mut total = score(
        c.label_score,
        a.validator,
        c.geometry_score,
        c.ocr_confidence,
      );
      if self.preferred_lang(c.label.lang) {
        total += 0.01;
      }
      if self.opts.and_then(|o| o.include_candidates) == Some(true) {
        seen.push(format!("{} ({:.2})", a.value, total));
      }
      let rank = if among_lines {
        total - AMONG_LINES
      } else {
        total
      };
      if picked.as_ref().is_none_or(|(held, _, _, _)| rank > *held) {
        picked = Some((rank, total, c, a));
      }
    }
    if !seen.is_empty() {
      self
        .warnings
        .push(format!("candidates for {field:?}: {}", seen.join(" | ")));
    }
    let (_, total, c, a) = picked?;
    let confidence = total.min(0.99);
    if confidence < CONFIDENCE_FLOOR {
      self.withheld += 1;
      return None;
    }
    let page = self.page(c.page_index)?;
    let used: Vec<usize> = if a.from == 0 && a.tokens_used >= c.words.len() {
      c.words.clone()
    } else {
      c.words
        .iter()
        .copied()
        .skip(a.from)
        .take(a.tokens_used)
        .collect()
    };
    let text = c
      .text
      .split_whitespace()
      .skip(a.from)
      .take(a.tokens_used)
      .collect::<Vec<_>>()
      .join(" ");
    Some((a.value, text, confidence, span_of(page, &used)))
  }

  /// A number under a label that says a number and not whose, opening its line: the bare
  /// word for one (`No. : 4471902`, `Nº 0001-00000265`), or a reference (`Reference Number:
  /// 41-2031-SC2045`). It is asked last, where no label of the invoice's own gave a number,
  /// and is as sure as a label spelled not quite right. These are not labels of the
  /// vocabulary, so they take nothing from another field: the `No.` of `Ph No.` or of a
  /// sentence does not open its line. The number is the one word after the label: a word
  /// between them says what is numbered (`NO. ORDER 4500012`), and that is not the invoice.
  fn unowned_number(&mut self) -> Option<StringField> {
    const OPENINGS: [&[&str]; 12] = [
      &["reference", "number"],
      &["reference", "no"],
      &["reference", "#"],
      &["ref", "no"],
      &["ref", "#"],
      &["our", "reference"],
      &["our", "ref"],
      &["no"],
      &["n\u{ba}"],
      &["n\u{b0}"],
      &["nr"],
      &["number"],
    ];
    let found = self.first.iter().find_map(|s| {
      let spelled: Vec<String> = s
        .tokens
        .iter()
        .take(2)
        .map(|token| token.trim_end_matches([':', '.']).to_lowercase())
        .collect();
      let label = OPENINGS.iter().find(|opening| {
        opening.len() <= spelled.len() && opening.iter().zip(&spelled).all(|(a, b)| a == b)
      })?;
      // What follows the label, past a colon that stands by itself.
      let colon = s.tokens.get(label.len()).is_some_and(|t| t == ":");
      let from = label.len() + usize::from(colon);
      let text = s.tokens.get(from)?.clone();
      let number = parse_identifier(&text)?;
      Some((s, from, text, number))
    });
    let (s, from, text, value) = found?;
    let confidence = score(0.6, 1.0, 1.0, s.ocr_confidence).min(0.99);
    if confidence < CONFIDENCE_FLOOR {
      return None;
    }
    let page = self.page(s.page_index)?;
    let words: Vec<usize> = s.words.iter().copied().skip(from).take(1).collect();
    Some(StringField {
      value,
      text,
      confidence,
      span: Some(span_of(page, &words)),
    })
  }

  /// The field as the first of `readings` gives it, each a label's field and what its value
  /// must read as: a later one is asked only where every one before it gave nothing, so what
  /// an earlier one reads never moves. It counts as withheld at most once.
  fn first_string_field(&mut self, readings: &[(Field, Reads<'_>)]) -> Option<StringField> {
    let withheld = self.withheld;
    let found = readings
      .iter()
      .find_map(|&(field, validate)| self.string_field(field, validate));
    self.withheld = match found {
      Some(_) => withheld,
      None => self.withheld.min(withheld + 1),
    };
    found
  }

  fn string_field(
    &mut self,
    field: Field,
    validate: &dyn Fn(&str) -> Option<String>,
  ) -> Option<StringField> {
    self
      .best(field, &|t| validate(t).map(|v| (v, 1.0)))
      .map(|(value, text, confidence, span)| StringField {
        value,
        text,
        confidence,
        span: Some(span),
      })
  }

  /// Every amount a totals label points at on these pages, each its segments and their hits.
  fn money_candidates(
    &self,
    field: Field,
    pages: &[(&Vec<Segment>, &Vec<Vec<Hit>>)],
  ) -> Vec<TotalCandidate> {
    let separator: Separator = self.priors.separator;
    let mut out = Vec::new();
    for &(segs, hits) in pages {
      // The amounts of this page, each with the label that found it and where it sits from it.
      let mut found: Vec<(usize, Seat, TotalCandidate)> = Vec::new();
      for c in candidates(segs, hits, field) {
        let tokens: Vec<&str> = c.text.split_whitespace().collect();
        // The whole text; else its last token, else its first. A long remainder is prose, and a
        // number at its end is an amount only when it is written with decimals (`Total hours
        // worked this period 12` is not). The number the rest of the label's own line opens with
        // is an amount only when it is written as money (`Total: 48,250 payable by …` is,
        // `Total: 12 hours worked` is not), and it gives way to an amount at the end, where a row
        // keeps its total. A paragraph below or beside a label is never read for its opening, and
        // nor is a line whose opening is followed by more digits: that is one amount set with
        // its characters apart (`$4 2 , 7 1 0 . 0 0`), and its first piece is not the amount.
        let mut attempts: Vec<(String, Vec<usize>)> = vec![(c.text.clone(), c.words.clone())];
        // One amount said twice over (a page that makes its bold by drawing every word twice)
        // is that amount once, and never the two run together as one number.
        if let [once, rest @ ..] = tokens.as_slice()
          && rest.iter().all(|token| token == once)
        {
          attempts = vec![((*once).to_string(), c.words.clone())];
        }
        let last = (
          tokens.last().map(|t| (*t).to_string()).unwrap_or_default(),
          c.words.last().copied().into_iter().collect(),
        );
        let first: (String, Vec<usize>) = (
          tokens.first().map(|t| (*t).to_string()).unwrap_or_default(),
          c.words.first().copied().into_iter().collect(),
        );
        if tokens.len() <= 3 {
          attempts.push(last);
          attempts.push(first);
        } else {
          if has_decimals(&last.0) {
            attempts.push(last);
          }
          let opening = first.0.trim_end_matches([',', ';', ':']);
          let words_follow = tokens
            .get(1)
            .is_some_and(|next| next.starts_with(|ch: char| ch.is_alphabetic() || ch == '('));
          if c.seat == Seat::AfterLabel && words_follow && written_as_money(opening, separator) {
            attempts.push((opening.to_string(), first.1));
          }
        }
        let Some((text, words, mut amount)) = attempts
          .into_iter()
          .find_map(|(text, words)| parse_amount(&text, separator).map(|a| (text, words, a)))
        else {
          continue;
        };
        let Some(page) = self.page(c.page_index) else {
          continue;
        };
        // Freight is written as money: to the cent, in groups of three, or with its currency.
        // A bare number after a label of shipping is a waybill's, an account's, or a count
        // of pieces.
        if matches!(field, Field::Shipping | Field::Tax) && !written_as_money(&text, separator) {
          continue;
        }
        // An amount that names no currency is in the one that stands beside it on its line,
        // a word of its own before or after it (`TOTAL  AED  5,620.16`), and failing that the
        // one its label names (`Total USD`).
        if amount.code.is_none() {
          let code = |text: &str| {
            let word = text
              .trim_matches(|ch: char| !ch.is_ascii_alphabetic())
              .to_ascii_uppercase();
            CODES.contains(&word.as_str()).then_some(word)
          };
          let line = words
            .first()
            .and_then(|&w| page.words.get(w))
            .map(|w| w.line);
          let beside = |at: Option<usize>| {
            at.and_then(|at| page.words.get(at))
              .filter(|word| Some(word.line) == line)
              .and_then(|word| code(&word.text))
          };
          amount.code = beside(words.first().and_then(|&w| w.checked_sub(1)))
            .or_else(|| beside(words.last().map(|&w| w + 1)))
            .or_else(|| c.label.text.split_whitespace().find_map(code));
        }
        found.push((
          c.found_by,
          c.seat,
          TotalCandidate {
            field,
            amount,
            text,
            span: span_of(page, &words),
            base: score(c.label_score, 1.0, c.geometry_score, c.ocr_confidence).min(0.99),
          },
        ));
      }
      // A label with its amount on its own line, after it or set apart to its right, has no
      // second amount on the line below: what stands there is the next thing on the page.
      let on_its_line: Vec<usize> = found
        .iter()
        .filter(|(_, seat, _)| *seat != Seat::Below)
        .map(|(label, _, _)| *label)
        .collect();
      out.extend(
        found
          .into_iter()
          .filter(|(label, seat, _)| *seat != Seat::Below || !on_its_line.contains(label))
          .map(|(_, _, candidate)| candidate),
      );
    }
    out
  }

  /// The totals of the pages, reconciled. Where the candidates were asked for, each money
  /// field's are listed first, as the page prints them and in the order they were met, each
  /// with how well its label and its place speak for it before any reconciling.
  fn totals(&mut self) -> Totals {
    const FIELDS: [Field; 5] = [
      Field::SubTotal,
      Field::Tax,
      Field::Shipping,
      Field::Total,
      Field::AmountDue,
    ];
    let currency = self.priors.currency.clone();
    // The first page and the last: where an invoice states its totals.
    let ends = [(&self.first, &self.hits), (&self.last, &self.last_hits)];
    let mut found: Vec<Vec<TotalCandidate>> = FIELDS
      .iter()
      .map(|&field| self.money_candidates(field, &ends))
      .collect();
    let mut totals = resolve_among(&found.concat(), currency.as_deref(), self.among);
    // Where those two pages state no amounts that add up, the pages between them may: a
    // summary after a cover page, with the pages of detail behind it. The sheets of a
    // workbook are not asked: a sheet between is as likely another document.
    if self.among == Pages::Document && !totals.reconciled && !self.between.is_empty() {
      let read: Vec<(Vec<Segment>, Vec<Vec<Hit>>)> = self
        .between
        .iter()
        .map(|&index| {
          let segs = segments(&self.pages[index], index);
          let hits = label_hits(&segs);
          (segs, hits)
        })
        .collect();
      let between: Vec<(&Vec<Segment>, &Vec<Vec<Hit>>)> =
        read.iter().map(|(segs, hits)| (segs, hits)).collect();
      let mut wider = found.clone();
      for (held, &field) in wider.iter_mut().zip(&FIELDS) {
        held.extend(self.money_candidates(field, &between));
      }
      let all = resolve_among(&wider.concat(), currency.as_deref(), self.among);
      // What the two pages gave stands unless a page between adds up to more and states that
      // amount too: then the amount is one of the parts the page sums.
      let given = totals.invoice_total.as_ref().map(|total| total.value);
      let summed = all.invoice_total.as_ref().and_then(|total| {
        let page = total.span.as_ref()?.page;
        Some((total.value, page))
      });
      let is_a_part = given.zip(summed).is_some_and(|(given, (sum, page))| {
        sum > given
          && wider
            .iter()
            .flatten()
            .any(|c| c.span.page == page && (c.amount.value - given).abs() <= 0.005)
      });
      if all.reconciled && is_a_part {
        found = wider;
        totals = all;
      }
    }
    for (field, found) in FIELDS.iter().zip(&found) {
      if self.opts.and_then(|o| o.include_candidates) == Some(true) && !found.is_empty() {
        // An amount two labels of the field point at (`Sales Tax`, and the `Tax` in it) is
        // listed once, as the better of the two.
        let mut once: Vec<&TotalCandidate> = Vec::new();
        for c in found {
          match once.iter_mut().find(|held| held.span == c.span) {
            Some(held) if c.base > held.base => *held = c,
            Some(_) => {}
            None => once.push(c),
          }
        }
        let seen: Vec<String> = once
          .iter()
          .map(|c| format!("{} ({:.2})", c.text, c.base))
          .collect();
        self
          .warnings
          .push(format!("candidates for {field:?}: {}", seen.join(" | ")));
      }
    }
    totals
  }

  /// The total when no label pointed at one: of the amounts the given pages state, the one
  /// written most like a total (`Stated::standing`), and the largest of those. A currency set as a
  /// word of its own before the amount counts as beside it. Nought is never it, and nor is a
  /// lone digit, which is what an amount set with its characters apart leaves. It is a guess and
  /// is returned as one: as sure as its `Contest` allows, with the warning that says so.
  fn last_resort(&self, readable: &[usize]) -> Option<LastResort> {
    let separator = self.priors.separator;
    let mut stated: Vec<Stated> = Vec::new();
    let mut by_amount: HashMap<String, usize> = HashMap::new();
    for &index in readable {
      let Some(page) = self.page(index) else {
        continue;
      };
      for (at, word) in page.words.iter().enumerate() {
        let token = word.text.trim_end_matches([',', ';', ':']);
        let digits = token.chars().filter(char::is_ascii_digit).count();
        if digits == 0 || (digits == 1 && !has_decimals(token)) {
          continue;
        }
        let beside = at
          .checked_sub(1)
          .and_then(|before| page.words.get(before))
          .filter(|before| {
            before.line == word.line
              && before.text.chars().count() <= 3
              && !before.text.chars().any(|c| c.is_ascii_digit())
          })
          .and_then(|before| parse_amount(&format!("{}{token}", before.text), separator))
          .filter(|amount| amount.symbol.is_some() || amount.code.is_some());
        let Some(amount) = beside.or_else(|| {
          written_as_money(token, separator)
            .then(|| parse_amount(token, separator))
            .flatten()
        }) else {
          continue;
        };
        if amount.value == 0.0 {
          continue;
        }
        let written = if amount.symbol.is_some() || amount.code.is_some() {
          Written::Currency
        } else if has_decimals(token) {
          Written::Decimals
        } else {
          Written::Grouped
        };
        match by_amount.get(&format!("{:.2}", amount.value)) {
          Some(&held) => {
            let held = &mut stated[held];
            held.times += 1;
            held.written = held.written.min(written);
            if held.amount.symbol.is_none() && held.amount.code.is_none() {
              held.amount.symbol = amount.symbol;
              held.amount.code = amount.code;
            }
          }
          None => {
            by_amount.insert(format!("{:.2}", amount.value), stated.len());
            stated.push(Stated {
              amount,
              text: token.to_string(),
              times: 1,
              written,
              at: (index, at),
            });
          }
        }
      }
    }
    let found = stated.iter().min_by(|a, b| {
      a.standing()
        .cmp(&b.standing())
        .then(b.amount.value.total_cmp(&a.amount.value))
    })?;
    let page = self.page(found.at.0)?;
    Some(LastResort {
      warning: format!(
        "no label pointed at a total; `{}` is a last resort (the amount written most like one, \
         stated {} time(s)) and wants checking",
        found.text, found.times
      ),
      total: MoneyField {
        value: found.amount.value,
        text: found.text.clone(),
        confidence: Contest::of(stated.len().saturating_sub(1), found.times >= 2).confidence(),
        span: Some(span_of(page, &[found.at.1])),
        currency_code: found
          .amount
          .code
          .clone()
          .or_else(|| self.priors.currency.clone()),
        currency_symbol: found.amount.symbol.clone(),
      },
    })
  }

  /// Credit titles in the top band of the first page.
  fn credit_titles(&self, page_height: f64) -> Vec<String> {
    self
      .first
      .iter()
      .zip(&self.hits)
      .filter(|(s, _)| s.y1 >= 0.75 * page_height)
      .filter(|(_, hits)| {
        hits
          .iter()
          .any(|h| h.start == 0 && h.score >= 0.8 && h.label.field == Field::CreditTitle)
      })
      .map(|(s, _)| format!("credit title: {}", s.text))
      .collect()
  }

  /// A date a label points at. One written as a day there is, opening its label's value, is
  /// taken wherever there is one, exactly as it was before the two readings below existed.
  /// Failing that, one that stands further along in a value is read (`Springfield,
  /// 25.06.2031`; a number and then its date under one label). Failing that, one written as
  /// a day past the end of its month (`4/31`, `2/30`) is read as the month's last day: scored
  /// as any date is, never surer than `PAST_MONTH_END`, and with a warning that says what was
  /// written and what was read.
  fn date_field(&mut self, field: Field) -> Option<DateField> {
    let order = self.priors.order;
    let sure = |unambiguous: bool| if unambiguous { 1.0 } else { 0.8 };
    let as_written =
      |t: &str| parse_date(t, order).map(|(date, unambiguous)| (date, sure(unambiguous)));
    let withheld = self.withheld;
    let found = self
      .best_within(field, &as_written, Within::Opening)
      .or_else(|| self.best_within(field, &as_written, Within::Anywhere));
    if let Some((value, text, confidence, span)) = found {
      // The field is read, so it is not one of those withheld, whichever reading fell short.
      self.withheld = withheld;
      return Some(DateField {
        value,
        text,
        confidence,
        span: Some(span),
      });
    }
    let past = self.best(field, &|t| {
      past_month_end(t, order).map(|(date, unambiguous)| (date, sure(unambiguous)))
    });
    let Some((value, text, confidence, span)) = past else {
      // The field is withheld once, however many of the readings fell under the floor.
      self.withheld = self.withheld.min(withheld + 1);
      return None;
    };
    // It is read after all, so it is not one of the fields withheld.
    self.withheld = withheld;
    let name = match field {
      Field::DueDate => "due date",
      _ => "invoice date",
    };
    self.warnings.push(format!(
      "the {name} is written `{text}`, a day its month does not have; it was read as the month's last day, {value}"
    ));
    Some(DateField {
      value,
      text,
      confidence: confidence.min(PAST_MONTH_END),
      span: Some(span),
    })
  }
}

type PartyFields = (
  Option<StringField>,
  Option<AddressField>,
  Option<StringField>,
  Option<StringField>,
  Option<StringField>,
);

/// `(name, address, email, phone, id)`.
fn party_fields(party: Option<Party>) -> PartyFields {
  match party {
    Some(p) => (p.name, p.address, p.email, p.phone, p.id),
    None => (None, None, None, None, None),
  }
}

/// The role a page's top band declares; a page without words has none, a page without a title is
/// the invoice's own. A title must look like one: set larger than the page's median text or
/// bold, which keeps a boxed form's `PURCHASE ORDER` header cell from naming the page. An invoice
/// title on the page wins over any other title.
fn page_role(page: &PageLayout, index: usize) -> Option<PageRole> {
  if page.words.is_empty() {
    return None;
  }
  let segs = segments(page, index);
  let mut sizes: Vec<f64> = segs.iter().map(|s| s.font_size).collect();
  sizes.sort_by(f64::total_cmp);
  let median = sizes.get(sizes.len() / 2).copied().unwrap_or(0.0);
  let mut role = PageRole::Invoice;
  for s in segs
    .iter()
    .filter(|s| s.y1 >= 0.75 * page.height && (s.bold || s.font_size >= 1.2 * median))
  {
    let words: Vec<&str> = s.tokens.iter().map(String::as_str).collect();
    match role_of_title(&words) {
      Some(PageRole::Invoice) => return Some(PageRole::Invoice),
      Some(other) => role = other,
      None => {}
    }
  }
  Some(role)
}

fn role_name(role: PageRole) -> &'static str {
  match role {
    PageRole::Invoice => "invoice",
    PageRole::PurchaseOrder => "purchase order",
    PageRole::Delivery => "delivery note",
    PageRole::Remittance => "remittance advice",
  }
}

/// How sure each key field that was read is: the invoice's number, date, vendor, total, and
/// amount due.
fn key_confidences(fields: &InvoiceFields) -> Vec<f64> {
  [
    fields.invoice_id.as_ref().map(|f| f.confidence),
    fields.invoice_date.as_ref().map(|f| f.confidence),
    fields.vendor_name.as_ref().map(|f| f.confidence),
    fields.invoice_total.as_ref().map(|f| f.confidence),
    fields.amount_due.as_ref().map(|f| f.confidence),
  ]
  .into_iter()
  .flatten()
  .collect()
}

/// How sure a document's reading is, from nought to one: the mean of its key fields'
/// confidences, a tenth more when its amounts were found to add up (`reconciled`), and never
/// quite certain. Nought when no key field was read. A reader that changes a key field after
/// the pages were read (a workbook's total, taken from its formulas) asks again with this.
pub fn document_confidence(fields: &InvoiceFields, reconciled: bool) -> f64 {
  let key = key_confidences(fields);
  if key.is_empty() {
    return 0.0;
  }
  let bonus = if reconciled { 0.1 } else { 0.0 };
  (key.iter().sum::<f64>() / key.len() as f64 + bonus).min(0.99)
}

/// The last resort's guess at a total, and the warning that says it is one.
#[derive(Debug, Clone)]
pub struct LastResort {
  pub total: MoneyField,
  pub warning: String,
}

/// What the pages gave: the fields their labels pointed at and, where no label pointed at a
/// total, the last resort's guess at one. The guess is kept apart so that a reader with more
/// to go on than the page (a workbook, which has its formulas) can ask that first.
#[derive(Debug, Clone)]
pub struct PagesRead {
  pub result: InvoiceResult,
  pub last_resort: Option<LastResort>,
  /// The place, among the pages given, of the page the header fields were read from: the
  /// first with words that is the invoice's own. None when no page has a word. A reader that
  /// holds that page as more than words (a sheet's cells) reads the same one.
  pub header_page: Option<usize>,
  /// Whether the amounts the labels gave were found to add up: what the result's confidence
  /// was asked with, for a reader that changes a key field afterward and asks again (see
  /// [`document_confidence`]).
  pub reconciled: bool,
}

impl PagesRead {
  /// The result, with the guess written in as its total where it still has none: a document
  /// with a total is an invoice, and it is as sure as its key fields then are.
  pub fn settled(self) -> InvoiceResult {
    let mut result = self.result;
    if result.fields.invoice_total.is_none()
      && let Some(guess) = self.last_resort
    {
      result.fields.invoice_total = Some(guess.total);
      result.warnings.push(guess.warning);
      if result.document_type == InvoiceDocumentType::Unknown {
        result.document_type = InvoiceDocumentType::Invoice;
      }
      result.confidence = document_confidence(&result.fields, false);
    }
    result
  }
}

/// Header fields from pages: what their labels point at and, where no label points at a
/// total, the last resort's guess at one, marked as a guess (see [`PagesRead::settled`]).
pub fn extract_from_pages(pages: &[PageLayout], opts: Option<&InvoiceOptions>) -> InvoiceResult {
  read_pages(pages, opts).settled()
}

/// Header fields from pages by their labels alone, with the last resort's guess beside them.
pub fn read_pages(pages: &[PageLayout], opts: Option<&InvoiceOptions>) -> PagesRead {
  read(pages, opts, Pages::Document)
}

/// [`read_pages`] with no line items read from the tables of the pages, and so with nothing
/// that turns on where the lines are (which of two serial numbers stands among them). For a
/// format that knows its lines another way, as a workbook does from its formulas.
pub fn read_pages_by_labels(pages: &[PageLayout], opts: Option<&InvoiceOptions>) -> PagesRead {
  read(pages, opts, Pages::Sheets)
}

fn read(pages: &[PageLayout], opts: Option<&InvoiceOptions>, among: Pages) -> PagesRead {
  let source = source_of(pages);
  let mut warnings = Vec::new();
  // Pages play roles: the invoice's own pages carry the fields; our own purchase order, a
  // delivery note or a remittance advice appended to them do not, and are read only for the
  // order number. Roles only ever set pages aside when an invoice page remains: a document
  // that is nothing but such pages is read as it stands, with a warning.
  let roles: Vec<Option<PageRole>> = pages
    .iter()
    .enumerate()
    .map(|(i, p)| page_role(p, i))
    .collect();
  let invoice_pages: Vec<usize> = roles
    .iter()
    .enumerate()
    .filter(|(_, r)| matches!(r, Some(PageRole::Invoice)))
    .map(|(i, _)| i)
    .collect();
  let other_pages: Vec<(usize, PageRole)> = roles
    .iter()
    .enumerate()
    .filter_map(|(i, r)| match r {
      Some(PageRole::Invoice) | None => None,
      Some(role) => Some((i, *role)),
    })
    .collect();
  let only_other_pages = invoice_pages.is_empty() && !other_pages.is_empty();
  let readable: Vec<usize> = if invoice_pages.is_empty() {
    (0..pages.len()).filter(|&i| roles[i].is_some()).collect()
  } else {
    invoice_pages
  };
  let Some(&first_index) = readable.first() else {
    warnings.push(NO_WORDS_WARNING.to_string());
    return PagesRead {
      result: InvoiceResult {
        source,
        document_type: InvoiceDocumentType::Unknown,
        confidence: 0.0,
        fields: InvoiceFields::default(),
        warnings,
        embedded_xml: None,
        currency_source: None,
        credit_signals: Vec::new(),
      },
      last_resort: None,
      header_page: None,
      reconciled: false,
    };
  };
  let first_page = &pages[first_index];
  if pages.first().is_some_and(|p| p.words.is_empty()) {
    warnings.push(NO_WORDS_WARNING.to_string());
  }
  if only_other_pages {
    warnings.push(format!(
      "every readable page is titled as a {}; it was read as the invoice regardless",
      role_name(other_pages[0].1)
    ));
  } else {
    for (i, role) in &other_pages {
      warnings.push(format!(
        "page {} is a {} and was not read as the invoice",
        pages[*i].page,
        role_name(*role)
      ));
    }
  }
  {
    let mut numbers: Vec<u32> = pages.iter().map(|p| p.page).collect();
    numbers.sort_unstable();
    if numbers.windows(2).any(|w| w[0] == w[1]) {
      warnings.push(
        "page numbers repeat; spans carry the numbers as given and fields were read by position"
          .to_string(),
      );
    }
  }
  let first = segments(first_page, first_index);
  let hits = label_hits(&first);
  let priors = infer(&first, &hits, opts);
  let last_index = readable.last().copied().filter(|&i| i != first_index);
  let last = last_index
    .map(|i| segments(&pages[i], i))
    .unwrap_or_default();
  let last_hits = label_hits(&last);
  let mut reader = Reader {
    pages,
    first,
    hits,
    last,
    last_hits,
    between: readable
      .iter()
      .copied()
      .filter(|&index| index != first_index && Some(index) != last_index)
      .collect(),
    among,
    priors,
    opts,
    warnings,
    withheld: 0,
    lines: Vec::new(),
  };

  // The invoice's number: under a label of its own as one word, as it always was read; then
  // under such a label in two words; then under a label that says a number and not whose.
  let invoice_id = reader
    .first_string_field(&[
      (Field::InvoiceId, &parse_identifier),
      (Field::InvoiceId, &parse_invoice_number),
    ])
    .or_else(|| reader.unowned_number());
  let invoice_date = reader.date_field(Field::InvoiceDate);
  let due_date = reader.date_field(Field::DueDate);
  let mut purchase_order = reader.string_field(Field::PurchaseOrder, &parse_identifier);
  // An appended purchase order is the most authoritative source of its own number.
  if purchase_order.is_none() && !only_other_pages {
    for &(i, role) in &other_pages {
      if role != PageRole::PurchaseOrder {
        continue;
      }
      let segs = segments(&pages[i], i);
      let po_hits = label_hits(&segs);
      let mut po_reader = Reader {
        pages,
        first: segs,
        hits: po_hits,
        last: Vec::new(),
        last_hits: Vec::new(),
        between: Vec::new(),
        among,
        priors: reader.priors.clone(),
        opts,
        warnings: Vec::new(),
        withheld: 0,
        lines: Vec::new(),
      };
      purchase_order = po_reader.string_field(Field::PurchaseOrder, &parse_identifier);
      if purchase_order.is_some() {
        break;
      }
    }
  }
  let work_order = reader.string_field(Field::WorkOrder, &parse_identifier);
  // The amounts, and the line items they check, before the aircraft: a serial number among
  // the lines may be a part's, and one that stands apart from them is believed before it.
  let totals = reader.totals();
  let last_resort = if totals.invoice_total.is_none() {
    reader.last_resort(&readable)
  } else {
    None
  };
  // Where no label pointed at a total, the lines are checked against the guess at one.
  let guessed = last_resort.as_ref().map(|guess| guess.total.clone());
  let total = totals.invoice_total.clone().or(guessed);
  let value = |field: &Option<MoneyField>| field.as_ref().map(|f| f.value);
  let at = |fields: &[&Option<MoneyField>]| -> Vec<FieldSpan> {
    fields
      .iter()
      .filter_map(|field| field.as_ref()?.span.clone())
      .collect()
  };
  let items = if among == Pages::Document {
    super::items::read(
      pages,
      &readable,
      &super::items::Stated {
        total: value(&total),
        sub_total: value(&totals.sub_total),
        tax: value(&totals.total_tax),
        shipping: value(&totals.shipping_cost),
        // The amount due where it is the total: one that differs may be a line the labels
        // misread (`Wheel balance 95.00`), and one that is truly due says so in its label.
        totals_at: at(&[
          &total,
          &totals.sub_total,
          &totals
            .amount_due
            .clone()
            .filter(|due| value(&total) == Some(due.value)),
        ]),
        charges_at: at(&[&totals.total_tax, &totals.shipping_cost]),
        guessed: totals.invoice_total.is_none(),
      },
      reader.priors.separator,
      reader.priors.currency.as_deref(),
    )
  } else {
    super::items::ItemsRead::default()
  };
  reader.warnings.extend(items.warnings);
  reader.lines = items.rows;
  let registration = reader.string_field(Field::Registration, &parse_registration);
  let serial = reader.string_field(Field::Serial, &parse_serial);
  if let Some(span) = serial.as_ref().and_then(|found| found.span.as_ref())
    && reader.lines.iter().any(|&(index, [x0, y0, x1, y1])| {
      let (x, y) = ((span.x0 + span.x1) / 2.0, (span.y0 + span.y1) / 2.0);
      pages[index].page == span.page && x0 <= x && x <= x1 && y0 <= y && y <= y1
    })
  {
    reader.warnings.push(
      "the serial number returned stands among the line items; it may be a part's and not the aircraft's"
        .to_string(),
    );
  }
  let engine_serial = reader.string_field(Field::EngineSerial, &parse_serial);
  let mut aircraft = Vec::new();
  if registration.is_some() || serial.is_some() || engine_serial.is_some() {
    let span = registration
      .as_ref()
      .or(serial.as_ref())
      .or(engine_serial.as_ref())
      .and_then(|f| f.span.clone());
    aircraft.push(AircraftReference {
      registration,
      serial_number: serial,
      engine_serial_number: engine_serial,
      span,
      ..AircraftReference::default()
    });
  }
  let vendor_party = party_block(&reader.first, &reader.hits, Field::Vendor)
    .or_else(|| vendor(&reader.first, &reader.hits, first_page.height));
  let (vendor_name, vendor_address, vendor_email, vendor_phone, _) = party_fields(vendor_party);
  // A labeled party block comes from the first page, else the last: a cover page often names
  // the customer only in an unlabeled block while every itemization page says `Bill To:`.
  let party = |field: Field| {
    party_block(&reader.first, &reader.hits, field)
      .or_else(|| party_block(&reader.last, &reader.last_hits, field))
  };
  let (customer_name, customer_address, _, _, customer_id) = party_fields(party(Field::BillTo));
  let (_, shipping_address, _, _, _) = party_fields(party(Field::ShipTo));
  let (_, remittance_address, _, _, _) = party_fields(party(Field::RemitTo));
  let fields = InvoiceFields {
    sub_total: totals.sub_total,
    total_tax: totals.total_tax,
    shipping_cost: totals.shipping_cost,
    invoice_total: totals.invoice_total,
    amount_due: totals.amount_due,
    invoice_id,
    invoice_date,
    due_date,
    purchase_order,
    work_order,
    aircraft,
    vendor_name,
    vendor_address,
    vendor_email,
    vendor_phone,
    customer_name,
    customer_id,
    customer_address,
    shipping_address,
    remittance_address,
    currency_code: reader.priors.currency.clone(),
    items: items.items,
    ..InvoiceFields::default()
  };

  let mut credit_signals = reader.credit_titles(first_page.height);
  if totals.negative {
    let text = fields
      .invoice_total
      .as_ref()
      .map(|f| f.text.clone())
      .unwrap_or_default();
    credit_signals.push(format!("negative total: {text}"));
  }
  let confidence = document_confidence(&fields, totals.reconciled);
  let document_type = if !credit_signals.is_empty() {
    InvoiceDocumentType::CreditNote
  } else if key_confidences(&fields).is_empty() {
    InvoiceDocumentType::Unknown
  } else {
    InvoiceDocumentType::Invoice
  };
  let mut warnings = std::mem::take(&mut reader.warnings);
  if reader.withheld > 0 {
    warnings.push(format!(
      "{} field(s) withheld under the {CONFIDENCE_FLOOR} confidence floor",
      reader.withheld
    ));
  }
  PagesRead {
    result: InvoiceResult {
      source,
      document_type,
      confidence,
      fields,
      warnings,
      embedded_xml: None,
      currency_source: Some(reader.priors.currency_source),
      credit_signals,
    },
    last_resort,
    header_page: Some(first_index),
    reconciled: totals.reconciled,
  }
}

#[cfg(test)]
mod tests;
