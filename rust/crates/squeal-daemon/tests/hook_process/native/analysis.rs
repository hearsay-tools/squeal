//! No synthetic producer rows: native launch, real validators, and acknowledged hook delivery.
use super::*;
use std::{fs, os::unix::fs::symlink, path::Path};

fn hook(pair: &Pair<'_>, entry: &str, input: Value) -> String {
    let answer = pair.native(0, Codex, entry, input, Capture).finish();
    assert_eq!((answer.code, answer.err.as_str()), (0, ""));
    answer.out.unwrap()
}

fn loopback(tool: &str, at: &str) {
    fixture::with_analysis(|pair| {
        let root = &pair.roots[0].path;
        let file = root.join("subject.js");
        let complexity = tool == "complexity";
        let kind = if complexity {
            StoreKind::Code
        } else {
            StoreKind::Lint
        };
        let side = if complexity { "code" } else { "lint" };
        fs::write(&file, "export function score(x){return x}").unwrap();
        fs::write(root.join("package.json"), "{}").unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        let config = root.join("squeal.config.json");
        let mut policy = squeal_json::parse(&fs::read_to_string(&config).unwrap()).unwrap();
        let Value::Object(ref mut p) = policy else {
            unreachable!()
        };
        p.insert(
            "complexity",
            object! {"enabled"=>complexity,"threshold"=>2,"include"=>array!["subject.js"]},
        );
        if !complexity {
            let package = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../node_modules")
                .join(tool);
            symlink(
                package.canonicalize().unwrap(),
                root.join("node_modules").join(tool),
            )
            .unwrap();
            p.insert(
                "lint",
                object! {"enabled"=>true,"tools"=>array![tool],"include"=>array!["subject.js"]},
            );
            p.insert(
                "checks",
                array![object! {"name"=>"style","lint"=>array![tool],"at"=>at}],
            );
            if tool == "eslint" {
                fs::write(root.join("eslint.config.mjs"), "if (process.execPath !== process.env.LIVE_NODE) throw Error('wrong Node'); export default [{rules:{'no-debugger':'error'}}];").unwrap();
            } else {
                fs::write(
                    root.join(".oxlintrc.json"),
                    r#"{"rules":{"no-debugger":"error"}}"#,
                )
                .unwrap();
            }
        }
        fs::write(config, to_string(&policy)).unwrap();
        let d = empty_start(pair);
        let settled = |rev: i64, outcome: Option<&str>| {
            let status = pair.roots[0].until(&d.server, |v| {
                let a = &v["observation"][side];
                assert_ne!(a["problem"].as_bool(), Some(true), "{v:?}");
                a["revision"] == rev && a["pending"].as_bool() == Some(false)
            });
            assert_eq!(
                status["observation"][side]["fail"],
                i64::from(outcome == Some("fail"))
            );
            if complexity {
                assert_eq!(
                    status["observation"][side]["measures"]["complexity"],
                    i64::from(outcome == Some("fail"))
                );
            }
            let rows = writer::snapshot(pair.scratch, kind, |tx| {
                let sql = if complexity {
                    "SELECT outcome FROM states s JOIN checks c ON c.id=s.check_id WHERE c.path='subject.js' AND s.measure=?"
                } else {
                    "SELECT outcome FROM states s JOIN checks c ON c.id=s.check_id WHERE c.path='subject.js' AND c.tool=? AND s.stale=0"
                };
                tx.prepare(sql)?
                    .query_map([tool], |r| r.get::<_,String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()
            }).unwrap();
            assert_eq!(rows, outcome.into_iter().collect::<Vec<_>>(), "{status:?}");
        };
        settled(0, Some("pass"));
        let input = inputs::event(X.session, "UserPromptSubmit", pair.roots[0].name());
        assert!(hook(pair, "user-prompt-submit", input).contains("registered"));
        let post = || {
            let (entry, _, input) = X.post_input(pair);
            hook(pair, entry, input)
        };
        fs::write(
            &file,
            if complexity {
                "export function score(x){if(x) return 1; if(!x) return 2; return 3}"
            } else {
                "debugger;"
            },
        )
        .unwrap();
        if at == "pause" {
            // A live consumer is in a turn, so pause cannot run yet. Its
            // silent Stop wakes the lane before the periodic recheck.
            let waiting = pair.roots[0].until(&d.server, |v| {
                let a = &v["observation"][side];
                a["revision"] == 1 && a["pending"].as_bool() == Some(true) && !a["wakeAt"].is_null()
            });
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64;
            assert!(waiting["observation"][side]["wakeAt"].as_i64().unwrap() > now + 5000);
            let stop = inputs::event(X.session, "Stop", pair.roots[0].name());
            assert_eq!(hook(pair, "stop", stop), "");
            settled(1, Some("fail"));
            let completed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64;
            assert!(completed < waiting["observation"][side]["wakeAt"].as_i64().unwrap());
            pair.shutdown(d);
            return;
        }
        settled(1, Some("fail"));
        let news = post();
        assert!(
            news.contains("subject.js")
                && news.contains(if complexity { "score" } else { "no-debugger" }),
            "{news}"
        );
        assert!(!post().contains("subject.js"));
        fs::write(&file, "export function score(x){return x + 1}").unwrap();
        settled(2, Some("pass"));
        let clear = post();
        assert!(
            clear.contains("PASS") || clear.contains("clear") || clear.contains("fixed"),
            "{clear}"
        );
        assert!(!post().contains("subject.js"));
        fs::remove_file(file).unwrap();
        settled(3, None);
        pair.unregister(&d, 0);
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs paired Node pins, pnpm install and Linux subreaper"]
fn oxlint() {
    loopback("oxlint", "edit");
}
#[test]
#[ignore = "needs paired Node pins, pnpm install and Linux subreaper"]
fn eslint() {
    loopback("eslint", "edit");
}
#[test]
#[ignore = "needs paired Node pins and Linux subreaper"]
fn complexity() {
    loopback("complexity", "edit");
}

#[test]
#[ignore = "needs paired Node pins, pnpm install and Linux subreaper"]
fn pause_waits_for_the_turn_to_end() {
    loopback("oxlint", "pause");
}

#[test]
#[ignore = "needs paired Node pins, pnpm install and Linux subreaper"]
fn live_crap() {
    fixture::with_analysis(|pair| {
        let root = pair.roots[0].path.clone();
        let source = root.join("subject.js");
        let tests = root.join("x.test.mjs");
        let test = |calls: &str| {
            format!(
                r#"
            import {{it}} from 'vitest';
            import {{score}} from './subject.js';
            import {{existsSync}} from 'node:fs';
            it('covers', async () => {{
                if (process.execPath !== process.env.LIVE_NODE) throw Error('wrong Node');
                {calls}
            }});
        "#
            )
        };
        fs::write(&source, "export function score(x){return x}").unwrap();
        fs::write(&tests, test("score(0)")).unwrap();
        fs::write(
            root.join("package.json"),
            r#"{"type":"module","devDependencies":{"vitest":"*"}}"#,
        )
        .unwrap();
        fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
        fs::write(root.join("node_modules/.package-lock.json"), "{}").unwrap();
        symlink(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../../node_modules/vitest")
                .canonicalize()
                .unwrap(),
            root.join("node_modules/vitest"),
        )
        .unwrap();
        fs::write(
            root.join("squeal.config.json"),
            r#"{
            "baseline":{"onStart":"lookup-then-run-missing"},"observe":{"runtimeInputs":false},
            "coverage":{"enabled":true,"untested":false},"lint":{"enabled":false},
            "complexity":{"enabled":true,"threshold":20,"include":["subject.js"]},
            "crap":{"enabled":true,"threshold":6}
        }"#,
        )
        .unwrap();
        let mut call = pair.native(0, Codex, "session-start", start(pair, "startup"), Capture);
        pair.launcher.wait(1, &mut call);
        pair.launcher.release();
        assert_eq!(call.finish().code, 0);
        let d = pair.connect(1, 0);
        let settled = |rev: i64, outcome: &str| {
            let status = pair.roots[0].until(&d.server, |v| {
                let a = &v["observation"]["code"];
                a["revision"] == rev && a["pending"].as_bool()==Some(false)
                    && a["measures"]["crap"] == i64::from(outcome == "fail")
                    && v["observation"]["coverage"]["pending"].as_bool()==Some(false)
                    && v["files"][0]["current"].as_bool()==Some(true)
                    && writer::snapshot(pair.scratch, StoreKind::Code, |tx| tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM states s JOIN checks c ON c.id=s.check_id WHERE c.path='subject.js' AND s.measure='crap' AND s.outcome=?) AND EXISTS(SELECT 1 FROM coverage WHERE result_key=? AND provider_version=4) AND EXISTS(SELECT 1 FROM coverage_parts)",
                        [outcome,v["files"][0]["key"].as_str().unwrap()], |r|r.get::<_,bool>(0))).unwrap()
            });
            let mapped = &status["observation"]["coverage"];
            assert_eq!(mapped["drops"], 0, "{status:?}");
            assert_eq!(mapped["helpers"], rev + 1);
            assert_eq!(mapped["commits"], rev + 1);
            assert_eq!(status["files"][0]["known"]["fail"], 0, "{status:?}");
            assert_eq!(
                status["observation"]["code"]["measures"]["crap"],
                i64::from(outcome == "fail")
            );
            status["files"][0]["key"].clone()
        };
        settled(0, "pass");
        let input = inputs::event(X.session, "UserPromptSubmit", pair.roots[0].name());
        assert!(hook(pair, "user-prompt-submit", input).contains("registered"));
        let post = || {
            let (entry, _, input) = X.post_input(pair);
            hook(pair, entry, input)
        };
        fs::write(&source, "export function score(x){\nif(x===0)return 0;\nif(x===1)return 1;\nif(x===2)return 2;\nif(x===3)return 3;\nreturn 4;\n}").unwrap();
        let fail = settled(1, "fail");
        let news = post();
        assert!(news.contains("CRAP") && news.contains("score"), "{news}");
        assert!(!post().contains("subject.js"));
        fs::write(tests,test("while (!existsSync('../release')) await new Promise(r=>setTimeout(r,10)); for(let x=0;x<=4;x++) score(x);")).unwrap();
        pair.roots[0].until(&d.server, |v| {
            v["observation"]["code"]["revision"] == 2
                && v["observation"]["executing"].as_bool() == Some(true)
                && v["observation"]["coverage"]["commits"] == 2
        });
        fs::write(root.join("../release"), "").unwrap();
        assert_ne!(fail, settled(2, "pass"));
        let clear = post();
        assert!(clear.contains("PASS") || clear.contains("clear"), "{clear}");
        assert!(!post().contains("subject.js"));
        pair.unregister(&d, 0);
        pair.shutdown(d);
    });
}
