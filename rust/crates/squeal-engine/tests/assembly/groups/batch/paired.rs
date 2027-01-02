use super::*;

#[path = "paired/setup_file.rs"]
mod setup_file;

fn test(name: &str) -> String {
    format!(
        r#"import {{it}} from 'vitest';
import {{existsSync,writeFileSync}} from 'node:fs';
it('{name}', {{timeout:30000}}, async () => {{
    writeFileSync('../{name}.entered',process.env.VARIANT ?? '');
    while (existsSync('../{name}.gate')) await new Promise(done => setTimeout(done, 10));
    if ('{name}' === 'b' && process.env.VARIANT === 'warm') throw Error('warm');
}});"#
    )
}

fn status(e: &WorktreeEngine, path: &str) -> squeal_engine::assembly::FileStatus {
    e.status()
        .files
        .into_iter()
        .find(|f| f.file.path == path)
        .unwrap()
}

fn pair(t: &Scratch) -> WorktreeEngine {
    start(t, false, None)
}

fn wrap(t: &Scratch, reg: &mut Registration) {
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    let prefix = squeal_json::Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("wrap.mjs");
    // Inject only at the runner boundary, after dispatch. No watch hint
    // exposes a recreated adapter or a crash to the owner.
    let wrapper = r#"
import {existsSync,writeFileSync} from 'node:fs';
process.on('exit', () => writeFileSync(`../exit.${process.pid}`, ''));
let ran;
const write = process.stdout.write.bind(process.stdout);
process.stdout.write = (chunk, ...rest) => {
    const line = String(chunk);
    if (line.startsWith(prefix)) {
        const frame = JSON.parse(line.slice(prefix.length));
        if (frame.r?.completedFiles) ran = frame.r.completedFiles[0]?.path;
        if (ran && frame.r?.[0]?.runnerName && existsSync('../env')) {
            frame.r[0].adapterVersion += '-unkeyed';
        } else if (ran === 'b.test.mjs' && frame.r?.[0]?.runnerName && existsSync('../malformed')) {
            frame.r[0].runnerName = null;
        } else if (ran === 'b.test.mjs' && frame.r?.recreatedProjects && existsSync('../recheck')) {
            delete frame.r;
            frame.e = {message:'recheck failed'};
        } else if (frame.r?.recreatedProjects && existsSync('../drift')) {
            frame.r.recreatedProjects = [''];
        } else if (frame.r?.completedFiles?.length && existsSync('../ambiguous')) {
            frame.r.completedFiles[0].path = 'other.test.mjs';
        } else if (frame.r?.results?.length && existsSync('../foreign-result')) {
            frame.r.results[0].check.testPath = 'other.test.mjs';
        } else if (frame.r?.completedFiles?.length && existsSync('../foreign-error')) {
            frame.r.fileErrors.push({testFile:{project:'',path:'other.test.mjs'},errors:[{message:'no'}]});
        } else if (frame.r?.completedFiles && existsSync('../crash')) {
            Object.assign(frame.r, {end:'crashed',failure:'crash',completedFiles:[],results:[],fileDurations:[]});
        } else return write(chunk, ...rest);
        return write(prefix + JSON.stringify(frame) + '\n', ...rest);
    }
    return write(chunk, ...rest);
};
// Invalid framing makes the pump publish its terminal error, then reap
// this idle session. The grant waits for reap before run can be sent.
setInterval(() => {
    if (existsSync(`../refuse.${process.pid}`)) write(prefix + 'invalid\n');
}, 10).unref();
await import(bundle);
"#;
    fs::write(
        &reg.cli,
        format!("const bundle={bundle}, prefix={prefix};\n{wrapper}"),
    )
    .unwrap();
}

