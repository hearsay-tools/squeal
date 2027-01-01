//! Edits during a look.
use super::*;

fn edit(path: &'static str, text: &'static str) -> impl Fn(&Repo) + Send + Sync + 'static {
    move |r| fs::write(r.root.join(path), text).unwrap()
}

/// As `edit`, back once the store has it.
fn recorded(path: &'static str, text: &'static str) -> impl Fn(&Repo) + Send + Sync + 'static {
    move |r| {
        let (old, _) = row(r);
        edit(path, text)(r);
        until("no new revision", || row(r).0 != old);
    }
}

#[test]
fn an_edit_of_the_named_file_is_no_pass() {
    for at in [Step::Before, Step::Proof, Step::Asked, Step::Told] {
        let told = wait(&with(PASS), (20_000, &[FILE]), at, edit(FILE, FAIL));
        told.again();
        told.ends(1, "fail");
    }
}

/// The daemon compares the whole tree for its answer, so it sees this one before.
/// What comes after that answer has to be in the store.
#[test]
fn an_edit_of_its_import_is_no_pass() {
    const TWO: &str = "export const n=2;\n";
    for at in [Step::Before, Step::Proof, Step::Asked] {
        let told = wait(&with(PASS), (20_000, &[FILE]), at, edit("m.mjs", TWO));
        told.again();
        told.ends(1, "fail");
    }
    let event = recorded("m.mjs", TWO);
    let told = wait(&with(PASS), (20_000, &[FILE]), Step::Told, event);
    told.again();
    told.ends(1, "fail");
}
