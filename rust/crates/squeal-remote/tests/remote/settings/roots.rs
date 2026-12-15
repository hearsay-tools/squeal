use super::*;

#[test]
fn dot_segments_precede_symlink_resolution_and_last_value_wins_in_place() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a");
    let b = tmp.path().join("b");
    fs::create_dir(&a).unwrap();
    fs::create_dir_all(b.join("x")).unwrap();
    symlink("../b/x", a.join("j")).unwrap();
    let a_name = a.display();
    for (first, last) in [
        (r#"{"target":"old"}"#, r#"{"target":"box"}"#),
        (r#"{"stack":["old"]}"#, r#"{"stack":["box"]}"#),
    ] {
        let settings = parse_settings(&format!(
            r#"{{"repositories":{{"{a_name}":{first},"x":{first},"{a_name}/j/..":{last}}},"pools":{{"old":{{"target":"old"}},"box":{{"target":"box"}}}}}}"#
        ));
        let label = |root: &Path| {
            settings
                .stack_for(root, tmp.path())
                .map(|(_, s)| s.pools[0].lane().unwrap().label().to_string())
        };
        assert_eq!(label(&a).as_deref(), Some("box"));
        assert_eq!(label(&a.join("j/..")).as_deref(), Some("box"));
        assert_eq!(label(&b), None);
        let keys: Vec<_> = settings
            .repositories
            .iter()
            .map(|(k, _)| k)
            .chain(settings.stacks.iter().map(|(k, _)| k))
            .collect();
        assert_eq!(keys[0], normalize(&a).as_str());
        assert_eq!(keys[1], "x");
        assert_eq!(
            settings.repositories.iter().len() + settings.stacks.iter().len(),
            2
        );
    }
}

#[test]
fn lone_surrogate_does_not_match_replacement_in_paths_or_git_urls() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("foo�");
    let dir = tmp.path().display();
    for entry in [r#"{"target":"wrong"}"#, r#"{"stack":["wrong"]}"#] {
        let s = parse_settings(&format!(
            r#"{{"repositories":{{"{dir}/foo\ud800":{entry},"url:�":{{"target":"right"}},"url:\ud800":{entry}}},"pools":{{"wrong":{{"target":"wrong"}}}}}}"#
        ));
        assert!(s.stack_for(&root, tmp.path()).is_none());
        assert!(s.remote_lane_for(&root, tmp.path()).is_none());
        fs::write(tmp.path().join("config"), "[remote]\nurl = url:�").unwrap();
        assert_eq!(s.stack_for(&root, tmp.path()).unwrap().0, "url:�");
        assert_eq!(
            s.remote_lane_for(&root, tmp.path()).unwrap().1.label(),
            "right"
        );
        assert_eq!(s.stacks.iter().len() + s.repositories.iter().len(), 3);
        fs::remove_file(tmp.path().join("config")).unwrap();
    }
}

#[test]
fn exact_url_fallback_selects_the_right_stack_in_either_order() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(
        tmp.path().join("config"),
        "[remote]\nurl = unknown\nurl = url:�",
    )
    .unwrap();
    let replacement = r#""url:�":{"stack":["here"]}"#;
    let surrogate = r#""url:\ud800":{"stack":["there"]}"#;
    for (a, b) in [(replacement, surrogate), (surrogate, replacement)] {
        let s = parse_settings(&format!(
            r#"{{"repositories":{{{a},{b}}},"pools":{{"here":{{"provider":"local"}},"there":{{"target":"box"}}}}}}"#
        ));
        let (key, stack) = s.stack_for(tmp.path(), tmp.path()).unwrap();
        assert_eq!(key, "url:�");
        assert!(stack.pools[0].is_local());
        let raw = squeal_json::parse(r#""url:\ud800""#).unwrap();
        assert_eq!(
            s.stacks.get(raw.as_js_str().unwrap()).unwrap().pools[0].name(),
            Some("there")
        );
    }
}

#[test]
fn surrogate_repository_keys_follow_links_like_live_node() {
    use std::process::Command;
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    let a = dir.join("a");
    let b = dir.join("b");
    let replacement = a.join("foo�");
    fs::create_dir(&a).unwrap();
    fs::create_dir(&b).unwrap();
    fs::write(dir.join("config"), "[remote]\nurl = fallback\n").unwrap();
    let key = format!(r#"{}/a/unused/../foo\ud800"#, dir.display());
    for state in ["missing", "directory", "link"] {
        if state == "directory" {
            fs::create_dir(&replacement).unwrap();
        }
        if state == "link" {
            fs::remove_dir(&replacement).unwrap();
            symlink("../b", &replacement).unwrap();
        }
        let root = if state == "link" { &b } else { &replacement };
        // Ask Node once per filesystem state. JSON carries the exact lone surrogate
        // across the argv boundary, which would otherwise replace it with U+FFFD.
        let result = Command::new("node")
            .args([
                "-e",
                r#"
                const {realpathSync} = require('node:fs');
                const {resolve} = require('node:path');
                function normalize(s) {
                    try { return realpathSync(s); } catch { return resolve(s); }
                }
                const key = normalize(JSON.parse(process.argv[1]));
                const root = normalize(process.argv[2]);
                process.stdout.write(JSON.stringify({key, root}));
            "#,
            ])
            .arg(format!(r#""{key}""#))
            .arg(root)
            .output();
        if matches!(&result, Err(e) if e.kind()==std::io::ErrorKind::NotFound) {
            return;
        }
        let result = result.unwrap();
        assert!(result.status.success());
        let node = squeal_json::parse(std::str::from_utf8(&result.stdout).unwrap()).unwrap();
        let node_key = node["key"].as_js_str().unwrap();
        let aliases = node["root"] == node["key"];
        assert_eq!(aliases, state == "link");
        assert_eq!(node["root"], normalize(root).as_str());
        for named in [false, true] {
            let entry = |key: &str, name: &str| {
                if named {
                    format!(r#""{key}":{{"stack":["{name}"]}}"#)
                } else {
                    format!(r#""{key}":{{"target":"{name}"}}"#)
                }
            };
            let js = entry(&key, "box");
            let literal = entry(root.to_str().unwrap(), "other");
            let url = entry("fallback", "old");
            for (entries, expected) in [
                (format!("{js},{url}"), if aliases { "box" } else { "old" }),
                (format!("{url},{js}"), if aliases { "box" } else { "old" }),
                (format!("{js},{literal},{url}"), "other"),
                (
                    format!("{literal},{js},{url}"),
                    if aliases { "box" } else { "other" },
                ),
            ] {
                let input = format!(
                    r#"{{"repositories":{{{entries}}},"pools":{{"box":{{"target":"box"}},"old":{{"target":"old"}},"other":{{"target":"other"}}}}}}"#
                );
                let s = parse_settings(&input);
                assert!(s.problems.is_empty());
                if named {
                    assert!(s.stacks.get(node_key).is_some());
                } else {
                    assert!(s.repositories.get(node_key).is_some());
                }
                let (_, stack) = s.stack_for(root, dir).unwrap();
                assert_eq!(
                    stack.pools[0].lane().unwrap().label(),
                    expected,
                    "{state}: {entries}"
                );
                if !named {
                    assert_eq!(
                        s.remote_lane_for(root, dir).unwrap().1.label(),
                        expected,
                        "{state}: {entries}"
                    );
                }
            }
        }
    }
}
