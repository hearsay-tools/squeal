//! 032-787. The key says of the worktree's `.git` that it is there and of what
//! kind it is. A test that asked for no more has a result.
use super::later_names::follows_to;
use super::linked_modules::node_test;
use super::scratch::{git, gives_up, paused, project, saves, spec, start};
use super::*;
use std::path::Path;

const POINTER: &str = "gitdir: ../metadata\n";
const READ: &str = "const read=(p,want)=>{const got=fs.readFileSync(p,'utf8');if(got!==want)throw Error(p+' is '+got)};";
const READS: &str = "read('.git','gitdir: ../metadata\\n');";

/// Makes it a linked worktree.
fn link(t: &Scratch) {
    fs::rename(t.0.join("repo/.git"), t.0.join("metadata")).unwrap();
    t.write(".git", POINTER);
}

/// `.git` as it is in the main checkout, or in a linked worktree.
fn with_git(name: &str, linked: bool, body: &str) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    project(&t, "", &[], &[], body);
    if linked {
        link(&t);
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
    for body in [
        "fs.existsSync('.git');fs.readdirSync('.git');",
        "fs.existsSync('.git');fs.readFileSync('.git/HEAD','utf8');",
        "fs.existsSync('.git');fs.statSync('.git/HEAD');",
        "fs.realpathSync('.git');",
        "try{fs.readFileSync('.git','utf8')}catch{}",
    ] {
        println!("{body}");
        let (_t, mut e) = with_git("harmful-git", false, body);
        gives_up(
            &mut e,
            "3 runs in a row read paths no earlier run had read (.git",
        );
        e.shutdown().unwrap();
    }
}

/// 032-1021. In a linked worktree `.git` is a small file that names the folder.
/// Nothing writes it while a test runs, so its text refuses no run.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_reads_the_git_file_of_a_linked_worktree_is_saved() {
    for body in [
        READS,
        "fs.existsSync('.git');fs.closeSync(fs.openSync('.git','r'));",
        "fs.existsSync('.git');fs.copyFileSync('.git','../copy');",
        "fs.statSync('.git');execFileSync('/bin/cat',['.git']);",
        "fs.statSync('link');fs.readFileSync('link');",
        "try{fs.readFileSync('.git/HEAD')}catch{}",
    ] {
        println!("{body}");
        let (_t, mut e) = with_git("pointer", true, body);
        saves(&mut e);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn also_with_node_test() {
    let t = node_test("pointer-node");
    let head = "import fs from 'node:fs';import {test} from 'node:test';";
    t.write(
        "a.test.mjs",
        &format!("{head}test('works',()=>{{{READ}{READS}}});"),
    );
    link(&t);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    saves(&mut e);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn also_with_jest() {
    let home = Scratch::new("pointer-kit");
    let install =
        "import {installJest} from './test/helpers/jest-env.ts'; console.log(installJest(30));";
    let kit = Path::new(&cancel::fixture(&home, install)).join("node_modules/jest");
    let t = Scratch::new("pointer-jest");
    project(&t, "", &[], &[], "");
    let to = t.0.join("repo/node_modules/jest");
    std::os::unix::fs::symlink(kit.canonicalize().unwrap(), to).unwrap();
    t.write("squeal.config.json", r#"{"jest":[{"name":"kit","config":"jest.config.cjs"}],"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    t.write(
        "jest.config.cjs",
        "module.exports={testEnvironment:'node',testMatch:['<rootDir>/a.test.cjs']};",
    );
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    spec(&t, "a.test.cjs", READS);
    git(&t, &["add", "-A"]);
    link(&t);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    saves(&mut e);
    e.shutdown().unwrap();
}

/// Its text is no part of the key, so it must be the same from the start of the
/// run to the end. Also a change that is taken back counts.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_git_file_that_changes_during_the_run_refuses_it() {
    let body = format!("{READS}await pause();");
    let (t, mut e) = with_git("pointer-moves", true, &body);
    saves(&mut e);
    let other = "gitdir: ../metadata\n\n";
    for (n, writes) in [&[][..], &[other], &[other, POINTER]].iter().enumerate() {
        fs::remove_file(t.0.join("entered")).unwrap();
        t.write("../gate", "");
        spec(&t, "a.test.mjs", &format!("{body}//{n}\n"));
        e.reconcile();
        paused(&t, &mut e);
        for text in *writes {
            t.write(".git", text);
        }
        fs::remove_file(t.0.join("gate")).unwrap();
        let accepted = result(&mut e, 0).files[0].decision == Decision::Accepted;
        assert_eq!(accepted, writes.is_empty(), "{writes:?}");
        assert_eq!(e.status().files[0].current, accepted);
        t.write(".git", POINTER);
        // The next run finds it at rest.
        if !accepted {
            std::thread::sleep(Duration::from_millis(100));
            saves(&mut e);
        }
    }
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

/// The first commit and the first index are independent vetoes, even if the
/// worktree files stay the same between confirmation and journal capture.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_unborn_branch_and_absent_index_have_to_stay_that_way() {
    let t = Scratch::new("unborn");
    git(&t, &["symbolic-ref", "HEAD", "refs/heads/first"]);
    let e = pending_package_edit(&t, "import 'p';");
    assert_eq!(e.pending_withdrawal().unwrap().len(), 1);
    git(&t, &["symbolic-ref", "HEAD", "refs/heads/second"]);
    assert!(e.pending_withdrawal().is_none());
    // A broken HEAD must not let git find a matching parent repository.
    git(&t, &["init", "-q", ".."]);
    git(
        &t,
        &["-C", "..", "symbolic-ref", "HEAD", "refs/heads/first"],
    );
    t.write(".git/HEAD", "broken\n");
    assert!(e.pending_withdrawal().is_none());
    t.write(".git/HEAD", "ref: refs/heads/first\n");
    assert_eq!(e.pending_withdrawal().unwrap().len(), 1);
    git(&t, &["read-tree", "--empty"]);
    assert!(e.pending_withdrawal().is_none());
    fs::remove_file(t.0.join("repo/.git/index")).unwrap();
    assert_eq!(e.pending_withdrawal().unwrap().len(), 1);
    assert!(
        Command::new("/usr/bin/git")
            .current_dir(t.0.join("repo"))
            .env_clear()
            .env("GIT_INDEX_FILE", t.0.join("temporary-index"))
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.com",
                "commit",
                "-qm",
                "first",
                "--allow-empty"
            ])
            .status()
            .unwrap()
            .success()
    );
    assert!(!t.0.join("repo/.git/index").try_exists().unwrap());
    assert!(e.pending_withdrawal().is_none());
    e.shutdown().unwrap();
}
