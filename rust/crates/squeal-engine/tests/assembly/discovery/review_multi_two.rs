//! Independent second-round review: fresh results and named waits across lanes.
use super::busy::now;
use super::*;

fn tick(e: &mut WorktreeEngine) {
    pump(e, now());
    assert!(e.status().problem.is_none(), "{:?}", e.status());
}
fn wait(e: &mut WorktreeEngine, seconds: u64, mut done: impl FnMut(&WorktreeEngine) -> bool) {
    let end = Instant::now() + Duration::from_secs(seconds);
    while !done(e) {
        tick(e);
        assert!(Instant::now() < end, "{:?}", e.status());
        std::thread::sleep(Duration::from_millis(4));
    }
}
fn is_current(e: &WorktreeEngine, path: &str) -> bool {
    e.status()
        .files
        .iter()
        .any(|f| f.file.path == path && f.current)
}
fn setup(t: &Scratch, mixed: bool) -> Registration {
    install(t);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    let settings = if mixed {
        r#"{"coverage":{"enabled":false},"runner":{"backlogTierSize":60},"baseline":{"onStart":"lookup-then-run-missing"},"nodeTest":[{"name":"node","include":["b*.test.mjs"]}],"checks":[{"name":"v","runner":"vitest","at":"edit"},{"name":"n","runner":"nodeTest","at":"edit"}]}"#
    } else {
        r#"{"coverage":{"enabled":false},"runner":{"backlogTierSize":60},"baseline":{"onStart":"lookup-then-run-missing"}}"#
    };
    t.write("squeal.config.json", settings);
    t.write("notes.txt", "before");
    t.write("a.mjs", "export default 1;");
    let config = if mixed {
        "export default {test:{cache:false,include:['a*.spec.mjs'],maxWorkers:2}};"
    } else {
        "export default {test:{cache:false,maxWorkers:2,projects:[{test:{name:'one',include:['a*.spec.mjs']}},{test:{name:'two',include:['b*.spec.mjs']}}]}};"
    };
    t.write("vitest.config.mjs", config);
    t.write("a0.spec.mjs", r#"import {it,expect} from 'vitest';import n from './a.mjs';import {existsSync} from 'node:fs';it('a',{timeout:15000},async()=>{if(n===2)while(existsSync('../a-gate'))await new Promise(r=>setTimeout(r,5));expect(n).toBe(1)});"#);
    for i in 1..30 {
        t.write(
            &format!("a{i}.spec.mjs"),
            "import {it} from 'vitest';it('a',()=>{});",
        );
    }
    let ext = if mixed { "test" } else { "spec" };
    let import = if mixed {
        "import {test as it} from 'node:test';"
    } else {
        "import {it} from 'vitest';"
    };
    t.write(&format!("b0.{ext}.mjs"), &format!(r#"{import}import {{existsSync,writeFileSync}} from 'node:fs';it('b',async()=>{{if(existsSync('../gate')){{writeFileSync('../entered','');while(existsSync('../gate'))await new Promise(r=>setTimeout(r,5));}}}});"#));
    for i in 1..30 {
        t.write(
            &format!("b{i}.{ext}.mjs"),
            &format!("{import}it('b',()=>{{}});"),
        );
    }
    let mut reg = t.reg();
    let bundle = squeal_json::Value::from(reg.cli.to_str().unwrap());
    let prefix = squeal_json::Value::from(squeal_wire::MARKER);
    reg.cli = t.0.join("multi-wrap.mjs");
    fs::write(&reg.cli,format!(r#"const bundle={bundle},prefix={prefix};
import {{existsSync,writeFileSync}} from 'node:fs';
const write=process.stdout.write.bind(process.stdout);
process.stdout.write=(chunk,...rest)=>{{const line=String(chunk);
if(line.startsWith(prefix)&&JSON.parse(line.slice(prefix.length)).r?.completedFiles&&existsSync('../held-end')){{
if(JSON.parse(line.slice(prefix.length)).r.completedFiles.some(f=>f.path.startsWith('b0.')))writeFileSync('../frame-held','');const timer=setInterval(()=>{{if(existsSync('../held-end'))return;clearInterval(timer);write(chunk,...rest);}},5);return true;}}
return write(chunk,...rest);}};await import(bundle);"#)).unwrap();
    reg.whole_listing = 2;
    reg.long_listing = 0;
    reg
}

/// SHARD is one repetition, 0..9. Each repetition covers both hold durations,
/// both topologies and both ordinary/named work. SIDE is pinned by the workflow.
#[test]
#[ignore = "independent review, GitHub only"]
fn two_projects_and_two_runner_groups() {
    let round = std::env::var("SHARD").unwrap_or_else(|_| "0".into());
    let side = std::env::var("SIDE").unwrap_or_else(|_| "head".into());
    for mixed in [false, true] {
        for named in [false, true] {
            for forced_cut in if mixed {
                vec![false, true]
            } else {
                vec![false]
            } {
                for hold_ms in [3000u64, 6000] {
                    let t = Scratch::new(&format!(
                        "multi-{round}-{mixed}-{named}-{forced_cut}-{hold_ms}"
                    ));
                    let reg = setup(&t, mixed);
                    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
                    wait(&mut e, 20, |e| e.control().ready);
                    let all: Vec<_> = e.status().files.into_iter().map(|f| f.file).collect();
                    assert_eq!(all.len(), 60);
                    let b: Vec<_> = all
                        .iter()
                        .filter(|f| f.path.starts_with('b'))
                        .cloned()
                        .collect();
                    fs::write(t.0.join("gate"), "").unwrap();

                    wait(&mut e, 20, |_| t.0.join("entered").exists());
                    let old = e.status().files.into_iter().find(|f|f.file.path.starts_with("b0.")).and_then(|f|match f.phase {Some(squeal_scheduler::Phase::Running(id))=>Some(id),_=>None}).expect("B flight must be running");
                    let before = e.control().revision;
                    t.write("notes.txt", "listing beside original run");
                    wait(&mut e, 20, |e| {
                        e.control().ready && e.control().revision > before
                    });
                    assert!(e.active_tiers().any(|f| f.id == old));
                    fs::write(t.0.join("held-end"), "").unwrap();
                    if named {
                        fs::write(t.0.join("a-gate"), "").unwrap();
                    }
                    let before = e.control().revision;
                    let started = Instant::now();
                    t.write("a.mjs", "export default 2;");
                    wait(&mut e, 10, |e| e.control().revision > before);
                    let edited = e.control().revision;
                    let cut_sent = if forced_cut {
                        e.cancel_tier(old, squeal_engine::assembly::CancelCause::Backlog)
                            .unwrap()
                    } else {
                        false
                    };
                    fs::remove_file(t.0.join("gate")).unwrap();
                    wait(&mut e, 10, |_| t.0.join("frame-held").exists());
                    while started.elapsed() < Duration::from_millis(2100) {
                        tick(&mut e);
                        std::thread::sleep(Duration::from_millis(4));
                    }
                    let old_at_two = e.active_tiers().any(|f| f.id == old);
                    assert!(
                        old_at_two && e.control().executing && t.0.join("held-end").exists(),
                        "original flight ended before two seconds"
                    );
                    wait(&mut e, 15, |e| e.control().ready);
                    if named {
                        e.request(&b, now() + 30000).unwrap();
                    }
                    while started.elapsed() < Duration::from_millis(hold_ms) {
                        tick(&mut e);
                        std::thread::sleep(Duration::from_millis(4));
                    }
                    fs::remove_file(t.0.join("held-end")).unwrap();
                    let release = Instant::now();
                    let mut b_ms = None;
                    let mut a_ms = None;
                    let mut partial = false;
                    while release.elapsed() < Duration::from_millis(1000) {
                        tick(&mut e);
                        partial |= e.partial_inventory();
                        if b_ms.is_none() && b.iter().all(|f| is_current(&e, &f.path)) {
                            b_ms = Some(release.elapsed().as_millis());
                        }
                        if a_ms.is_none()
                            && e.control().revision == edited
                            && is_current(&e, "a0.spec.mjs")
                        {
                            a_ms = Some(started.elapsed().as_millis());
                        }
                        std::thread::sleep(Duration::from_millis(4));
                    }
                    if named {
                        fs::remove_file(t.0.join("a-gate")).unwrap();
                    }
                    e.commit_moment();
                    // Request the remaining baseline-only files, without forcing any settled key.
                    wait(&mut e, 15, |e| e.control().ready && !e.partial_inventory());
                    e.request_backlog(&all).unwrap();
                    wait(&mut e, 40, |e| {
                        e.control().ready
                            && !e.control().running
                            && !e.partial_inventory()
                            && e.status().files.iter().all(|f| f.current)
                    });
                    let status = e.status();
                    e.shutdown().unwrap();
                    let node = std::env::var("SQUEAL_NODE").unwrap();
                    let vitest = concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/../../../node_modules/vitest/vitest.mjs"
                    );
                    let plain = Command::new(&node)
                        .args([
                            vitest,
                            "run",
                            "--reporter=json",
                            "--outputFile=../plain.json",
                        ])
                        .current_dir(t.0.join("repo"))
                        .output()
                        .unwrap();
                    let v =
                        squeal_json::parse(&fs::read_to_string(t.0.join("plain.json")).unwrap())
                            .unwrap();
                    let mut mismatches = Vec::new();
                    for r in v["testResults"].as_array().unwrap() {
                        let name = std::path::Path::new(r["name"].as_str().unwrap())
                            .file_name()
                            .unwrap()
                            .to_str()
                            .unwrap();
                        let expected = r["status"].as_str() == Some("passed");
                        let actual = status
                            .files
                            .iter()
                            .find(|f| f.file.path == name)
                            .and_then(|f| f.known.as_ref())
                            .map(|k| k.states.iter().all(|s| s.outcome == Outcome::Pass));
                        if actual != Some(expected) {
                            mismatches.push(name.to_string());
                        }
                    }
                    let node_exit = if mixed {
                        let paths: Vec<_> = b.iter().map(|f| f.path.as_str()).collect();
                        let out = Command::new(&node)
                            .args(["--test", "--test-reporter=spec"])
                            .args(&paths)
                            .current_dir(t.0.join("repo"))
                            .output()
                            .unwrap();
                        for f in &b {
                            if status
                                .files
                                .iter()
                                .find(|r| r.file == *f)
                                .and_then(|r| r.known.as_ref())
                                .is_none_or(|k| k.states.iter().any(|s| s.outcome != Outcome::Pass))
                            {
                                mismatches.push(f.path.clone());
                            }
                        }
                        if !out.status.success() {
                            mismatches.push("plain-node-process-failed".into());
                        }
                        out.status.code()
                    } else {
                        None
                    };
                    println!(
                        "REVIEW_MULTI side={side} round={round} mixed={mixed} named={named} forced_cut={forced_cut} cut_sent={cut_sent} hold_ms={hold_ms} old_active_at_2s={old_at_two} edit_revision={edited} b_ms={b_ms:?} a_ms={a_ms:?} partial={partial} plain_exit={:?} node_exit={node_exit:?} files={} mismatches={mismatches:?}",
                        plain.status.code(),
                        status.files.len()
                    );
                }
            }
        }
    }
}
