use super::*;

#[test]
fn a_panic_in_the_work_comes_back_as_an_error_with_its_message() {
  let failed = guarded(|| -> u32 { panic!("ran out of table") }).unwrap_err();
  assert_eq!(
    failed.to_string(),
    "the layout engine failed: ran out of table"
  );
  // A message put together at the time of the panic is a `String`, not a `&str`.
  let depth = 7;
  let failed = guarded(|| -> u32 { panic!("nested {depth} deep") }).unwrap_err();
  assert_eq!(
    failed.to_string(),
    "the layout engine failed: nested 7 deep"
  );
  assert_eq!(guarded(|| 7).unwrap(), 7);
}

#[test]
fn a_panic_that_carries_no_text_still_comes_back_as_an_error() {
  let failed = guarded(|| -> u32 { std::panic::panic_any(404u32) }).unwrap_err();
  assert_eq!(failed.to_string(), "the layout engine failed: no message");
}