fn prepared(t: &Scratch, two_edits: bool, differing: Option<bool>) -> WorktreeEngine {
    t.write(".gitignore", "node_modules/\n");
    fs::create_dir(t.0.join("repo/node_modules")).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        t.0.join("repo/node_modules/vitest"),
    )
    .unwrap();
    t.write("package.json", r#"{"type":"module"}"#);
    if let Some(differing) = differing {
        t.write(
            "squeal.config.json",
            r#"{"coverage":{"enabled":false},"runner":{"tierSize":2}}"#,
        );
        t.write(
            "vitest.config.mjs",
            &format!(
                r#"import {{appendFileSync,readFileSync}} from 'node:fs';
appendFileSync('../starts', `${{process.pid}}\n`);
const second = readFileSync('../starts','utf8').trim().split('\n').length === 2;
const VARIANT = {differing} && second ? 'beside' : 'warm';
export default {{test:{{cache:false,env:{{VARIANT}},include:['*.test.mjs']}}}};"#
            ),
        );
    } else {
        t.write(
            "squeal.config.json",
            r#"{"coverage":{"enabled":false},"runner":{"tierSize":1}}"#,
        );
        t.write(
            "vitest.config.mjs",
            r#"import {appendFileSync} from 'node:fs';
appendFileSync('../starts', `${process.pid}\n`);
export default {test:{cache:false,include:['*.test.mjs']}};"#,
        );
    }
    for name in ["a", "b", "c"] {
        t.write(&format!("{name}.test.mjs"), &test(name));
        fs::write(t.0.join(format!("{name}.gate")), "").unwrap();
    }
    let mut reg = t.reg();
    if differing.is_none() {
        wrap(t, &mut reg);
    }
    // As on a warm store, Vitest's implicit snapshot paths are already
    // observed. A first observation would correctly require another scan.
    let observed = ["a", "b", "c"].map(|name| {
        object! {
            "testFile"=> object! {"project"=>"", "path"=>format!("{name}.test.mjs")},
            "paths"=>array![format!("__snapshots__/{name}.test.mjs.snap")],"directories"=>array![]
        }
    });
    let seed = Seed {
        observed: Some(object! {"observed"=>squeal_json::Value::Array(observed.into())}),
        ..Seed::default()
    };
    let mut e = WorktreeEngine::start(reg, seed, 0).unwrap();
    let ready = |e: &mut WorktreeEngine| {
        until(|| {
            pump(e, 0);
            assert!(e.control().problem.is_none(), "{:?}", e.status());
            e.control().ready
        })
    };
    ready(&mut e);
    // Queue an edit before starting the named batch. Neither flight will
    // need a new listing adapter to run against this published inventory.
    t.write("b.test.mjs", &(test("b") + "\n// edited"));
    if two_edits {
        t.write("c.test.mjs", &(test("c") + "\n// edited"));
    }
    e.reconcile();
    ready(&mut e);
    let a = status(&e, "a.test.mjs");
    e.request(&[a.file], 60_000).unwrap();
    e
}

fn start(t: &Scratch, two_edits: bool, differing: Option<bool>) -> WorktreeEngine {
    let mut e = prepared(t, two_edits, differing);
    until(|| {
        pump(&mut e, 0);
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        t.0.join("a.entered").exists() && t.0.join("b.entered").exists()
    });
    assert_eq!(e.active_tier().unwrap().kind, Kind::Batch);
    e
}

