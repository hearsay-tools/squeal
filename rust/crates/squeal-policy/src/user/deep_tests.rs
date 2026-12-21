//! Valid personal settings of any shape `JSON.parse` takes (row 032-403, decision 25924): deep
//! and wide values beside the caps, invalid deep values at known keys, repeated and escaped
//! names, array-index order, numeric spellings, malformed UTF-8 and many projects. Each runs on a
//! thread with a small stack, so recursion over the nesting, in the read, the problem text or
//! the drop, overflows it. The TypeScript cross-check is the daemon's `tests/host_settings`.

use super::test_dir::{Dir, load};
use super::*;
use std::time::{Duration, Instant};

/// The nesting the deep cases use: 1,000 times past the old limit.
const DEEP: usize = 1_000_000;

/// `f` on a thread with a 256 KiB stack.
fn small_stack<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(f)
        .unwrap()
        .join()
        .expect("no overflow, no panic")
}

fn problems(config: &UserConfig) -> Vec<String> {
    config.problems.iter().map(ToString::to_string).collect()
}

fn arrays(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

fn loaded(text: impl Into<Vec<u8>>, cpus: usize) -> UserConfig {
    let text = text.into();
    small_stack(move || {
        let dir = Dir::new();
        let path = dir.0.join("config.json");
        std::fs::write(&path, text).unwrap();
        load(&path, cpus)
    })
}

#[test]
fn a_deep_unknown_value_keeps_every_cap_beside_it() {
    let text = format!(
        r#"{{"capacity":{{"hostSlots":2,"backgroundShare":0.5,"deep":{a}}},"x":{a}}}"#,
        a = arrays(DEEP)
    );
    let config = loaded(text, 16);
    assert_eq!((config.host_slots, config.background_share), (2, 0.5));
    assert_eq!(
        problems(&config),
        ["unknown key \"capacity.deep\"", "unknown key \"x\""]
    );
}

#[test]
fn a_deep_invalid_value_at_a_known_key_is_quoted_whole() {
    let deep_object = format!("{}1{}", r#"{"a":"#.repeat(DEEP), "}".repeat(DEEP));
    let text = format!(
        r#"{{"capacity":{{"hostSlots":{},"backgroundShare":{deep_object}}},"runner":{}}}"#,
        arrays(DEEP),
        arrays(3)
    );
    let config = loaded(text, 8);
    assert_eq!(config.host_slots, 7);
    assert_eq!(
        problems(&config),
        [
            format!(
                "\"capacity.hostSlots\" must be a positive integer, got {}",
                arrays(DEEP)
            ),
            format!("\"capacity.backgroundShare\" must be a number from 0 to 1, got {deep_object}"),
            format!("\"runner\" must be an object, got {}", arrays(3)),
        ]
    );
}

#[test]
fn deep_project_entries_are_left_out_and_quoted() {
    let text = format!(
        r#"{{"capacity":{{"hostSlots":3,"projects":{{"/a":{d},"/b":{{"slots":{d}}},"/c":{{"slots":2}}}}}}}}"#,
        d = arrays(DEEP)
    );
    let config = loaded(text, 8);
    assert_eq!(config.host_slots, 3);
    assert_eq!(config.projects, [("/c".to_owned(), 2.0)]);
    assert_eq!(
        problems(&config),
        [
            format!(
                "\"capacity.projects[/a]\" must be {{ \"slots\": n }}, got {}; it is left out",
                arrays(DEEP)
            ),
            format!(
                "\"capacity.projects[/b]\" \"slots\" must be a positive integer, got {}; it is left out",
                arrays(DEEP)
            ),
        ]
    );
}

#[test]
fn a_quoted_value_is_printed_as_json_stringify_prints_it() {
    let text = r#"{"capacity":{"hostSlots": { "b" : 1 , "a" : [ 1.0 , 2e0, -0, 1e400 ] ,
        "b" : "\u0041\/\ud800" , "10" : null , "2" : true , "01" : {} }}}"#;
    let config = loaded(text, 4);
    assert_eq!(
        problems(&config),
        [
            r#""capacity.hostSlots" must be a positive integer, got {"2":true,"10":null,"b":"A/\ud800","a":[1,2,0,null],"01":{}}"#
        ]
    );
}

#[test]
fn repeated_names_keep_the_first_place_and_the_last_value_escapes_included() {
    let config = loaded(
        r#"{"capacity":{"hostSlots":5,"host\u0053lots":2,"projects":{"/a":{"slots":3},"\/a":{"slots":9}}},
            "b":1,"10":1,"2":1,"b":2}"#,
        8,
    );
    assert_eq!(config.host_slots, 2);
    assert_eq!(config.projects, [("/a".to_owned(), 9.0)]);
    // Array indices first, ascending, then names in first-seen order.
    assert_eq!(
        problems(&config),
        [
            "unknown key \"2\"",
            "unknown key \"10\"",
            "unknown key \"b\""
        ]
    );
    // A repeated section: the last one is the whole section.
    let last = loaded(
        r#"{"capacity":{"hostSlots":2},"capacity":{"backgroundShare":0.5}}"#,
        8,
    );
    assert_eq!((last.host_slots, last.background_share), (7, 0.5));
}

