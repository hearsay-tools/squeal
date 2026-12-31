//! 032-1270. What an exported row says of its test's looks into `.git`. The names in
//! `IN_GIT` say that it looked inside, and then no key of a clone is that of the row.
//! `gitKind` says that it asked for no more than the presence or kind.
use super::*;
use squeal_keys::files::IN_GIT;

const GIT_KIND: &str = "gitKind";
/// In the header that a store keeps of an import: `without_unsaid` was applied to it.
/// No export has it, so an import by an older Squeal leaves none.
pub(super) const GIT_SAID: &str = "gitSaid";

pub(crate) fn say_git_kind(file: &mut Value) {
    if let Value::Object(file) = file {
        file.insert(GIT_KIND, true)
    }
}

/// `.git` is an input, and the row does not say what the test asked of it. So it is
/// from a Squeal before this rule, or carried from an export of one.
pub(super) fn unsaid(file: &Value) -> bool {
    let mut names = strings(&file["closure"]["paths"]);
    names.extend(strings(&file["observed"]["observed"]));
    names.iter().any(|p| p == GIT_ENTRY)
        && !names.iter().any(|p| IN_GIT.contains(&p.as_str()))
        && file[GIT_KIND].as_bool() != Some(true)
}

/// Without the rows that do not say it. None: each one says it. To refuse them is not
/// enough: a refused row is stored by the key it came with, and a clone with the
/// environment of the CI machine has that key.
pub(super) fn without_unsaid(bundle: &Value) -> Option<Value> {
    let files = items(&bundle["testFiles"]);
    let left: HashSet<_> = files.iter().filter(|f| unsaid(f)).map(id).collect();
    if left.is_empty() {
        return None;
    }
    let of = |r: &Value| TestFileRef::new(text(&r["project"]), text(&r["testPath"]));
    let files = files.iter().filter(|f| !left.contains(&id(f)));
    let results = items(&bundle["results"]).iter();
    let results = results.filter(|r| !left.contains(&of(r)));
    let (files, results): (Vec<_>, Vec<_>) = (files.cloned().collect(), results.cloned().collect());
    let mut out = bundle.clone();
    if let Value::Object(out) = &mut out {
        out.insert("testFiles", files);
        out.insert("results", results);
    }
    Some(out)
}
