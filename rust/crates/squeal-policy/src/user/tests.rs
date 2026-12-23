//! `load_user_config` against `user-config.ts`'s rules. The TypeScript cross-check of the same
//! cases is the daemon's `tests/host_settings.rs`.

use super::test_dir::{Dir, load};
use super::*;
use std::fs;

fn problems(config: &UserConfig) -> Vec<String> {
    config.problems.iter().map(ToString::to_string).collect()
}

#[test]
fn a_missing_file_is_the_defaults_with_nothing_to_note() {
    let dir = Dir::new();
    let path = dir.0.join("config.json");
    let eight = load(&path, 8);
    assert_eq!((eight.host_slots, eight.background_share), (7, 0.75));
    assert_eq!((eight.projects.len(), eight.note()), (0, None));
    // One CPU: CPUs less one is 0, at least 1.
    assert_eq!(load(&path, 1).host_slots, 1);
    // A directory in its place is missing too (`EISDIR`).
    fs::create_dir(&path).unwrap();
    assert_eq!(load(&path, 8).note(), None);
}

#[test]
fn host_slots_above_the_cpus_are_cut_with_one_line() {
    let dir = Dir::new();
    let path = dir.file(r#"{"capacity":{"hostSlots":64}}"#);
    let config = load(&path, 8);
    assert_eq!(config.host_slots, 8);
    let cut = "\"capacity.hostSlots\" 64 is above the CPU count, 8; it is cut to 8";
    assert_eq!(config.note(), Some(format!("{}: {cut}", path.display())));
    // JavaScript's number text, and an integer far past usize.
    let huge = load(&dir.file(r#"{"capacity":{"hostSlots":1e300}}"#), 1);
    assert_eq!(huge.host_slots, 1);
    assert!(
        huge.cut
            .unwrap()
            .starts_with("\"capacity.hostSlots\" 1e+300 is above")
    );
    // Equal to the CPUs is kept; 5.0 is an integer.
    let equal = load(&dir.file(r#"{"capacity":{"hostSlots":5.0}}"#), 5);
    assert_eq!((equal.host_slots, equal.note()), (5, None));
}

#[test]
fn a_bad_value_is_one_problem_and_keeps_its_default() {
    let dir = Dir::new();
    let path = dir.file(
        r#"{"capacity":{"hostSlots":2.5,"backgroundShare":1.5,"groupSlotScope":"host","extra":1},
            "runner":{"hostIdleMinutes":-1},"other":true}"#,
    );
    let config = load(&path, 4);
    assert_eq!((config.host_slots, config.background_share), (3, 0.75));
    assert_eq!(
        problems(&config),
        [
            "\"capacity.hostSlots\" must be a positive integer, got 2.5",
            "\"capacity.backgroundShare\" must be a number from 0 to 1, got 1.5",
            "\"capacity.groupSlotScope\" must be one of \"user\", \"repository\", got \"host\"",
            "unknown key \"capacity.extra\"",
            // No ", or null": the user config's rule is not `orNull`.
            "\"runner.hostIdleMinutes\" must be a whole number of minutes >= 0, got -1",
            "unknown key \"other\"",
        ]
    );
    let note = config.note().unwrap();
    assert!(note.ends_with("unknown key \"other\"; the defaults apply in their place"));
    assert!(note.starts_with(&format!("{}: ", path.display())));
    // Both ends of the share are kept.
    for share in [0.0, 1.0] {
        let text = format!(r#"{{"capacity":{{"backgroundShare":{share}}}}}"#);
        assert_eq!(load(&dir.file(&text), 4).background_share, share);
    }
}

#[test]
fn the_cut_follows_the_problems_in_one_note() {
    let dir = Dir::new();
    let path = dir.file(r#"{"capacity":{"hostSlots":9,"x":1}}"#);
    let note = load(&path, 2).note().unwrap();
    assert_eq!(
        note,
        format!(
            "{}: unknown key \"capacity.x\"; the defaults apply in their place; \
             \"capacity.hostSlots\" 9 is above the CPU count, 2; it is cut to 2",
            path.display()
        )
    );
}

#[test]
fn project_entries_are_checked_one_by_one() {
    let dir = Dir::new();
    let path = dir.file(
        r#"{"capacity":{"projects":{
            "relative/repo":{"slots":2},
            "/a":3,
            "/b":{"slots":2,"cap":1},
            "/c":{},
            "/d":{"slots":0},
            "/e":{"slots":2}}}}"#,
    );
    let config = load(&path, 8);
    assert_eq!(
        problems(&config),
        [
            "\"capacity.projects[relative/repo]\" must name an absolute path; it is left out",
            "\"capacity.projects[/a]\" must be { \"slots\": n }, got 3; it is left out",
            "\"capacity.projects[/b]\" has unknown key \"cap\"; it is left out",
            "\"capacity.projects[/c]\" \"slots\" must be a positive integer, got undefined; it is left out",
            "\"capacity.projects[/d]\" \"slots\" must be a positive integer, got 0; it is left out",
        ]
    );
    assert_eq!(config.projects, [("/e".to_owned(), 2.0)]);
    assert_eq!(config.project_slots(Path::new("/e")), Some(2));
    assert_eq!(config.project_slots(Path::new("/e/../e/")), Some(2));
    assert_eq!(config.project_slots(Path::new("/b")), None);
    let not_object = load(&dir.file(r#"{"capacity":{"projects":[]}}"#), 8);
    assert_eq!(
        problems(&not_object),
        [
            "\"capacity.projects\" must be an object from repository root path to { \"slots\": n }, got []"
        ]
    );
}

#[test]
fn two_spellings_of_one_root_keep_the_tighter_cap_and_the_host_caps_both() {
    let dir = Dir::new();
    let real = dir.0.join("repo");
    fs::create_dir(&real).unwrap();
    let link = dir.0.join("link");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let text = format!(
        r#"{{"capacity":{{"hostSlots":4,"projects":{{"{}":{{"slots":3}},"{}":{{"slots":2}},"{}/":{{"slots":9}}}}}}}}"#,
        link.display(),
        real.display(),
        real.display()
    );
    let config = load(&dir.file(&text), 8);
    assert_eq!(config.projects, [(real.display().to_string(), 2.0)]);
    assert_eq!(config.project_slots(&link), Some(2));
    // A cap above the host's slots is the host's slots.
    let loose = text
        .replace(r#""slots":3"#, r#""slots":30"#)
        .replace(r#""slots":2"#, r#""slots":20"#);
    let loose = loose.replace(r#""slots":9"#, r#""slots":40"#);
    assert_eq!(load(&dir.file(&loose), 8).project_slots(&real), Some(4));
}

#[test]
fn unusable_files_are_one_problem_without_blocking() {
    let dir = Dir::new();
    let path = dir.file("{");
    let config = load(&path, 4);
    assert_eq!(config.host_slots, 3);
    assert!(problems(&config)[0].starts_with("not valid JSON ("));
    let array = load(&dir.file("[1]"), 4);
    assert_eq!(problems(&array), ["must be a JSON object, got an array"]);
    let null = load(&dir.file("null"), 4);
    assert_eq!(problems(&null), ["must be a JSON object, got null"]);
}

#[test]
fn a_symlinked_config_is_followed() {
    let dir = Dir::new();
    let target = dir.0.join("dotfiles.json");
    fs::write(&target, r#"{"capacity":{"hostSlots":2}}"#).unwrap();
    let path = dir.0.join("config.json");
    std::os::unix::fs::symlink(&target, &path).unwrap();
    assert_eq!(load(&path, 8).host_slots, 2);
}
