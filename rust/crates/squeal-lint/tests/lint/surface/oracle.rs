//! Live Node oracles on a pnpm checkout. The Rust-only CI job has no node_modules.
use super::*;
use squeal_exec::{Call, Policy, collect};
use squeal_json::{Value, array, to_string};
use std::{ffi::OsStr, path::Path, time::Duration};
fn oracle(script: &str, input: Value, expected: Value) -> bool {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    if !root.join("node_modules/tsx").is_dir() {
        eprintln!("requires pnpm install");
        return false;
    }
    let input = to_string(&input);
    let args = [
        "--import",
        "tsx",
        "--input-type=module",
        "-e",
        script,
        &input,
    ]
    .map(OsStr::new);
    let mut call = Call::new("node", &args);
    call.cwd = Some(&root);
    let policy = Policy::exec_file(Duration::from_secs(15));
    let result = collect(&call, &policy).unwrap();
    let stdout = result.output(policy.node).unwrap_or_else(|| {
        panic!(
            "Node oracle failed: {:?}: {}",
            result.ended,
            String::from_utf8_lossy(&result.stderr)
        )
    });
    assert_eq!(std::str::from_utf8(stdout).unwrap(), to_string(&expected));
    true
}
#[test]
fn format_bytes() {
    let mut inputs = vec![];
    let mut expected = vec![];
    let mut e = entry();
    let mut entries = vec![e.clone()];
    e.check.tool = LintTool::Oxlint;
    e.stale = true;
    e.change.added[0].rule = None;
    e.change.added[0].message = "\u{feff}Parsing error: Unexpected token } \n at line 3".into();
    entries.push(e.clone());
    e.change.kind = LintChangeKind::FailChanged;
    e.stale = false;
    e.findings = None;
    e.change.added = ["a", "b", "c", "d", "e", "a"]
        .into_iter()
        .map(|r| LintFinding {
            rule: Some(r.into()),
            ..entry().change.added.remove(0)
        })
        .collect();
    e.change.removed = e.change.added.clone();
    entries.push(e.clone());
    for kind in [LintChangeKind::FailToPass, LintChangeKind::Removed] {
        e.change.kind = kind;
        entries.push(e.clone());
    }
    let news = LintNews {
        entries,
        more: 1,
        summary: Some(LintSummary {
            reason: SummaryReason::Config,
            revision: 2,
            failing: 1,
            stale: 3,
        }),
        failed: Some("error...\n at a".into()),
        off: Some("not installed.\n more".into()),
    };
    let mut statuses = vec![
        LintStatus::default(),
        LintStatus {
            linting: Some(Default::default()),
            ..Default::default()
        },
    ];
    for cause in [
        LintWaitCause::Share,
        LintWaitCause::Queue,
        LintWaitCause::Ceiling,
    ] {
        for busy in [None, Some(20.5), Some(-0.5)] {
            let wait = LintCpuWait {
                since: 5,
                busy,
                limit: 18.125,
                cause,
            };
            statuses.push(LintStatus {
                counts: LintCounts {
                    files: 10,
                    failing: 1,
                    stale: 1,
                    pending: 5,
                    unknown: 1,
                    reasons: vec![("\u{feff}Oops.\nstack".into(), 1)],
                },
                since_registration: 1,
                since: Some(Since::Oldest),
                awaiting_pause: 1,
                awaiting_run: vec![("slow".into(), 2)],
                linting: Some(LintProgress {
                    done: 5,
                    total: 7,
                    cpu_wait: Some(wait),
                }),
                ..Default::default()
            });
        }
    }
    for field in ["off", "failed", "unreadable"] {
        let mut s = LintStatus::default();
        s.reasons.tools_off = vec!["other tool".into()];
        let r = match field {
            "off" => &mut s.reasons.off,
            "failed" => &mut s.reasons.failed,
            _ => &mut s.reasons.unreadable,
        };
        *r = Some("fault.\ntrace".into());
        statuses.push(s);
    }
    for (i, s) in statuses.iter().enumerate() {
        let n = if i == 0 {
            LintNews::default()
        } else {
            news.clone()
        };
        let reg = LintRegistration {
            failing: s.counts.failing,
            stale: s.counts.stale,
            linting: s.linting.clone(),
            reasons: s.reasons.clone(),
        };
        inputs.push(array![n.json(), s.json(), reg.json()]);
        expected.push(array![
            lint_lines(&n, "my command"),
            lint_title_words(&n),
            lint_status_lines(s, "my command"),
            lint_registration_line(&reg, "my command")
        ]);
    }
    oracle(
        r#"
        import * as f from './src/core/lint/surface/format.ts';
        const cmd='my command';
        process.stdout.write(JSON.stringify(JSON.parse(process.argv[1]).map(([n,s,r])=>[
            f.lintLines(n,cmd),f.lintTitleWords(n),f.lintStatusLines(s,cmd),f.lintRegistrationLine(r,cmd)
        ])));
    "#,
        inputs.into(),
        expected.into(),
    );
}
#[test]
fn live_reports_and_delivery_on_rust_written_store() -> rusqlite::Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("squeal");
    std::fs::create_dir(&dir).unwrap();
    let db = LintStore::open_scratch(&dir)?;
    keyed(&db)?;
    let c = consumer();
    register_lint(&db, &c, 0)?;
    for tool in [LintTool::Eslint, LintTool::Oxlint] {
        fail(&db, &state("src/a.ts", tool))?;
    }
    let mut unknown = state("src/B.ts", LintTool::Eslint);
    unknown.outcome = LintOutcome::Unknown;
    unknown.reason = Some("bad config".into());
    unknown.judged = None;
    let mut pending = state("src/p.ts", LintTool::Oxlint);
    pending.outcome = LintOutcome::Pending;
    pending.judged = None;
    db.upsert_states(&[unknown, pending])?;
    db.set_meta("lint-held:w:oxlint", r#"{"at":"manual","group":"lint"}"#)?;
    let bound = CodeBound::default();
    let since = Some((Since::Session, &bound));
    let paths = vec!["./src/".into(), "src/a.ts".into(), "none".into()];
    let named =
        named_lint_of(&db, "w", 5000, 3, &[], |_| true, |_| Some(b"abc".to_vec()))?.unwrap();
    assert_eq!(named_lint_waits(Some(&named)), 0);
    let news = read_lint_news(&db, &c, 5000, Some(&bound), Default::default())?
        .news
        .unwrap();
    let expected = array![
        lint_status(&db, "w", 5000, since)?.json(),
        lint_details(&db, "w", 5000, Some(&paths))?,
        lint_changed(&db, "w", since, None)?,
        lint_stop(&db, "w", true, Some(&bound))?,
        named,
        news.json()
    ];
    oracle(
        r#"
        import { openLintStore } from './src/core/lint/store/open.ts';
        import * as r from './src/core/lint/surface/report.ts';
        import { namedLintOf } from './src/core/lint/surface/named.ts';
        import { readLintNews } from './src/core/lint/surface/deliver.ts';
        const [dir,paths]=JSON.parse(process.argv[1]);
        const lint={enabled:true,blocking:true};
        const open=()=>openLintStore(dir,{lint},{create:false});
        const source={policy:()=>lint,open:()=>({lint,store:open()})};
        const c={worktreeId:'w',sessionId:'s',agentId:'a'};
        const since={scope:'session',since:0,gaps:[]};
        const db=open();
        const named=namedLintOf(db,'w',()=>true,5000,{revision:3,files:[],bytes:()=>Buffer.from('abc')});
        db.close();
        process.stdout.write(JSON.stringify([r.lintStatus(source,'w',since),r.lintDetails(source,'w',paths),
            r.lintChanged(source,'w',since),r.lintStop(source,'w',since),named,
            readLintNews(source,c,5000,()=>since).news]));
    "#,
        array![tmp.path().to_str().unwrap(), paths],
        expected,
    );
    Ok(())
}

