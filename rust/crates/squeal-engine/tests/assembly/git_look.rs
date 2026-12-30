//! 032-1021. A test that looks into the worktree's `.git` has what `HEAD` says as an
//! input: its pass holds for that branch, wherever the run took place.
use super::git_entry::{link, with_git};
use super::missed_there::{held, there};
use super::scratch::{git, gives_up, paused, project, saves, spec};
use super::*;

/// As a tool finds its repository from a folder below it: `.git` is a file in a
/// linked worktree, and the machine has a folder.
const WALK_UP: &str = "const path=await import('node:path');let d=path.resolve('a/b');\
while(!fs.existsSync(path.join(d,'.git'))&&d!==path.dirname(d))d=path.dirname(d);\
const g=path.join(d,'.git');const dir=fs.statSync(g).isFile()?path.resolve(d,/gitdir: (.*)/.exec(fs.readFileSync(g,'utf8'))[1]):g;\
if(!fs.readFileSync(path.join(dir,'HEAD'),'utf8'))throw Error('empty');";
const READ_HEAD: &str = "try{fs.readFileSync('.git/HEAD')}catch{}";

pub(super) fn switch(t: &Scratch, branch: &str) {
    git(
        t,
        &["symbolic-ref", "HEAD", &format!("refs/heads/{branch}")],
    );
}
fn key(e: &WorktreeEngine) -> String {
    e.status().files[0].key.clone()
}
/// A look at the disk that starts no run.
fn stays(e: &mut WorktreeEngine) {
    let (key, epoch) = (key(e), e.ledger().epoch());
    e.reconcile();
    until(|| {
        assert!(pump(e, 0).is_none());
        let s = e.status();
        s.ready && !s.running && (e.ledger().epoch() > epoch || s.files[0].current)
    });
    for _ in 0..50 {
        assert!(pump(e, 0).is_none());
        std::thread::sleep(Duration::from_millis(4));
    }
    let file = &e.status().files[0];
    assert!(file.current);
    assert_eq!(file.key, key);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_holds_for_the_branch_that_was_checked_out() {
    for body in [
        "fs.existsSync('.git');try{fs.readdirSync('.git')}catch{}",
        "fs.existsSync('.git');try{fs.readFileSync('.git/HEAD','utf8')}catch{}",
        "fs.existsSync('.git');try{fs.statSync('.git/HEAD')}catch{}",
        "fs.realpathSync('.git');",
        "try{fs.readFileSync('.git','utf8')}catch{}",
        READ_HEAD,
        WALK_UP,
    ] {
        for linked in [false, true] {
            println!("{linked} {body}");
            let (t, mut e) = with_git("git-look", linked, body);
            switch(&t, "one");
            e.reconcile();
            saves(&mut e);
            let one = key(&e);
            // No branch, and what `git status` writes.
            git(
                &t,
                &["tag", "t", "4b825dc642cb6eb9a060e54bf8d69288fbee4904"],
            );
            git(&t, &["update-index", "--refresh"]);
            stays(&mut e);
            // The commit stays the same, and so does each file.
            switch(&t, "two");
            e.reconcile();
            saves(&mut e);
            assert_ne!(key(&e), one);
            switch(&t, "one");
            e.reconcile();
            saves(&mut e);
            assert_eq!(key(&e), one);
            e.shutdown().unwrap();
        }
    }
}

/// Only a test that looks into it pays for a checkout.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_question_for_the_kind_of_git_does_not_ask_for_the_branch() {
    let body =
        "fs.statSync('.git');fs.lstatSync('.git');fs.accessSync('.git');fs.existsSync('.git');";
    let (t, mut e) = with_git("git-kind", false, body);
    saves(&mut e);
    switch(&t, "two");
    stays(&mut e);
    e.shutdown().unwrap();
}

/// The key has the text of `.git` too, so two worktrees never answer each other.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_worktrees_have_two_keys_also_at_one_head() {
    let mut keys = vec![];
    for (linked, folder) in [(false, ""), (true, "metadata"), (true, "other")] {
        let t = Scratch::new("git-two");
        project(
            &t,
            "",
            &[],
            &[],
            "try{fs.readFileSync('.git','utf8')}catch{}",
        );
        switch(&t, "one");
        if linked {
            fs::rename(t.0.join("repo/.git"), t.0.join(folder)).unwrap();
            t.write(".git", &format!("gitdir: ../{folder}\n"));
        }
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        saves(&mut e);
        keys.push(key(&e));
        e.shutdown().unwrap();
    }
    assert!(keys[0] != keys[1] && keys[1] != keys[2] && keys[0] != keys[2]);
}

