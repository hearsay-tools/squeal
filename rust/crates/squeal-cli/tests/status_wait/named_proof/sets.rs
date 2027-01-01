//! What selects more than one test file.
use super::*;

/// The set of the tests would have to be proved too.
#[test]
fn a_folder_and_a_source_wait_as_before() {
    let r = with(PASS);
    // Also where they select no other file than the one that is named too.
    for paths in [&["."][..], &["m.mjs"], &["m.mjs", FILE], &[".", FILE]] {
        let told = wait(&r, (2500, paths), Step::Asked, |_| ());
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["result"], "none", "{}", told.why);
        assert_eq!(told.own().len(), 0, "{}", told.why);
    }
}
