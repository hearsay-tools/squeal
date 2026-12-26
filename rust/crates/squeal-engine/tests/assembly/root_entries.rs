//! 032-910. What happens to an entry of the worktree itself while a test there
//! lists it, and whether the result stays. For each runner, and for the export
//! of `ci record` (`squeal-ci/tests/ci/record/tops.rs`).

/// Only a folder may be called tmp-*, and anything *.log.
pub const IGNORED: &str = "tmp-*/\n*.log\n";

/// What stands there before: `kept` is tracked, `extra` is not, `src` is a
/// folder with a tracked file, and `tmp-stands` an ignored folder.
pub const ENTRIES: [(&str, Act, bool); 9] = [
    ("other", Act::Folder, false),
    ("other", Act::File, false),
    ("tmp-other", Act::Folder, true),
    ("tmp-other", Act::File, false),
    ("other.log", Act::File, true),
    ("kept", Act::Away, false),
    ("extra", Act::Away, false),
    ("src", Act::Away, false),
    ("tmp-stands", Act::Away, true),
];

#[derive(Clone, Copy, Debug)]
pub enum Act {
    /// A file, or a folder, is made and removed.
    File,
    Folder,
    /// Moved out of the worktree and back.
    Away,
}
