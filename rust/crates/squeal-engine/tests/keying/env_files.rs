//! 032-1096. The env files that a runner loads as it starts, there or not. The
//! runner names those that it saw, but only the bytes of the ledger count.
use super::*;
use std::fs;

const LOCAL: &str = ".env.local";

/// Two tests, and a worktree whose Git ignores the local forms.
fn tree() -> Fixture {
    let mut t = Fixture::new();
    t.write(".gitignore", "*.local\n");
    t.add("a", &[]);
    t.add("b", &[]);
    t
}
fn names(t: &mut Fixture) {
    t.environments[0].optional_files = vec![".env".into(), LOCAL.into()];
}
fn gone(t: &Fixture, name: &str) {
    fs::remove_file(t.env.root().join(name)).unwrap();
}

#[test]
fn a_project_without_env_files_keeps_its_keys() {
    let mut t = tree();
    t.pass();
    let before = t.index();
    names(&mut t);
    let after = t.index();
    for test in ["a", "b"] {
        assert_eq!(t.key(&before, test), t.key(&after, test));
    }
    // A Python environment often has this name.
    t.write(".env/bin/python", "");
    t.pass();
    let folder = t.index();
    assert_eq!(t.key(&before, "a"), t.key(&folder, "a"));
}

/// Each step reaches every test, whether Git knows the file or not, and the
/// bytes of before bring back the keys of before.
#[test]
fn an_env_file_that_comes_changes_or_goes_moves_every_key() {
    for name in [".env", LOCAL] {
        let mut t = tree();
        names(&mut t);
        t.pass();
        let mut index = t.index();
        let mut keys = vec![t.key(&index, "a").to_owned()];
        for step in [Some("A=1"), Some("A=2"), None, Some("A=1")] {
            match step {
                Some(text) => t.write(name, text),
                None => gone(&t, name),
            }
            let pass = t.stage();
            let impact = index.impact(&t.ledger, &pass).unwrap();
            assert_eq!(impact.affected, [file("a"), file("b")], "{name} {step:?}");
            assert_eq!(impact.invalidations[0].path, name);
            t.accept(pass);
            index = t.index();
            keys.push(t.key(&index, "a").to_owned());
        }
        assert_eq!((&keys[0], &keys[1]), (&keys[3], &keys[4]), "{name}");
        assert_ne!(keys[0], keys[1], "{name}");
        assert_ne!(keys[1], keys[2], "{name}");
    }
}

/// The runner started before the file came or after it went.
#[test]
fn what_the_runner_saw_of_an_env_file_is_in_no_key() {
    let mut t = tree();
    names(&mut t);
    t.write(".env", "A=1");
    t.pass();
    let unseen = t.index();
    t.environments[0].runner.files.push(".env".into());
    let seen = t.index();
    assert_eq!(t.key(&unseen, "a"), t.key(&seen, "a"));
    gone(&t, ".env");
    t.pass();
    let late = t.index();
    t.environments[0].runner.files.clear();
    let without = t.index();
    assert_eq!(t.key(&late, "a"), t.key(&without, "a"));
}

/// Another machine gets the files that Git knows, and no others.
#[test]
fn a_run_elsewhere_has_no_ignored_env_file() {
    let mut t = tree();
    names(&mut t);
    t.pass();
    let without = t.index();
    for (name, same) in [(".env", true), (LOCAL, false)] {
        t.write(name, "A=1");
        t.pass();
        let here = t.index();
        t.environments[0].elsewhere = Some(Default::default());
        let there = t.index();
        assert_eq!(t.key(&here, "a") == t.key(&there, "a"), same, "{name}");
        assert_ne!(t.key(&there, "a"), t.key(&without, "a"), "{name}");
        t.environments[0].elsewhere = None;
        gone(&t, name);
    }
}
