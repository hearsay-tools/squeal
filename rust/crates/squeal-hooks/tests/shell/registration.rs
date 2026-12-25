use super::*;

#[test]
fn ordinary_registration_reproduces_typescript_pre_shell_and_stdout_bytes() {
    let mut compared = 0;
    for line in CASES.lines().skip(1) {
        let row = parse(line).unwrap();
        let event = match row["name"].as_str().unwrap() {
            "codex/fork" => start("fork"),
            "codex/prompt" => Event::Prompt { interactive: true },
            "codex/sub-start" => Event::SubagentStart { source: None },
            "antigravity/workspace" => start("startup"),
            "antigravity/resume" => Event::PreInvocation { first: true },
            _ => continue,
        };
        let h = if row["harness"] == "codex" {
            Codex
        } else {
            Antigravity
        };
        let mut p = prepare(event);
        p.command = row["command"].as_js_str().unwrap().clone();
        p.skill = row["skill"].as_js_str().cloned();
        let text =
            registration_with_tail(h, &p, true, |_| Ok("SQUEAL · registered".into())).unwrap();
        assert_eq!(row["reply"].as_js_str().unwrap(), &text);
        let mut options = Options::new(h, p.command, |_| None);
        options.skill = p.skill;
        let mut f = Fixture {
            reply: Some(text.into()),
            ..Fixture::default()
        };
        assert_eq!(
            run(
                row["entry"].as_str().unwrap(),
                row["stdin"].as_str().unwrap(),
                &options,
                &mut f
            ),
            0
        );
        assert_eq!(f.stdout, row["stdout"].as_str().unwrap().as_bytes());
        compared += 1;
    }
    assert_eq!(compared, 5);
}

fn failures(n: usize) -> Vec<header::Failure> {
    (0..n)
        .map(|i| {
            let check = object! {"kind"=>"file", "project"=>"", "testPath"=>format!("file{i}.ts")};
            let raw = object! {
                "check"=>check, "validity"=>"current", "observedAt"=>3,
                "summary"=>"x".repeat(300), "location"=>Value::Null
            };
            header::Failure::decode(&raw, "failure").unwrap()
        })
        .collect()
}

fn report(p: &Prepare, n: usize, max: usize) -> Result<JsString, RenderError> {
    let h = header::Header::decode(&object! {"revision"=>3}, true).unwrap();
    let report = header::Registration {
        header: &h,
        known: &failures(n),
        more: Default::default(),
        worktree: &"w".into(),
        now: 90_000.,
        code: None,
        lint: None,
        ignored_config: &[],
    };
    let display = header::Display {
        command: &p.command,
        zone: &squeal_text::zone::UTC,
    };
    report.render_complete(&display, max)
}

#[test]
fn a_real_report_discloses_omissions_and_keeps_both_commands_before_the_skill() {
    let p = prepare(start("startup"));
    let render = |max| report(&p, 32, max);
    let shared = header::with_tail(Codex, &p.command, true, render);
    let cut = emit(Codex, &p, "session-start", shared);
    assert!(cut.contains("SQUEAL · cut to fit"));
    assert!(!cut.contains("Not shown:"));
    let text = registration_with_tail(Codex, &p, true, render);
    let intact = emit(Codex, &p, "session-start", text);
    assert!(intact.encode_utf16().count() <= 8000);
    assert!(!intact.contains("cut to fit"));
    let mut rest = intact.as_str();
    for paragraph in [
        "Known failures: 32",
        "FAIL  file0.ts",
        "Not shown: ",
        "`'📦/cli' status` lists every known failure.",
        "Full output: '📦/cli' why 'file0.ts (file-level)'",
        "Squeal's skill",
        header::OPENING,
    ] {
        rest = rest
            .split_once(paragraph)
            .unwrap_or_else(|| panic!("missing {paragraph}"))
            .1;
    }
}

#[test]
fn an_impossible_remedy_is_not_a_cut_and_accepted_registration() {
    let mut p = prepare(start("startup"));
    p.command = "📦".repeat(4096).into();
    let result = registration_with_tail(Codex, &p, true, |max| report(&p, 1, max));
    assert!(matches!(result, Err(RenderError::Incomplete)));
    assert!(emit(Codex, &p, "session-start", result).is_empty());
}

#[test]
fn first_stop_brief_keeps_the_standard_scope_and_exact_shell_words_on_stdout() {
    use squeal_json::array;
    let command = "'/📦/a b'";
    let d = header::Display {
        command: &command.into(),
        zone: &squeal_text::zone::UTC,
    };
    let mut known = failures(1);
    known[0].check = squeal_text::check::CheckId::Test {
        project: "".into(),
        test_path: "x.ts".into(),
        full_name: "it's 🌍".into(),
    };
    let name = "🌍".repeat(3742);
    let h = header::Header::decode(&object! {
        "revision"=>3, "testFileCounts"=>object!{"current"=>1, "pending"=>0, "stale"=>0, "unknown"=>1},
        "groupTiers"=>array![object!{
            "name"=>name.clone(), "at"=>"manual", "quietMs"=>0, "after"=>array![],
            "testFiles"=>1, "current"=>0, "currentAt"=>Value::Null,
            "notRun"=>1, "pending"=>0, "activity"=>Value::Null
        }]
    }, true).unwrap();
    let report = header::Registration {
        header: &h,
        known: &known,
        more: Default::default(),
        worktree: &"w".into(),
        now: 90_000.,
        code: None,
        lint: None,
        ignored_config: &[],
    };
    let policy = header::full_suite_reason(&h, d.command, false);
    let news = report
        .render_complete(&d, 8000 - policy.len_utf16() - 2)
        .unwrap();
    let text = news.as_str().unwrap();
    assert!(text.contains(
        "Known failures: 1 (1 test); 1/2 test files current (run on the files as they are now)."
    ));
    assert!(!text.contains("workspace not confirmed"));
    assert!(text.contains(&format!("`{command} run {name} --wait 60000`")));
    assert!(text.contains(&format!(
        "Omitted failures: 1 (1 test).\n\nSee `{command} status`."
    )));
    assert!(text.ends_with(&format!("Full output: {command} why 'x.ts > it'\\''s 🌍'")));
    assert!(matches!(
        report.render_complete(&d, news.len_utf16() - 1),
        Err(RenderError::Incomplete)
    ));
    let reason = format!("{}\n\n{text}", policy.as_str().unwrap());
    let options = Options::new(Codex, d.command.clone(), |_| None);
    let mut f = Fixture {
        reply: Some(object! {"block"=>reason.clone()}),
        ..Fixture::default()
    };
    let input = concat!(
        r#"{"cwd":"/repo","#,
        r#""session_id":"s","#,
        r#""hook_event_name":"Stop"}"#,
    );
    assert_eq!(run("stop", input, &options, &mut f), 0);
    assert!(f.stderr.is_empty());
    assert_eq!(
        f.stdout,
        to_string(&object! {"decision"=>"block", "reason"=>reason}).as_bytes()
    );
}
