use super::*;

#[test]
#[ignore = "requires paired Node executables"]
fn unchanged_hook_passes() {
    use std::os::unix::fs::PermissionsExt;
    let c = Case::configure(
        Harness::ClaudeCode,
        r#""interrupt":{"onRegression":true},"stop":{"waitMs":0},"lint":{"enabled":false}"#,
        "import test from 'node:test';test('ok',()=>{});",
        |s| {
            s.git = s.root.parent().unwrap().join("git");
            fs::write(
                &s.git,
                "#!/bin/sh\necho \"$*\" >> \"${0%/*}/calls\"\nexec /usr/bin/git \"$@\"\n",
            )
            .unwrap();
            fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
            crate::common::git(&s.root, &["add", "."]);
        },
    );
    c.handle().evidence(end()).unwrap();
    c.wait_code();
    c.open("main");
    c.act("main", settlement::Action::Prompt);
    if let Reply::Answer {
        report: Some(id), ..
    } = c.request(stop("main", Event::PostToolBatch { edited: false }))
    {
        c.vote("main", id, true);
    }
    let log = c.f.settings.git.with_file_name("calls");
    let mut counts = vec![];
    for (event, limit) in [
        // With nothing to tell these two do not look at the disk (032-577, 032-634).
        (
            Event::Before {
                tool: "Edit".into(),
                command: None,
                cwd: c.f.settings.root.to_str().unwrap().into(),
                stays: false,
            },
            0,
        ),
        (Event::PostToolBatch { edited: false }, 0),
        // Once, before its news. Its end is of the same evidence (032-1066).
        (
            Event::Stop {
                active: false,
                guarded: false,
            },
            1,
        ),
    ] {
        fs::write(&log, "").unwrap();
        let start = std::time::Instant::now();
        let reply = c.request(stop("main", event));
        let calls = fs::read_to_string(&log).unwrap();
        assert!(matches!(
            reply,
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        ));
        eprintln!("unchanged hook: {:?}", start.elapsed());
        counts.push((
            calls.matches("--porcelain=v2").count(),
            calls.matches("ls-files -z --cached --others").count(),
            limit,
        ));
    }
    assert!(
        counts
            .iter()
            .all(|&(passes, lists, limit)| passes == limit && lists == 0),
        "{counts:?}"
    );
}
