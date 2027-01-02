//! 032-1220. Each reason for a look to ask git again.
use crate::{listing::Listing, revision::Ledger};
use squeal_watch::{Batch, Loss, Watch};
use squeal_worktree::WorktreeEnv;
use std::{fs, path::Path, process::Command, time::Duration};

mod names;
mod stands;

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("/usr/bin/git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.org"])
        .args(args)
        .current_dir(root)
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?} {out:?}");
}

#[test]
fn a_look_takes_the_known_files_only_while_nothing_speaks_against_it() {
    let tmp = std::env::temp_dir().join(format!("squeal-known-{}", std::process::id()));
    let root = tmp.join("root");
    fs::create_dir_all(&root).unwrap();
    git(&root, &["init", "-q"]);
    for name in ["file", "other"] {
        fs::write(root.join(name), "text").unwrap();
        git(&root, &["add", "-A"]);
        git(&root, &["commit", "-q", "-m", name]);
    }
    // Git's own settings name this list, which is in no folder that is watched.
    let outside = tmp.join("outside");
    git(
        &root,
        &["config", "core.excludesFile", outside.to_str().unwrap()],
    );
    let vars = [("GIT_CONFIG_NOSYSTEM".into(), "1".into())].into();
    let env = WorktreeEnv::new(
        root.clone(),
        tmp.clone(),
        tmp.clone(),
        "/usr/bin/git".into(),
        None,
        vars,
    )
    .unwrap();
    let mut ledger = Ledger::default();
    let mut listing = Listing::new(&env, Duration::from_secs(5)).unwrap();
    let spec = listing.watch_spec(&ledger).unwrap();
    let mut watch = Watch::start(&root, spec, 0).unwrap();
    let full = watch.drain(0).unwrap();
    let mut asks = |watch: &mut Watch, batch: &Batch, known: bool| {
        listing.set_known(known);
        let before = listing.git_looks();
        let pass = listing.stage_attached(&mut ledger, watch, batch, 0, 0);
        listing.accept(&mut ledger, pass.unwrap()).unwrap();
        listing.git_looks() > before
    };
    assert!(asks(&mut watch, &full, true), "the first look");
    assert!(!asks(&mut watch, &full, true));
    assert!(asks(&mut watch, &full, false), "the look before a saving");

    let exclude = root.join(".git/info/exclude");
    let changes: [(&str, &dyn Fn()); 5] = [
        ("commit", &|| {
            git(&root, &["reset", "-q", "--soft", "HEAD~1"])
        }),
        ("index", &|| git(&root, &["rm", "-q", "--cached", "file"])),
        ("excludes", &|| fs::write(&exclude, "nothing\n").unwrap()),
        ("outside", &|| fs::write(&outside, "nothing\n").unwrap()),
        ("settings", &|| git(&root, &["config", "a.b", "c"])),
    ];
    for (name, change) in changes {
        change();
        assert!(asks(&mut watch, &full, true), "{name}");
        assert!(!asks(&mut watch, &full, true), "after {name}");
    }

    let told = Batch {
        reconcile: true,
        paths: vec!["file".into()],
        lost: None,
    };
    assert!(asks(&mut watch, &told, true), "an event");
    let lost = Batch {
        reconcile: true,
        paths: vec![],
        lost: Some(Loss::Dropped),
    };
    assert!(asks(&mut watch, &lost, true), "a loss");
    assert!(!asks(&mut watch, &full, true));

    // An event that no batch has yet, as others can follow at once.
    while watch.drain(0).is_some() {}
    fs::write(root.join("file"), "new").unwrap();
    assert!(watch.drain(1).is_none());
    assert!(asks(&mut watch, &full, true), "an event on its way");
    fs::remove_dir_all(tmp).unwrap();
}
