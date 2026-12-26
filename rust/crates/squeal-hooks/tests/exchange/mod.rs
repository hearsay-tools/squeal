use squeal_hooks::*;

#[test]
fn verdict_needs_exact_report_and_boolean() {
    let token = "0123456789abcdef0123456789abcdef";
    let value = squeal_json::parse(&format!(
        r#"[1,"pi","s","main",["verdict","r{token}",false]]"#
    ))
    .unwrap();
    let call = Hook::decode(&value).unwrap();
    assert_eq!(call.encode().unwrap(), value);
    assert!(matches!(
        call.action,
        Action::Verdict {
            accepted: false,
            ..
        }
    ));
}

#[test]
fn no_partial_or_cross_purpose_continuations() {
    for action in [
        r#"["verdict",true]"#,
        r#"["verdict",null,true]"#,
        r#"["verdict","w00000000000000000000000000000000",true]"#,
        r#"["verdict","r00000000000000000000000000000000",1]"#,
        r#"["poll","r00000000000000000000000000000000"]"#,
        r#"["cancel","w00000000000000000000000000000000",false]"#,
        r#"["cancel","w0000000000000000000000000000000G"]"#,
        r#"["poll",""]"#,
    ] {
        let v = squeal_json::parse(&format!(r#"[1,"pi","s","main",{action}]"#)).unwrap();
        assert!(Hook::decode(&v).is_err());
    }
}

#[test]
fn pre_engine_is_not_an_unpinned_engine_request() {
    for (a, lifecycle) in [
        (r#"["open",null,["start","resume"]]"#, true),
        (r#"["endSession",null]"#, true),
        (
            r#"["prepare",null,1,null,"squeal",null,["stop",false,false]]"#,
            false,
        ),
        (r#"["poll","w0123456789abcdef0123456789abcdef"]"#, false),
    ] {
        let v = squeal_json::parse(&format!(r#"[1,"codex","s","main",{a}]"#)).unwrap();
        assert_eq!(Hook::decode_lifecycle(&v).is_ok(), lifecycle);
        assert_eq!(Hook::decode(&v).is_ok(), !lifecycle);
    }
}

use squeal_json::{Value, array, parse, to_string};

fn prepare(h: &str, agent: &str, event: Value) -> Value {
    array![
        1,
        h,
        "s",
        agent,
        array![
            "prepare",
            Value::Null,
            123,
            array![42, 12, "pid:[123]"],
            "squeal",
            Value::Null,
            event
        ]
    ]
}

fn check(v: Value) {
    let encoded = Hook::decode(&v).unwrap().encode().unwrap();
    assert_eq!(to_string(&encoded), to_string(&v));
}

#[test]
fn all_entry_families_round_trip_through_d9() {
    for (h, a, events) in [
        (
            "claude-code",
            "main",
            r#"[["start",null],["prompt",false],["postToolBatch",true],["wait",3540000],["stop",true,false],["stopSlow",false],["endTurn",7]]"#,
        ),
        (
            "claude-code",
            "child",
            r#"[["subagentStart",null],["subagentStop",false,true],["before","Edit",null,"/w"],["before","Bash","x","/w/."]]"#,
        ),
        (
            "codex",
            "main",
            r#"[["start","clear"],["prompt",true],["before","Bash","x\ud800","/w"],["postToolUse"],["stop",true,false],["stopSlow",false],["interrupt"]]"#,
        ),
        (
            "codex",
            "child",
            r#"[["subagentStart",null],["subagentStop",true,false]]"#,
        ),
        (
            "antigravity",
            "main",
            r#"[["start","startup"],["preInvocation",false],["preInvocation",true],["before","run_command","pwd","/w/sub"],["stop",true,true],["stopSlow",true]]"#,
        ),
        (
            "pi",
            "main",
            r#"[["start","reload"],["run"],["before","bash","","/w"],["boundary",true,false],["settle"],["endTurn",false],["wait",1],["ping"]]"#,
        ),
        (
            "opencode",
            "main",
            r#"[["register"],["prompt",true],["before","write",null,"/w"],["after","write",true],["stop",false,false],["endTurn",true],["wait",3540000],["ping"]]"#,
        ),
    ] {
        let Value::Array(events) = parse(events).unwrap() else {
            unreachable!()
        };
        for e in events {
            check(prepare(h, a, e));
        }
    }
    check(parse(r#"[1,"codex","s\ud800","a",["prepare","g0123456789abcdef0123456789abcdef",0,[42],"cli","/skill",["before","Bash","x\udfff","/w"]]]"#).unwrap());
    for verb in ["poll", "cancel"] {
        check(array![
            1,
            "pi",
            "s",
            "main",
            array![verb, "w0123456789abcdef0123456789abcdef"]
        ]);
    }
}

#[test]
fn lifecycle_is_scoped_to_consumer_or_session() {
    for raw in [
        r#"[1,"pi","s","main",["open",[42],["start","resume"]]]"#,
        r#"[1,"opencode","s","child",["open",null,["register"]]]"#,
        r#"[1,"pi","s","main",["open",null,["inTurn",true]]]"#,
        r#"[1,"opencode","s","child",["endConsumer","g0123456789abcdef0123456789abcdef"]]"#,
        r#"[1,"claude-code","s","main",["endSession",null]]"#,
    ] {
        let v = parse(raw).unwrap();
        assert_eq!(
            to_string(&Hook::decode_lifecycle(&v).unwrap().encode().unwrap()),
            raw
        );
        assert!(Hook::decode(&v).is_err());
    }
}

#[test]
fn input_is_never_an_open_dictionary_or_a_decision() {
    for raw in [
        r#"[2,"pi","s","main",["cancel","w0123456789abcdef0123456789abcdef"]]"#,
        r#"[1,"pi","s","main",["prepare",null,1,[0],"cli",null,["run"]]]"#,
        r#"[1,"pi","s","main",["prepare",null,1,[1,3],"cli",null,["run"]]]"#,
        r#"[1,"pi","s","main",["prepare",null,1.1,null,"cli",null,["run"]]]"#,
        r#"[1,"pi","s","main",["prepare",null,1,null,"cli",null,["run"],{"current":true}]]"#,
        r#"[1,"pi","s","main",["open",null,["register"]]]"#,
        r#"[1,"opencode","s","child",["endSession",null]]"#,
        r#"[1,"opencode","s","main",["open",null,["register"],"/db"]]"#,
        r#"[1,"pi","s\na","main",["endSession",null]]"#,
        r#"[1,"pi","","main",["endSession",null]]"#,
    ] {
        let v = parse(raw).unwrap();
        assert!(Hook::decode(&v).is_err() && Hook::decode_lifecycle(&v).is_err());
    }
    for raw in [
        r#"["sql","SELECT 1"]"#,
        r#"["deny","reason"]"#,
        r#"["current",true]"#,
        r#"["after","write",true]"#,
        r#"["before","write","test","/w"]"#,
        r#"["settle",false]"#,
        r#"["boundary",[],false]"#,
        r#"["wait",0]"#,
        r#"["wait",3540001]"#,
        r#"["wait",1.1]"#,
    ] {
        assert!(Hook::decode(&prepare("pi", "main", parse(raw).unwrap())).is_err());
    }
}

#[test]
fn field_and_encoded_size_limits_apply_in_both_directions() {
    let event = |s: String| array!["before", "bash", s, "/w"];
    check(prepare("pi", "main", event("😀".repeat(65536 / 2))));
    check(prepare("pi", "main", event("x".repeat(131072))));
    let mut call = Hook::decode(&prepare("pi", "main", event(String::new()))).unwrap();
    for s in ["x".repeat(131073), "\u{1}".repeat(32768)] {
        assert!(matches!(
            Hook::decode(&prepare("pi", "main", event(s.clone()))),
            Err(Error::TooLarge)
        ));
        let Action::Prepare(p) = &mut call.action else {
            unreachable!()
        };
        p.event = Event::Before {
            tool: "bash".into(),
            command: Some(s.into()),
            cwd: "/w".into(),
            stays: false,
        };
        assert_eq!(call.encode(), Err(Error::TooLarge));
    }
}

#[test]
fn traits_are_local_and_tools_do_not_overlap() {
    use Harness::*;
    for (h, recorded, shell) in [
        (ClaudeCode, Some(true), "Bash"),
        (Codex, Some(true), "Bash"),
        (Antigravity, Some(false), "run_command"),
        (Pi, None, "bash"),
        (OpenCode, None, "bash"),
    ] {
        let t = h.traits();
        assert_eq!(
            t.waiting_stop,
            recorded.map(|recorded| WaitingStop {
                record_key: h.name(),
                recorded
            })
        );
        assert_eq!(t.shell_tool, shell);
        assert_eq!(t.registration_primer, recorded.is_some());
        assert_eq!(t.skill, h != OpenCode);
        assert_eq!(t.before_every_call, h != Pi);
        assert!(
            t.edit_tools
                .iter()
                .all(|tool| !t.read_only_tools.contains(tool))
        );
    }
}

/// 032-900: a daemon from before `stays` has the hook of a newer build beside
/// it. Its rules: four fields, and the folder of the tool as it is on the disk.
#[test]
fn an_older_daemon_reads_a_command_that_stays() {
    let folder = std::env::temp_dir().canonicalize().unwrap();
    let folder = folder.to_str().unwrap();
    let long = format!("/{}", "x".repeat(4094));
    for (cwd, known) in [(folder, true), ("/", true), (long.as_str(), false)] {
        for stays in [false, true] {
            let old = array!["before", "Bash", "x", "/w"];
            let mut hook = Hook::decode(&prepare("claude-code", "child", old)).unwrap();
            let Action::Prepare(p) = &mut hook.action else {
                unreachable!()
            };
            p.event = Event::Before {
                tool: "Bash".into(),
                command: Some("x".into()),
                cwd: cwd.into(),
                stays,
            };
            let sent = hook.encode().unwrap();
            let event = sent[4][6].as_array().unwrap();
            let [tag, tool, command, dir] = &event[..] else {
                panic!("an older daemon refuses {event:?}")
            };
            assert!(*tag == "before" && *tool == "Bash" && *command == "x");
            let dir = dir.as_str().unwrap();
            assert!(dir.len() <= 4096 && (stays || dir == cwd));
            if known {
                assert_eq!(
                    std::path::Path::new(dir).canonicalize().unwrap().to_str(),
                    Some(cwd)
                );
            }
            let Action::Prepare(p) = Hook::decode(&sent).unwrap().action else {
                unreachable!()
            };
            // One too long for the mark goes without it.
            assert!(
                matches!(p.event, Event::Before { cwd: c, stays: s, .. } if c == cwd && s == (stays && known))
            );
        }
    }
}