/// Also a checkout that is taken back counts: the test can have read the other.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_checkout_during_the_run_leaves_no_pass() {
    for linked in [false, true] {
        let body = format!("{READ_HEAD}await pause();");
        let (t, mut e) = with_git("git-moves", linked, &body);
        switch(&t, "one");
        e.reconcile();
        saves(&mut e);
        for (n, branches) in [&[][..], &["two"], &["two", "one"]].iter().enumerate() {
            fs::remove_file(t.0.join("entered")).unwrap();
            t.write("../gate", "");
            spec(&t, "a.test.mjs", &format!("{body}//{linked}{n}\n"));
            e.reconcile();
            paused(&t, &mut e);
            for branch in *branches {
                switch(&t, branch);
            }
            fs::remove_file(t.0.join("gate")).unwrap();
            let accepted = result(&mut e, 0).files[0].decision == Decision::Accepted;
            assert_eq!(accepted, branches.is_empty(), "{linked} {branches:?}");
            assert_eq!(e.status().files[0].current, accepted);
            if !accepted {
                switch(&t, "one");
                std::thread::sleep(Duration::from_millis(100));
                e.reconcile();
                saves(&mut e);
            }
        }
        e.shutdown().unwrap();
    }
}

/// The machine's repository says `head` from its first run on.
fn on_machine(name: &str, linked: bool, head: &str, body: &str) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    project(&t, "", &["a/b/f"], &[], body);
    switch(&t, "one");
    if linked {
        link(&t);
    }
    fs::write(t.0.join("guest-head"), head).unwrap();
    let e = there(&t);
    (t, e)
}
const ONE: &str = "ref: refs/heads/one\n";

/// The reported case: a linked worktree here, a folder with the same branch there.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_on_a_machine_with_the_same_branch_is_saved() {
    for body in [
        WALK_UP,
        READ_HEAD,
        "fs.existsSync('.git');fs.readdirSync('.git');",
        "fs.realpathSync('.git');",
    ] {
        for linked in [true, false] {
            println!("{linked} {body}");
            let (_t, mut e) = on_machine("git-there", linked, ONE, body);
            saves(&mut e);
            stays(&mut e);
            e.shutdown().unwrap();
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_on_a_machine_with_another_branch_says_so() {
    const COMMIT: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904\n";
    const TWO: &str = "ref: refs/heads/two\n";
    for (detached, head, why) in [
        (false, TWO, "has another branch checked out"),
        (false, COMMIT, "has another branch checked out"),
        (false, "", "has no repository there"),
        (true, COMMIT, "has another commit checked out"),
    ] {
        let t = Scratch::new("git-other");
        project(&t, "", &[], &[], READ_HEAD);
        switch(&t, "one");
        if detached {
            let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
            git(&t, &[&user[..], &["commit", "-qm", "one"]].concat());
            git(&t, &["checkout", "-q", "--detach"]);
            // The machine starts for an edit only.
            spec(&t, "a.test.mjs", &format!("{READ_HEAD}//edit\n"));
        }
        if !head.is_empty() {
            fs::write(t.0.join("guest-head"), head).unwrap();
        }
        let mut e = there(&t);
        let looks = "(readFileSync .git/HEAD); ";
        let reason =
            format!("3 runs in a row looked into .git, and the test machine {why} {looks}");
        gives_up(&mut e, &reason);
        e.shutdown().unwrap();
    }
}

/// `HEAD` moves while the run is on the machine: here, or there.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_checkout_during_a_run_on_a_machine_leaves_no_pass() {
    for here in [true, false] {
        let t = Scratch::new("git-there-moves");
        // It has the key of the branch before the run that waits.
        let body = held(&t, READ_HEAD, "");
        project(&t, "", &[], &[], &body);
        switch(&t, "one");
        fs::write(t.0.join("guest-head"), ONE).unwrap();
        let mut e = there(&t);
        saves(&mut e);
        fs::remove_file(t.0.join("entered")).unwrap();
        fs::write(t.0.join("gate"), "").unwrap();
        spec(&t, "a.test.mjs", &format!("{body}//2\n"));
        e.reconcile();
        paused(&t, &mut e);
        if here {
            switch(&t, "two");
        } else {
            let tree = fs::read_to_string(t.0.join("guest-tree")).unwrap();
            let head = t.0.join("there").join(tree.trim()).join(".git/HEAD");
            assert_eq!(fs::read_to_string(&head).unwrap(), ONE);
            fs::write(head, "ref: refs/heads/two\n").unwrap();
        }
        fs::remove_file(t.0.join("gate")).unwrap();
        let end = result(&mut e, 0);
        assert_ne!(end.files[0].decision, Decision::Accepted, "{here}");
        assert!(!e.status().files[0].current);
        e.shutdown().unwrap();
    }
}
