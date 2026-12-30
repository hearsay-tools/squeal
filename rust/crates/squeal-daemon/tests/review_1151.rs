//! Independent, process-controlled review probe. Product code is unchanged.
use squeal_daemon::{journal::{Journal, Progress}, scratch::Scratch, writer::Writers};
use squeal_engine::{assembly::Registration, outcomes::Outcome};
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::{io::{self, BufRead, Write}, path::PathBuf, time::{Duration, Instant}};

fn drive(j: &mut Journal, settle: bool) {
    j.engine_mut().hold_until(if settle { None } else { Some(u64::MAX) });
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < Duration::from_secs(60), "{:?}", j.engine().status());
        if j.engine().pending().is_none() { j.sync_shared().unwrap(); }
        j.engine_mut().step(1, 1000).unwrap();
        assert!(j.engine().control().problem.is_none(), "{:?}", j.engine().status());
        j.poll(1000).unwrap();
        let s = j.engine().status();
        if s.ready && j.engine().pending().is_none() && (!settle ||
            !s.running && !s.files.is_empty() && s.files.iter().all(|f| f.current && !f.looks_again)) { break; }
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn reply(j: &Journal) {
    let s = j.engine().status();
    let files: Vec<_> = s.files.iter().map(|f| format!(
        r#"{{"path":{:?},"key":{:?},"current":{},"fail":{}}}"#,
        f.file.path, f.key, f.current,
        f.known.as_ref().is_some_and(|k| k.states.iter().any(|r| r.outcome == Outcome::Fail))
    )).collect();
    let subset = j.engine().pending_withdrawal().map(|v| v.len());
    println!("PROBE {{\"revision\":{},\"ready\":{},\"subset\":{},\"files\":[{}]}}",
        s.revision, s.ready, subset.map_or("null".into(), |n| n.to_string()), files.join(","));
    io::stdout().flush().unwrap();
}

#[test]
#[ignore = "review process protocol"]
fn driver() {
    let root = PathBuf::from(std::env::var_os("PROBE_ROOT").unwrap());
    let common = squeal_store::layout::resolve_common_dir(&root).unwrap().unwrap();
    let scratch = if common.join("squeal-dev").exists() { Scratch::open(&root) }
        else { Scratch::initialize(&root) }.unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let writer = writers.writer(StoreKind::Main);
    let temp = tempfile::Builder::new().prefix("probe-host-").tempdir_in(root.parent().unwrap()).unwrap();
    let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let env = WorktreeEnv::new(root, temp.path().into(), common.parent().unwrap().into(),
        std::env::var_os("PROBE_GIT").map(PathBuf::from).unwrap_or_else(|| "/usr/bin/git".into()), Some(node.clone()), [
            ("PATH".into(), squeal_worktree::path_first(&node, None).unwrap()),
            ("GIT_NO_REPLACE_OBJECTS".into(), "1".into())].into()).unwrap();
    let reg = Registration::new(env, PathBuf::from(std::env::var_os("PROBE_BUNDLE").unwrap()),
        format!("probe-{}", std::process::id()));
    let mut j = Journal::start(&scratch, &writer, reg, 0, 100).unwrap();
    println!("PROBE {{\"started\":true}}");
    io::stdout().flush().unwrap();
    'commands: for line in io::stdin().lock().lines() {
        match line.unwrap().as_str() {
            "settle" => drive(&mut j, true),
            "ready" => drive(&mut j, false),
            "refresh" => { j.engine_mut().reconcile(); drive(&mut j, true); }
            "confirm" => { j.engine_mut().confirm_inputs(1000).unwrap(); }
            op @ ("commit" | "try-commit") => {
                let start = Instant::now();
                loop {
                    assert!(start.elapsed() < Duration::from_secs(30));
                    let progress = match j.poll(1000) {
                        Ok(p) => p,
                        Err(e) if op == "try-commit" => {
                            println!("PROBE {{\"commit_error\":{:?}}}", e.to_string());
                            io::stdout().flush().unwrap();
                            continue 'commands;
                        }
                        Err(e) => panic!("{e}"),
                    };
                    match progress {
                        Progress::Committed(_) => break,
                        Progress::Idle => panic!("no pending revision"),
                        Progress::Pending => std::thread::sleep(Duration::from_millis(1)),
                    }
                }
            }
            "stop" => { j.retire().unwrap(); writers.close().unwrap(); return; }
            "snapshot" => (),
            op => panic!("unknown {op}"),
        }
        reply(&j);
    }
}