#[test]
fn equivalent_numeric_spellings_are_one_number() {
    for slots in ["2", "2.0", "2e0", "20e-1", "0.2E1", "2.000000000000000001"] {
        let text = format!(
            r#"{{"capacity":{{"hostSlots":{slots},"projects":{{"/p":{{"slots":{slots}}}}}}}}}"#
        );
        let config = loaded(text, 8);
        assert_eq!(config.host_slots, 2, "{slots}");
        assert_eq!(config.projects, [("/p".to_owned(), 2.0)], "{slots}");
        assert_eq!(config.note(), None, "{slots}");
    }
}

#[test]
fn malformed_utf8_is_read_as_readfilesync_decodes_it() {
    let mut text = br#"{"capacity":{"hostSlots":2,"groupSlotScope":""#.to_vec();
    text.extend_from_slice(b"\xff\xc3");
    text.extend_from_slice(br#""},""#);
    text.push(0xfe);
    text.extend_from_slice(br#"":1}"#);
    let config = loaded(text, 8);
    assert_eq!(config.host_slots, 2);
    assert_eq!(
        problems(&config),
        [
            "\"capacity.groupSlotScope\" must be one of \"user\", \"repository\", got \"\u{fffd}\u{fffd}\"",
            "unknown key \"\u{fffd}\""
        ]
    );
    // Outside a string, a replaced byte is not JSON.
    let mut bad = br#"{"capacity":{"hostSlots":2}}"#.to_vec();
    bad.insert(1, 0xff);
    let config = loaded(bad, 8);
    assert_eq!(config.host_slots, 7);
    assert!(problems(&config)[0].starts_with("not valid JSON ("));
}

#[test]
fn invalid_and_truncated_deep_text_is_the_defaults_and_v8s_message() {
    for text in [
        "[".repeat(DEEP),
        format!(r#"{{"capacity":{{"hostSlots":2}},"x":{}"#, "[".repeat(DEEP)),
        format!(
            r#"{{"x":{},"capacity":{{"hostSlots":2}}}}"#,
            arrays(DEEP) + "]"
        ),
    ] {
        let config = loaded(text, 8);
        assert_eq!(config.host_slots, 7);
        assert_eq!(config.problems.len(), 1);
        assert!(
            problems(&config)[0].starts_with("not valid JSON ("),
            "{:?}",
            problems(&config)
        );
    }
    let top = loaded(arrays(DEEP), 8);
    assert_eq!(problems(&top), ["must be a JSON object, got an array"]);
}

#[test]
fn many_projects_and_spellings_are_read_in_linear_time() {
    let n = 100_000;
    let mut text = String::from(r#"{"capacity":{"hostSlots":4,"projects":{"#);
    for i in 0..n {
        // Every root twice: once plain, once with a trailing slash, the second tighter.
        text.push_str(&format!(
            r#""/r/{i}":{{"slots":3}},"/r/{i}/":{{"slots":2}},"#
        ));
    }
    text.push_str(r#""/r/x":{"slots":1}}}}"#);
    let started = Instant::now();
    let config = loaded(text, 8);
    assert!(
        started.elapsed() < Duration::from_secs(20),
        "{:?}",
        started.elapsed()
    );
    assert_eq!(config.projects.len(), n + 1);
    assert!(
        config
            .projects
            .iter()
            .take(n)
            .all(|(_, slots)| *slots == 2.0)
    );
    assert_eq!(config.project_slots(Path::new("/r/7/")), Some(2));
    assert_eq!(config.note(), None);
}

#[test]
fn a_wide_invalid_value_is_quoted_whole() {
    let items = vec!["0"; 200_000].join(",");
    let config = loaded(format!(r#"{{"capacity":{{"hostSlots":[{items}]}}}}"#), 8);
    assert_eq!(
        problems(&config),
        [format!(
            "\"capacity.hostSlots\" must be a positive integer, got [{items}]"
        )]
    );
}

#[test]
fn objects_printed_as_written_and_reordered_ones_nest_in_each_other() {
    let text = r#"{"capacity":{"hostSlots":{"a":{"2":1,"1":{"c":[],"c":{}}},"b":[{"k":{}},{}],"e":{},"f":[[],{"0":0,"x":1}]}}}"#;
    let config = loaded(text, 4);
    assert_eq!(
        problems(&config),
        [
            r#""capacity.hostSlots" must be a positive integer, got {"a":{"1":{"c":{}},"2":1},"b":[{"k":{}},{}],"e":{},"f":[[],{"0":0,"x":1}]}"#
        ]
    );
}
