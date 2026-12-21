//! A refusal places nothing that outlives it: a live hold another command
//! took before stays exactly as it was, child included where the wrapper
//! records one, and the daemon stays held by that one alone.
use super::fixture::{HOLD, Reap, ended, pid_of, release, within};
use crate::hold_exec::{Repo, wait};
use std::{fs, os::unix::fs::symlink, process::Stdio, time::Duration};

/// The hold entries without each one's `child`: what every platform records.
fn without_child(repo: &Repo) -> Vec<String> {
    repo.entries()
        .iter()
        .map(|entry| {
            let fields = entry.as_object().unwrap().iter();
            let kept: Vec<_> = fields.filter(|(key, _)| *key != "child").collect();
            format!("{kept:?}")
        })
        .collect()
}

#[test]
fn refusal_keeps_the_prior_hold_and_adds_none() {
    let mut repo = Repo::new();
    let config = repo.home.join(".config/squeal/config.json");
    fs::write(&config, r#"{"capacity":{"hostSlots":2}}"#).unwrap();
    repo.start();
    let flag = repo.home.join("hold-prior");
    fs::write(&flag, "").unwrap();
    let mut reap = Reap(
        vec![
            repo.cli()
                .args(["hold", "--max", "30s", "--", "sh", "-c", HOLD])
                .arg(&flag)
                .stderr(Stdio::null())
                .spawn()
                .unwrap(),
        ],
        vec![flag.clone()],
    );
    let wrapper = i64::from(reap.0[0].id());
    wait(|| {
        repo.entries().len() == 1
            && repo.marks().len() == 1
            && repo
                .observation()
                .is_some_and(|o| o["held"].as_bool() == Some(true))
    });
    let linux = cfg!(target_os = "linux");
    if linux {
        // The wrapper records its child after the entry appears: wait for it,
        // and for the command's own pid, then compare the whole entry.
        wait(|| repo.entries()[0]["child"]["pid"].as_i64().is_some() && pid_of(&flag).is_some());
        let entry = &repo.entries()[0];
        assert_eq!(entry["child"]["pid"].as_i64(), pid_of(&flag), "{entry:?}");
        assert!(entry["child"]["startTime"].as_i64().is_some(), "{entry:?}");
        assert_eq!(entry["wrapper"]["pid"].as_i64(), Some(wrapper), "{entry:?}");
    }
    let full = repo.entries();
    let before = (without_child(&repo), repo.marks());
    assert_eq!(before.0.len(), 1);
    fs::remove_file(&config).unwrap();
    symlink("/dev/null", &config).unwrap();
    let out = repo
        .cli()
        .args(["exec", "--", "touch", "ran"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(125), "{out:?}");
    // Only this command's fate: the other command's hold stays, as the checks below show.
    let err = String::from_utf8_lossy(&out.stderr);
    let refused = format!(
        "squeal exec: `touch ran` did not start: personal settings file {} is a character device",
        config.display()
    );
    assert!(err.lines().any(|l| l.starts_with(&refused)), "{err}");
    assert!(!err.contains("nothing is on hold"), "{err}");
    eprintln!("refusal beside a prior hold: {err}");
    assert!(!repo.root.join("ran").exists());
    // Every platform: the entry's own fields and the marks are unchanged.
    assert_eq!((without_child(&repo), repo.marks()), before);
    if linux {
        // Linux: the whole entry, the recorded child included.
        assert_eq!(repo.entries(), full);
    }
    assert_eq!(repo.observation().unwrap()["held"].as_bool(), Some(true));
    let holder = reap.0.pop().unwrap();
    release(&flag);
    let out = within(holder, Duration::from_secs(10)).expect("holder did not end");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(ended(&flag));
    wait(|| {
        repo.entries().is_empty()
            && repo.marks().is_empty()
            && repo
                .observation()
                .is_some_and(|o| o["held"].as_bool() == Some(false))
    });
}
