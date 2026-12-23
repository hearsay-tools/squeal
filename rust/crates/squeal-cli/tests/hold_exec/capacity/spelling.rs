//! How each spelling of `hostSlots` reads, against stable 0.1.812 on the same file.
use super::fixture::{Home, cpus, default_slots, slots};
use std::fs;

fn nested(depth: usize) -> String {
    format!(
        r#"{{"capacity":{{"hostSlots":2}},"deep":{}{}}}"#,
        "[".repeat(depth),
        "]".repeat(depth)
    )
}

#[test]
fn host_slots_match_stable_for_every_spelling() {
    let cpus = cpus();
    let default = default_slots();
    let large = format!(
        r#"{{"pad":"{}","capacity":{{"hostSlots":2}}}}"#,
        "a".repeat(1 << 21)
    );
    let cases = [
        (r#"{"capacity":{"hostSlots":2}}"#.to_owned(), 2.min(cpus)),
        (r#"{"capacity":{"hostSlots":2.0}}"#.to_owned(), 2.min(cpus)),
        (r#"{"capacity":{"hostSlots":2e0}}"#.to_owned(), 2.min(cpus)),
        (r#"{"capacity":{"hostSlots":1e300}}"#.to_owned(), cpus),
        (
            r#"{"capacity":{"hostSlots":9007199254740993}}"#.to_owned(),
            cpus,
        ),
        (r#"{"capacity":{"hostSlots":1e400}}"#.to_owned(), default),
        (r#"{"capacity":{"hostSlots":"x"}}"#.to_owned(), default),
        (r#"{"capacity":{"hostSlots":0}}"#.to_owned(), default),
        (r#"{"capacity":"#.to_owned(), default),
        // Project caps never narrow a host-only command.
        (
            r#"{"capacity":{"hostSlots":3,"projects":{"/":{"slots":1}}}}"#.to_owned(),
            3.min(cpus),
        ),
        (large, 2.min(cpus)),
        (nested(1001), 2.min(cpus)),
    ];
    for (text, want) in cases {
        let home = Home::new();
        home.write(&text);
        let label = &text[..text.len().min(60)];
        let rust = slots(&home.rust().args(["exec", "--", "true"]).output().unwrap());
        assert_eq!(rust, want, "Rust for {label}");
        let stable = slots(&home.stable().args(["exec", "--", "true"]).output().unwrap());
        assert_eq!(rust, stable, "stable for {label}");
    }
}

#[test]
fn missing_file_and_directory_keep_the_default() {
    let default = default_slots();
    let home = Home::new();
    assert_eq!(
        slots(&home.rust().args(["exec", "--", "true"]).output().unwrap()),
        default
    );
    fs::create_dir(home.config()).unwrap();
    assert_eq!(
        slots(&home.rust().args(["exec", "--", "true"]).output().unwrap()),
        default
    );
}