fn finish(e: &mut WorktreeEngine, t: &Scratch, name: &str) {
    fs::remove_file(t.0.join(format!("{name}.gate"))).unwrap();
    let epoch = e.ledger().epoch();
    let batch = result(e, 0);
    assert_eq!(batch.files[0].file.path, format!("{name}.test.mjs"));
    assert_eq!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
    assert_eq!(e.ledger().epoch(), epoch, "redundant discovery for {name}");
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn beside_first_keeps_the_batch_and_listing_host() {
    let t = Scratch::new("beside-first");
    let mut e = start(&t, true, None);
    let hosts = e.status().hosts;
    finish(&mut e, &t, "b");
    assert_eq!(e.active_tier().unwrap().kind, Kind::Batch);
    until(|| {
        pump(&mut e, 0);
        t.0.join("c.entered").exists()
    });
    finish(&mut e, &t, "c");
    let starts = fs::read_to_string(t.0.join("starts")).unwrap();
    let pids: Vec<_> = starts.lines().collect();
    assert_eq!(pids.len(), 2, "second edit must reuse the beside instance");
    let exit = t.0.join(format!("exit.{}", pids[1]));
    assert!(!exit.exists());
    finish(&mut e, &t, "a");
    until(|| exit.exists());
    assert_eq!(e.status().hosts, hosts);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn warm_batch_continues_before_beside_finishes() {
    let t = Scratch::new("warm-first");
    let mut e = pair(&t);
    let hosts = e.status().hosts;
    let c = status(&e, "c.test.mjs");
    e.request(&[c.file], 60_000).unwrap();
    finish(&mut e, &t, "a");
    pump(&mut e, 0);
    assert_eq!(e.active_tier().unwrap().kind, Kind::Batch);
    finish(&mut e, &t, "c");
    assert!(e.control().executing);
    finish(&mut e, &t, "b");
    assert_eq!(e.status().hosts, hosts);
    assert!(e.status().files.iter().all(|f| f.current));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn changed_or_unproven_beside_pass_requires_discovery() {
    for change in ["drift", "crash", "edit", "env", "peer"] {
        let t = Scratch::new(change);
        let mut e = pair(&t);
        let epoch = e.ledger().epoch();
        if change == "edit" {
            t.write("b.test.mjs", &(test("b") + "\n// changed again"));
        } else if change == "peer" {
            let observed = object! {"observed"=>array![object! {
                "testFile"=> object! {"project"=>"", "path"=>"b.test.mjs"},
                "paths"=>array!["n.mjs"],"directories"=>array![]
            }]};
            assert!(e.can_join_checkpoint());
            let before = e.status_view().withdrawals();
            assert!(e.merge_shared(Some(&observed), &[]).unwrap());
            assert!(e.status_view().withdrawals() > before);
            assert!(!e.can_join_checkpoint());
        } else {
            fs::write(t.0.join(change), "").unwrap();
        }
        fs::remove_file(t.0.join("b.gate")).unwrap();
        let report = result(&mut e, 0);
        assert_eq!(report.files[0].file.path, "b.test.mjs");
        // What another worktree's run read has not moved here, so it only
        // changes the key that the result is stored under (032-671).
        let saved = change == "peer";
        let decision = report.files[0].decision;
        assert_eq!(decision == Decision::Accepted, saved, "{change}");
        assert!(e.ledger().epoch() > epoch, "{change}");
        assert_eq!(e.status().files.iter().any(|f| f.current), saved);
        fs::remove_file(t.0.join("a.gate")).unwrap();
        e.shutdown().unwrap();
    }
}

/// A question needs no new list beside runs that go on, whatever a look found
/// since they began. Once one of them has ended it does, until that is saved
/// (032-1446).
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_question_joins_runs_that_go_on_and_none_that_has_ended() {
    let t = Scratch::new("joins");
    let mut e = pair(&t);
    let epoch = e.ledger().epoch();
    t.write("notes.txt", "nobody reads this");
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.ledger().epoch() > epoch && e.control().ready
    });
    assert!(e.can_join_checkpoint());
    fs::remove_file(t.0.join("a.gate")).unwrap();
    until(|| {
        e.step(0, 1000).unwrap();
        e.control().settling || e.pending().is_some()
    });
    assert!(e.control().executing, "b goes on");
    assert!(!e.can_join_checkpoint());
    let first = pending_result(&mut e);
    assert!(!e.can_join_checkpoint());
    e.ack(first).unwrap();
    fs::remove_file(t.0.join("b.gate")).unwrap();
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn second_reply_during_writer_retry_has_its_own_fence() {
    for edit in [false, true] {
        let t = Scratch::new("retry");
        let mut e = pair(&t);
        let epoch = e.ledger().epoch();
        fs::remove_file(t.0.join("a.gate")).unwrap();
        let first = pending_result(&mut e);
        fs::remove_file(t.0.join("b.gate")).unwrap();
        until(|| {
            e.step(0, 1000).unwrap();
            assert_eq!(e.pending().unwrap().0, first);
            !e.control().executing
        });
        if edit {
            t.write("b.test.mjs", &(test("b") + "\n// during ack"));
        }
        e.ack(first).unwrap();
        let second = result(&mut e, 0);
        assert_eq!(second.files[0].file.path, "b.test.mjs");
        assert_eq!(second.files[0].decision == Decision::Accepted, !edit);
        assert_eq!(e.ledger().epoch() == epoch, !edit);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn warm_reply_needs_its_own_environment_and_exact_selection() {
    for change in ["env", "ambiguous"] {
        let t = Scratch::new(change);
        let mut e = pair(&t);
        let epoch = e.ledger().epoch();
        fs::write(t.0.join(change), "").unwrap();
        fs::remove_file(t.0.join("a.gate")).unwrap();
        let report = result(&mut e, 0);
        assert_eq!(report.files[0].file.path, "a.test.mjs");
        assert_ne!(report.files[0].decision, Decision::Accepted, "{change}");
        assert!(e.ledger().epoch() > epoch, "{change}");
        fs::remove_file(t.0.join("b.gate")).unwrap();
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn invalid_rows_with_exact_completions_fence_admission() {
    for change in ["foreign-error", "foreign-result"] {
        let t = Scratch::new(change);
        let mut e = pair(&t);
        let epoch = e.ledger().epoch();
        fs::write(t.0.join(change), "").unwrap();
        fs::remove_file(t.0.join("b.gate")).unwrap();
        let report = result(&mut e, 0);
        assert_eq!(report.end, End::Invalid, "{report:?}");
        assert_eq!(report.files[0].decision, Decision::Invalid);
        until(|| {
            assert!(!e.can_join_checkpoint());
            assert!(!e.control().ready);
            assert!(pump(&mut e, 0).is_none());
            e.control().ready
        });
        assert!(e.ledger().epoch() > epoch, "{change}");
        assert!(e.control().executing);
        fs::remove_file(t.0.join("a.gate")).unwrap();
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn partial_cancel_only_credits_the_producing_environment() {
    for differing in [true, false] {
        for warm_first in [false, true] {
            let t = Scratch::new("partial");
            let mut e = start(&t, true, Some(differing));
            let b = t.0.join("b.entered");
            assert_eq!(fs::read_to_string(t.0.join("a.entered")).unwrap(), "warm");
            let published = status(&e, "b.test.mjs");
            if warm_first {
                finish(&mut e, &t, "a");
            }
            fs::remove_file(t.0.join("b.gate")).unwrap();
            let mut ended = false;
            until(|| {
                e.step_with(0, 1000, |ask| Some(squeal_scheduler::Grant::local(ask.want)), |event| {
                    ended |= matches!(event, squeal_wire::Event::FileEnded { test_file, .. } if test_file["path"] == "b.test.mjs");
                }).unwrap();
                ended && t.0.join("c.entered").exists()
            });
            assert_eq!(
                fs::read_to_string(&b).unwrap(),
                if differing { "beside" } else { "warm" }
            );
            assert!(e.cancel_with(Stop).unwrap());
            let report = result(&mut e, 0);
            assert_eq!(report.end, End::Cancelled, "{report:?}");
            let file = |name| report.files.iter().find(|f| f.file.path == name).unwrap();
            assert_eq!(file("c.test.mjs").decision, Decision::Cancelled);
            assert_eq!(
                file("b.test.mjs").decision,
                if differing {
                    Decision::Stale
                } else {
                    Decision::Accepted
                },
                "{report:?}"
            );
            assert_eq!(status(&e, "b.test.mjs").current, !differing);
            if !warm_first {
                fs::remove_file(t.0.join("a.gate")).unwrap();
            }
            fs::remove_file(t.0.join("c.gate")).unwrap();
            until(|| {
                if !e.control().ready || e.control().running {
                    pump(&mut e, 0);
                }
                e.control().ready && !e.control().running
            });
            let after = status(&e, "b.test.mjs");
            assert_eq!(after.key, published.key);
            if after.current {
                // An automatic retry can already have superseded the cancelled tier.
                assert!(
                    after
                        .known
                        .unwrap()
                        .states
                        .iter()
                        .any(|s| s.outcome == Outcome::Fail)
                );
            }
            e.request_forced(&[published.file], 60_000).unwrap();
            let rerun = result(&mut e, 0);
            assert_eq!(fs::read_to_string(&b).unwrap(), "warm");
            assert_eq!(rerun.files[0].file.path, "b.test.mjs");
            assert_eq!(rerun.files[0].key, published.key);
            assert_eq!(rerun.files[0].decision, Decision::Accepted);
            assert!(
                rerun.files[0]
                    .states
                    .iter()
                    .any(|s| s.outcome == Outcome::Fail)
            );
            e.shutdown().unwrap();
        }
    }
}

fn pending_result(e: &mut WorktreeEngine) -> u64 {
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        match e.pending() {
            Some((_, Write::Results(_))) => return true,
            Some((token, _)) => e.ack(token).unwrap(),
            None => (),
        }
        false
    });
    e.pending().unwrap().0
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn failed_beside_proof_is_local_even_during_writer_retry() {
    for fault in ["malformed", "recheck"] {
        for retry in [false, true] {
            let t = Scratch::new(fault);
            let mut e = pair(&t);
            let epoch = e.ledger().epoch();
            let starts = fs::read_to_string(t.0.join("starts")).unwrap();
            let exit = t.0.join(format!("exit.{}", starts.lines().nth(1).unwrap()));
            let warm = retry.then(|| {
                fs::remove_file(t.0.join("a.gate")).unwrap();
                pending_result(&mut e)
            });
            fs::write(t.0.join(fault), "").unwrap();
            fs::remove_file(t.0.join("b.gate")).unwrap();
            if let Some(token) = warm {
                until(|| {
                    e.step(0, 1000).unwrap();
                    assert_eq!(e.pending().unwrap().0, token);
                    assert!(e.control().problem.is_none(), "{:?}", e.status());
                    !e.control().executing
                });
                assert_eq!(
                    e.pending_run().unwrap().batch.files[0].decision,
                    Decision::Accepted
                );
                assert!(e.ack(token + 1).is_err());
                e.ack(token).unwrap();
            }
            let token = pending_result(&mut e);
            fs::remove_file(t.0.join(fault)).unwrap();
            let rejected = &e.pending_run().unwrap().batch.files[0];
            assert_eq!(rejected.file.path, "b.test.mjs");
            assert_eq!(rejected.decision, Decision::Stale);
            assert!(e.ledger().epoch() > epoch);
            assert!(e.control().last_loss.is_some());
            assert_eq!(e.control().executing, !retry);
            assert!(e.ack(token + 1).is_err());
            e.ack(token).unwrap();
            until(|| exit.exists());
            if !retry {
                fs::remove_file(t.0.join("a.gate")).unwrap();
                let warm = result(&mut e, 0);
                assert_eq!(warm.files[0].file.path, "a.test.mjs");
                assert_eq!(warm.files[0].decision, Decision::Accepted, "{warm:?}");
            }
            e.shutdown().unwrap();
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn refused_warm_send_keeps_the_beside_charge_and_terminal_report() {
    let t = Scratch::new("refuse");
    let mut e = prepared(&t, false, None);
    let pool = Capacity::new(2.try_into().unwrap(), 1.try_into().unwrap());
    let mut seat = pool.register().unwrap();
    e.remote_capacity(seat.handoff());
    until(|| {
        let mut turn = seat.turn(0);
        e.step_with(0, 1000, |ask| turn.offer(ask), |_| {}).unwrap();
        turn.finish(e.active_tiers());
        t.0.join("a.entered").exists() && t.0.join("b.entered").exists()
    });
    let c = status(&e, "c.test.mjs");
    e.request(&[c.file], 60_000).unwrap();
    finish(&mut e, &t, "a");
    seat.turn(0).finish(e.active_tiers());
    assert_eq!((pool.usage().local, pool.usage().unleased), (0, 1));
    let pid = e.status().hosts[0];
    let mut turn = seat.turn(0);
    e.step_with(
        0,
        1000,
        |ask| {
            let grant = turn.offer(ask)?;
            fs::write(t.0.join(format!("refuse.{pid}")), "").unwrap();
            until(|| {
                !Command::new("/bin/sh")
                    .args(["-c", r#"kill -0 "$1" 2>/dev/null"#, "sh", &pid.to_string()])
                    .status()
                    .unwrap()
                    .success()
            });
            Some(grant)
        },
        |_| {},
    )
    .unwrap();
    turn.finish(e.active_tiers());
    assert!(e.control().executing, "{:?}", e.status());
    assert_eq!((pool.usage().local, pool.usage().unleased), (1, 1));
    let token = pending_result(&mut e);
    let rejected = e.pending_run().unwrap().batch;
    assert_eq!(rejected.end, End::NotStarted);
    assert_eq!(rejected.files[0].file.path, "c.test.mjs");
    assert_eq!(rejected.files[0].decision, Decision::NotStarted);
    assert!(e.ack(token + 1).is_err());
    assert_eq!(pending_result(&mut e), token);
    assert_eq!((pool.usage().local, pool.usage().unleased), (1, 1));
    e.ack(token).unwrap();
    seat.turn(0).finish(e.active_tiers());
    assert_eq!((pool.usage().local, pool.usage().unleased), (0, 1));
    e.hold_until(Some(1000));
    fs::remove_file(t.0.join("b.gate")).unwrap();
    let survivor = result(&mut e, 0);
    assert_eq!(survivor.files[0].file.path, "b.test.mjs");
    assert_eq!(
        survivor.files[0].decision,
        Decision::Accepted,
        "{survivor:?}"
    );
    seat.turn(0).finish(e.active_tiers());
    assert_eq!(pool.usage(), Default::default());
    assert!(!e.control().running);
    e.shutdown().unwrap();
}