#[test]
fn normalized_identity_and_deltas() {
    let mut values = vec![];
    let mut expected = vec![];
    for rule in [
        None,
        Some("react-hooks/exhaustive-deps"),
        Some("other"),
        Some("a|b"),
    ] {
        let msg = |n| {
            let message = format!(
                "🐈 Hook (at line {n}) change on every render. Hook (at line 42) change on every render"
            );
            LintFinding {
                rule: rule.map(Into::into),
                message: message.into(),
                ..entry().change.added.remove(0)
            }
        };
        let before = [msg(42), msg(42), msg(43)];
        let after = [msg(31), msg(41)];
        let json = |fs: &[LintFinding]| fs.iter().map(Value::from).collect::<Vec<_>>();
        let delta = match_findings(&before, &after);
        values.push(array![json(&before), json(&after)]);
        expected.push(array![
            lint_fingerprint(&before),
            lint_fingerprint(&after),
            json(&delta.added),
            json(&delta.removed)
        ]);
    }
    oracle(
        r#"
        import {lintFingerprint} from './src/core/lint/fingerprint.ts';
        import {matchFindings} from './src/core/lint/transition.ts';
        process.stdout.write(JSON.stringify(JSON.parse(process.argv[1]).map(([a,b])=>{
            const {added,removed}=matchFindings(a,b);return [lintFingerprint(a),lintFingerprint(b),added,removed];
        })));
    "#,
        values.into(),
        expected.into(),
    );
}

mod utf16;
