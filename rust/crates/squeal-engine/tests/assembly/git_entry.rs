//! 032-787. The key says of the worktree's `.git` that it is there and of what
//! kind it is. A test that asked for no more has a result.
use super::later_names::follows_to;
use super::scratch::{gives_up, project, saves, start};
use super::*;
use std::path::Path;

/// `.git` as it is in the main checkout, or in a linked worktree.
fn with_git(name: &str, linked: bool, body: &str) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    project(&t, "", &[], &[], body);
    if linked {
        fs::rename(t.0.join("repo/.git"), t.0.join("metadata")).unwrap();
        t.write(".git", "gitdir: ../metadata\n");
        std::os::unix::fs::symlink(".git", t.0.join("repo/link")).unwrap();
    }
    let e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    (t, e)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_question_for_the_kind_of_git_is_an_input_like_any_other() {
    for body in [
        "if(!fs.existsSync('.git'))throw Error('no repository');",
        "fs.statSync('.git');fs.lstatSync('.git');fs.accessSync('.git');await fs.promises.stat('.git');",
        "if(!fs.readdirSync('.').includes('.git'))throw Error('no repository');fs.existsSync('.git');",
    ] {
        for linked in [false, true] {
            let (_t, mut e) = with_git("harmless-git", linked, body);
            saves(&mut e);
            e.shutdown().unwrap();
        }
    }
}

/// The key says of `.git` what kind it is, and nothing of what is in it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_looks_into_git_is_not_saved() {
    let folder = [
        "fs.existsSync('.git');fs.readdirSync('.git');",
        "fs.existsSync('.git');fs.readFileSync('.git/HEAD','utf8');",
        "fs.existsSync('.git');fs.statSync('.git/HEAD');",
        "fs.realpathSync('.git');",
    ];
    let linked = [
        "read('.git','gitdir: ../metadata\\n');",
        "fs.existsSync('.git');fs.closeSync(fs.openSync('.git','r'));",
        "fs.existsSync('.git');fs.copyFileSync('.git','../copy');",
        "fs.statSync('.git');execFileSync('/bin/cat',['.git']);",
        "fs.statSync('link');fs.readFileSync('link');",
    ];
    let cases = folder.map(|b| (false, b)).into_iter();
    for (linked, body) in cases.chain(linked.map(|b| (true, b))) {
        println!("{body}");
        let (_t, mut e) = with_git("harmful-git", linked, body);
        gives_up(
            &mut e,
            "3 runs in a row read paths no earlier run had read (.git",
        );
        e.shutdown().unwrap();
    }
}

/// What a person sees when the pass of such a test is kept.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_new_text_of_the_git_file_leaves_no_old_pass_current() {
    let body = "read('.git','gitdir: ../metadata\\n');";
    let (t, mut e) = with_git("harmful-text", true, body);
    result(&mut e, 0);
    t.write(".git", "gitdir: ../metadata\n\n");
    e.reconcile();
    for _ in 0..200 {
        pump(&mut e, 0);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let file = &e.status().files[0];
    let known = file.known.as_ref();
    let passed = known.is_some_and(|k| k.states.iter().any(|s| s.outcome == Outcome::Pass));
    assert!(!file.current || !passed);
    e.shutdown().unwrap();
}

/// A test looks upwards for a repository, and finds the worktree's own. Then
/// one appears on its way: a folder is one as much as a file is.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_repository_on_the_way_up_runs_the_test_again() {
    let body = "let d='a/b';while(d!='.'&&!fs.existsSync(d+'/.git'))d=d.includes('/')?d.slice(0,d.lastIndexOf('/')):'.';\
if(!fs.existsSync(d+'/.git')||d!='.')throw Error('found '+d);";
    let mkdir = |r: &Path| fs::create_dir_all(r.join("a/b/.git")).unwrap();
    let init = |r: &Path| {
        let mut git = Command::new("/usr/bin/git");
        let git = git.env_clear().current_dir(r).args(["init", "-q", "a/b"]);
        assert!(git.status().unwrap().success());
    };
    let appear: [&dyn Fn(&Path); 2] = [&mkdir, &init];
    for (ignore, tracked) in [("", &["a/b/f"][..]), ("", &[]), ("a/\n", &[])] {
        for (n, appear) in appear.iter().enumerate() {
            let t = Scratch::new("later-git");
            let mut e = start(&t, ignore, tracked, &[], body);
            saves(&mut e);
            let repo = t.0.join("repo");
            println!("{ignore:?} {tracked:?} {n}");
            let gone = || fs::remove_dir_all(repo.join("a/b/.git")).unwrap();
            // The first checkout that git tells of marks the keys (032-880).
            let marks = n == 1 && ignore.is_empty() && tracked.is_empty();
            follows_to(&mut e, true, !marks, || appear(&repo), gone);
            e.shutdown().unwrap();
        }
    }
}
