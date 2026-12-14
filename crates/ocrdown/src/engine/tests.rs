use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::*;

#[test]
fn answers_come_back_in_the_order_of_what_was_asked() {
  // The first asked takes the longest, so it is the last to finish.
  let doubled = in_order(Some(2), (1..=12).collect(), |number: u64| {
    std::thread::sleep(Duration::from_millis(12 - number));
    number * 2
  });
  assert_eq!(
    doubled,
    (1..=12).map(|number| number * 2).collect::<Vec<u64>>()
  );
}

#[test]
fn no_more_are_read_at_once_than_the_cap_allows() {
  let (reading, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
  in_order(Some(2), (0..16).collect(), |_: u32| {
    most.fetch_max(reading.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(5));
    reading.fetch_sub(1, Ordering::SeqCst);
  });
  let most = most.load(Ordering::SeqCst);
  assert!((1..=2).contains(&most), "{most} were being read at once");
}

/// Set in the process the test below starts, which does the reading.
const READS: &str = "OCRDOWN_TEST_READS_FOR_STDERR";

#[test]
fn nothing_is_written_to_stderr_whatever_tesseract_has_to_say() {
  if std::env::var_os(READS).is_some() {
    // A picture with one small mark on it. The orientation detector is asked about it, and
    // says it has too few characters and no resolution.
    let mut sparse = image::RgbImage::from_pixel(600, 400, image::Rgb([255, 255, 255]));
    for (x, y) in (100..130).flat_map(|x| (100..108).map(move |y| (x, y))) {
      sparse.put_pixel(x, y, image::Rgb([0, 0, 0]));
    }
    let sparse = image::DynamicImage::ImageRgb8(sparse);
    assert_eq!(crate::recognize_text(&sparse, "eng", 300), "");
    assert!(
      crate::recognize_words_upright(&sparse, "eng", None)
        .words
        .is_empty()
    );
    // A language there is no data for: said by what is returned.
    assert!(ready("no-such-language").is_err());
    return;
  }
  // Tesseract writes from C++, past what the test harness captures, so the reading is done in
  // a process of its own and everything that process wrote to stderr is looked at.
  let read = std::process::Command::new(std::env::current_exe().expect("this test's own path"))
    .args([
      "--exact",
      "engine::tests::nothing_is_written_to_stderr_whatever_tesseract_has_to_say",
      "--nocapture",
    ])
    .env(READS, "1")
    .output()
    .expect("the test starts itself again");
  let stderr = String::from_utf8_lossy(&read.stderr);
  assert!(read.status.success(), "{stderr}");
  assert_eq!(stderr.trim(), "", "a library keeps off its host's stderr");
}
