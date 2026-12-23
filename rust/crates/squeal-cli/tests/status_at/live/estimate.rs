//! 032-412: the time estimate reads the personal settings through the typed
//! reader. A file Rust refuses gives no estimate and no invented width: JSON
//! keeps its shape with `"estimate": null` and says nothing else; text says
//! why on one stderr line. Every other part of the answer and the exit stay.
use super::*;
use std::os::unix::fs::symlink;
use std::time::{Duration, Instant};

const SLOW: &str = r#"import test from 'node:test';
    import {existsSync} from 'node:fs';
    test('works', async () => {
        for (let i=0; i<600 && !existsSync(process.env.HOME+'/release'); i++)
            await new Promise(r=>setTimeout(r,50));
    })"#;

fn config(r: &Repo) -> std::path::PathBuf {
    r.0.path().join("home/.config/squeal/config.json")
}

/// The call, bounded: a settings read that blocks fails here, not in CI's timeout.
fn bounded(r: &Repo, args: &[&str]) -> Output {
    let mut cmd = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let child = cmd
        .args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let id = child.id();
    let (send, got) = std::sync::mpsc::channel();
    std::thread::spawn(move || send.send(child.wait_with_output().unwrap()));
    got.recv_timeout(Duration::from_secs(20))
        .unwrap_or_else(|_| {
            let _ = Command::new("kill")
                .args(["-KILL", &id.to_string()])
                .status();
            panic!("{args:?} still blocked after 20 s")
        })
}

fn text(out: &Output) -> (String, String) {
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn refused_settings_give_no_estimate_and_one_line_in_text() {
    let r = Repo::fixture(SLOW, PASS, PASS, "{}");
    fs::create_dir_all(config(&r).parent().unwrap()).unwrap();
    fs::write(config(&r), r#"{"capacity":{"hostSlots":2.0}}"#).unwrap();
    let _stop = Cleanup(&r, false);
    r.start(false);
    let by = Instant::now() + Duration::from_secs(20);
    let ok = loop {
        let v = r.json(false, &["status", "--at=HEAD~1", "--run", "--wait=0"], 3);
        if v["run"]["commit"]["running"].as_i64().unwrap_or_default() > 0 {
            break v;
        }
        assert!(Instant::now() < by, "commit side never ran: {v:?}");
        std::thread::sleep(Duration::from_millis(200));
    };
    assert!(ok["run"]["estimate"].as_object().is_some(), "{ok:?}");
    let ok = r.json(false, &["status", "--at=HEAD~1", "--wait=0"], 3);
    assert!(ok["run"]["estimate"].as_object().is_some(), "{ok:?}");
    let ok_text = text(&bounded(&r, &["status", "--at=HEAD~1", "--wait=0"]));
    assert!(ok_text.0.contains("Still to run,"), "{ok_text:?}");
    assert!(!ok_text.1.contains("capacity settings"), "{ok_text:?}");

    for kind in ["device", "fifo"] {
        fs::remove_file(config(&r)).unwrap();
        if kind == "fifo" {
            assert!(
                Command::new("mkfifo")
                    .arg(config(&r))
                    .status()
                    .unwrap()
                    .success()
            );
        } else {
            symlink("/dev/null", config(&r)).unwrap();
        }
        let json = bounded(&r, &["status", "--at=HEAD~1", "--wait=0", "--json"]);
        assert_eq!(json.status.code(), Some(3), "{kind}: {json:?}");
        let (out, err) = text(&json);
        let v = squeal_json::parse(&out).unwrap();
        assert!(v["run"]["estimate"].is_null(), "{kind}: {v:?}");
        assert!(
            v["run"].get("estimate").is_some(),
            "{kind}: shape kept: {v:?}"
        );
        assert_eq!(err, "", "{kind}: JSON mode says nothing on stderr");
        let keys = |v: &squeal_json::Value| -> Vec<String> {
            v["run"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, _)| k.to_string())
                .collect()
        };
        assert_eq!(keys(&v), keys(&ok), "{kind}: the run keeps every key");
        assert_eq!(v["counts"], ok["counts"], "{kind}");

        let plain = bounded(&r, &["status", "--at=HEAD~1", "--wait=0"]);
        assert_eq!(plain.status.code(), Some(3), "{kind}: {plain:?}");
        let (out, err) = text(&plain);
        assert!(!out.contains("Still to run,"), "{kind}: {out}");
        let said: Vec<_> = err
            .lines()
            .filter(|l| l.contains("capacity settings"))
            .collect();
        assert_eq!(said.len(), 1, "{kind}: {err}");
        assert!(
            said[0].contains(config(&r).to_str().unwrap()) && said[0].contains("no time estimate"),
            "{kind}: {err}"
        );
    }
    fs::write(r.0.path().join("home/release"), "").unwrap();
}
