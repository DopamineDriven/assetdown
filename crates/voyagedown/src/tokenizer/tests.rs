use super::*;

/// A BPE of four merges in the `1.0` layout Voyage publishes, small enough to read.
const SMALL: &str = r#"{
  "version": "1.0",
  "truncation": null,
  "padding": null,
  "added_tokens": [],
  "normalizer": null,
  "pre_tokenizer": null,
  "post_processor": null,
  "decoder": null,
  "model": {
    "type": "BPE",
    "dropout": null,
    "unk_token": null,
    "continuing_subword_prefix": null,
    "end_of_word_suffix": null,
    "fuse_unk": false,
    "byte_fallback": false,
    "ignore_merges": false,
    "vocab": {"h": 0, "e": 1, "l": 2, "o": 3, "he": 4, "hel": 5, "hell": 6, "hello": 7},
    "merges": ["h e", "he l", "hel l", "hell o"]
  }
}"#;

fn small() -> VoyageTokenizer {
  VoyageTokenizer::from_bytes(SMALL.as_bytes()).expect("the small tokenizer loads")
}

#[test]
fn a_text_is_counted_in_tokens() {
  let tokenizer = small();
  assert_eq!(tokenizer.count("hello"), Ok(1));
  assert_eq!(tokenizer.count("hhello"), Ok(2));
  assert_eq!(tokenizer.count(""), Ok(0));
}

#[test]
fn a_batch_is_counted_in_the_order_given() {
  assert_eq!(
    small().count_each(&["hello", "", "hhello", "hellohello"]),
    Ok(vec![1, 0, 2, 2])
  );
}

#[test]
fn a_batch_of_owned_strings_counts_the_same_as_one_of_borrowed() {
  let tokenizer = small();
  let owned = vec!["hhello".to_owned(), "hello".to_owned()];
  assert_eq!(
    tokenizer.count_each(&owned),
    tokenizer.count_each(&["hhello", "hello"])
  );
}

#[test]
fn an_empty_batch_counts_nothing() {
  assert_eq!(small().count_each::<&str>(&[]), Ok(Vec::new()));
}

#[test]
fn a_clone_counts_what_the_original_counts() {
  let tokenizer = small();
  assert_eq!(tokenizer.clone().count("hhello"), tokenizer.count("hhello"));
}

#[test]
fn bytes_that_are_not_a_tokenizer_are_refused() {
  assert!(matches!(
    VoyageTokenizer::from_bytes(b"not a tokenizer"),
    Err(VoyageError::UnsupportedFormat(_))
  ));
  assert!(matches!(
    VoyageTokenizer::from_bytes(&[0xff, 0xfe, 0xfd]),
    Err(VoyageError::UnsupportedFormat(_))
  ));
  assert!(matches!(
    VoyageTokenizer::from_bytes(b"{}"),
    Err(VoyageError::UnsupportedFormat(_))
  ));
}
