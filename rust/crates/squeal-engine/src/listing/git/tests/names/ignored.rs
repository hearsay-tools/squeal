//! 032-1401. A look that is only for names in an ignored folder takes what git said
//! for the last one. If anything else came, git is asked.
use super::*;

/// What git says itself.
fn status(t: &Tree) -> Vec<u8> {
    let args = "status --porcelain=v2 --branch -z --untracked-files=all --ignored=matching";
    let mut git = Command::new("/usr/bin/git");
    git.env("HOME", &t.tmp).env("GIT_CONFIG_NOSYSTEM", "1");
    let out = git.args(args.split(' ')).current_dir(&t.root).output();
    out.unwrap().stdout
}
/// Whether a look at these names asks git. It can fail, and then nothing is known.
fn asks(t: &mut Tree, names: &[&str]) -> bool {
    asks_for(
        t,
        &Batch {
            paths: names.iter().map(PathBuf::from).collect(),
            reconcile: false,
            lost: None,
        },
    )
}
fn asks_for(t: &mut Tree, batch: &Batch) -> bool {
    let before = t.listing.git_looks();
    t.listing.set_known(true);
    let (ledger, watch) = (&mut t.ledger, &mut t.watch);
    let pass = t.listing.stage_attached(ledger, watch, batch, t.now, 0);
    if let Ok(pass) = pass {
        t.listing.accept(ledger, pass).unwrap();
    }
    t.listing.git_looks() > before
}

#[test]
fn names_in_an_ignored_folder_ask_git_nothing() {
    for linked in [false, true] {
        let mut t = Tree::new("ignored", linked);
        t.rest();
        for names in [
            &["out/build"][..],
            &["out/new/deep"],
            &["out"],
            &["out", "out/a", "out/b"],
        ] {
            assert!(!asks(&mut t, names), "{names:?}");
        }
        for names in [
            &["src/a"][..],
            &["db/new"],
            &["out/build", "src/a"],
            &["out/.gitignore"],
            &["out/.git"],
            &["none/at/all"],
        ] {
            assert!(asks(&mut t, names), "{names:?}");
            assert!(!asks(&mut t, &["out/build"]), "after {names:?}");
        }
    }
}

/// An ignored entry is no folder, or is none any more.
#[test]
fn a_name_that_only_looks_ignored_asks_git() {
    let mut t = Tree::new("looks-ignored", false);
    t.write("src/a.log", "");
    t.rest();
    assert!(!asks(&mut t, &["out/build"]));
    assert!(asks(&mut t, &["src/a.log"]), "a file");
    for (what, change) in [
        ("gone", "rm -r out"),
        ("a file", ": > out"),
        ("a link", "rm out; ln -s src out"),
    ] {
        let mut sh = Command::new("sh");
        assert!(
            sh.args(["-ec", change])
                .current_dir(&t.root)
                .status()
                .unwrap()
                .success()
        );
        assert!(asks(&mut t, &["out"]), "{what}");
    }
}

/// Before any batch names the change, and in one batch with it.
#[test]
fn what_git_would_say_anew_is_not_missed_beside_such_names() {
    let mut saved = 0;
    for linked in [false, true] {
        for (case, change) in CHANGES {
            for waits in [false, true] {
                let case = format!("{case}, linked: {linked}, in the batch: {waits}");
                let mut t = Tree::new("beside", linked);
                t.rest();
                assert!(!asks(&mut t, &["out/build"]), "{case}");
                let before = status(&t);
                change(&t);
                let same = status(&t) == before;
                let mut batch = Batch {
                    paths: vec!["out/build".into()],
                    reconcile: false,
                    lost: None,
                };
                if waits {
                    let _ = t.watch.drain(t.now);
                    t.now += 600;
                    let told = t.watch.drain(t.now);
                    batch = told.into_iter().fold(batch, Batch::and);
                }
                let asked = asks_for(&mut t, &batch);
                assert!(asked || same, "{case}: git was not asked");
                saved += usize::from(!asked);
                t.rest();
            }
        }
    }
    println!("{saved} looks took the last answer");
}
