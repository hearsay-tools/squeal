//! 032-1021. A test that looks into the worktree's `.git` has what `HEAD` says as an
//! input: its pass holds for that branch, wherever the run took place. The settings
//! and the commit are inputs of who reads them, and nothing else in there is one.
use super::git_entry::{link, with_git, with_jest};
use super::missed_there::{held, there};
use super::owed::seed_of;
use super::scratch::{git, gives_up, paused, project, saves, spec};
use super::*;

/// As a tool finds its repository from a folder below it: `.git` is a file in a
/// linked worktree, and the machine has a folder.
const WALK_UP: &str = "const path=await import('node:path');let d=path.resolve('a/b');\
while(!fs.existsSync(path.join(d,'.git'))&&d!==path.dirname(d))d=path.dirname(d);\
const g=path.join(d,'.git');const dir=fs.statSync(g).isFile()?path.resolve(d,/gitdir: (.*)/.exec(fs.readFileSync(g,'utf8'))[1]):g;\
if(!fs.readFileSync(path.join(dir,'HEAD'),'utf8'))throw Error('empty');";
/// What a tool asks that reads the repository without a `git`.
const TOOL: &str = "const text=p=>{try{return fs.readFileSync('.git/'+p,'utf8').trim()}catch{return ''}};\
fs.statSync('.git');text('config');for(const p of ['commondir','config.worktree','reftable/tables.list'])fs.existsSync('.git/'+p);\
const head=text('HEAD');if(head.startsWith('ref: '))text(head.slice(5));";
const READ_HEAD: &str = "fs.existsSync('.git');try{fs.readFileSync('.git/HEAD')}catch{}";
/// The same without a question for `.git` itself (032-872).
const ONLY_HEAD: &str = "try{fs.readFileSync('.git/HEAD')}catch{}";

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
        "fs.existsSync('.git');try{fs.statSync('.git/HEAD')}catch{}",
        "fs.realpathSync('.git');",
        "try{fs.readFileSync('.git','utf8')}catch{}",
        READ_HEAD,
        ONLY_HEAD,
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

pub(super) fn commit(t: &Scratch, what: &str) {
    let user = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    let commit = ["commit", "-q", "--allow-empty", "-m", what];
    git(t, &[&user[..], &commit].concat());
}

/// Who reads the settings or the commit runs again when they change, and no other.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_settings_and_the_commit_are_inputs_of_who_reads_them() {
    let commit_file = "fs.statSync('.git');try{fs.readFileSync('.git/refs/heads/one')}catch{}";
    for (body, config, id) in [
        (READ_HEAD, false, false),
        (
            "fs.statSync('.git');fs.readFileSync('.git/config');",
            true,
            false,
        ),
        (
            "fs.existsSync('.git/commondir');fs.statSync('.git');",
            true,
            false,
        ),
        (
            "fs.existsSync('.git');fs.existsSync('.git/reftable/tables.list');",
            true,
            false,
        ),
        (commit_file, false, true),
        (ONLY_HEAD, false, false),
        ("fs.readFileSync('.git/config');", true, false),
        (
            "try{fs.readFileSync('.git/refs/heads/one')}catch{}",
            false,
            true,
        ),
        (TOOL, true, true),
    ] {
        println!("{body}");
        let (t, mut e) = with_git("git-inputs", false, body);
        switch(&t, "one");
        e.reconcile();
        saves(&mut e);
        let moves = |e: &mut WorktreeEngine, moved: bool| {
            if moved {
                let was = key(e);
                e.reconcile();
                saves(e);
                assert_ne!(key(e), was);
            }
            stays(e);
        };
        git(&t, &["config", "test.allowed", "no"]);
        moves(&mut e, config);
        // The tool reads that file too, and then no key holds all of it.
        if body != TOOL {
            t.write(".git/config.worktree", "[test]\n");
            moves(&mut e, config);
            fs::remove_file(t.0.join("repo/.git/config.worktree")).unwrap();
            moves(&mut e, config);
        }
        for what in ["first", "second"] {
            commit(&t, what);
            moves(&mut e, id);
        }
        // The ref file is gone, and the next commit makes it again.
        git(&t, &["pack-refs", "--all"]);
        moves(&mut e, id);
        commit(&t, "third");
        moves(&mut e, id);
        e.shutdown().unwrap();
    }
}

/// One of each kind: a list, a question, a read, a write, a copy, a command, a link.
const UNHELD: [(&str, &str); 15] = [
    ("fs.readdirSync('.git');", "readdirSync .git"),
    (
        "fs.statSync('.git');fs.readdirSync('.git');",
        "readdirSync .git",
    ),
    (
        "for await(const _ of await fs.promises.opendir('.git'));",
        "opendir .git",
    ),
    (
        "fs.existsSync('.git/packed-refs');",
        "existsSync .git/packed-refs",
    ),
    (
        "fs.existsSync('.git/MERGE_HEAD');",
        "existsSync .git/MERGE_HEAD",
    ),
    (
        "fs.existsSync('.git/refs/heads/two');",
        "existsSync .git/refs/heads/two",
    ),
    (
        "fs.existsSync('.git/logs/HEAD');",
        "existsSync .git/logs/HEAD",
    ),
    ("fs.statSync('.git/refs');", "statSync .git/refs"),
    (
        "fs.closeSync(fs.openSync('.git/index','r'));",
        "openSync .git/index",
    ),
    (
        "fs.readFileSync('.git/HEAD');fs.readFileSync('.git/index');",
        "readFileSync .git/index",
    ),
    (
        "fs.writeFileSync('.git/note','');",
        "writeFileSync .git/note",
    ),
    (
        "fs.appendFileSync('.git/config','');",
        "appendFileSync .git/config",
    ),
    (
        "fs.cpSync('.git','../copy',{recursive:true});",
        "cpSync .git",
    ),
    ("execFileSync('/bin/ls',['.git']);", "a command with .git"),
    ("fs.statSync('link');", "statSync .git"),
];

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_look_that_no_key_holds_saves_nothing_and_is_named() {
    for (body, look) in UNHELD {
        println!("{body}");
        let body = &format!("fs.existsSync('.git');{body}");
        let t = Scratch::new("git-unheld");
        project(&t, "", &[], &[], body);
        std::os::unix::fs::symlink(".git", t.0.join("repo/link")).unwrap();
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        gives_up(&mut e, &format!("{NOT_HELD} ({look}"));
        e.shutdown().unwrap();
    }
}
const NOT_HELD: &str = "3 runs in a row looked at names in .git that no key holds";

/// 032-872. A name below `.git` is a look into it, also of a test that never asks for
/// `.git` itself: its key said nothing of it, and the pass stayed.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_asks_only_for_other_names_in_git_is_not_saved() {
    for (body, look) in [
        ("fs.readFileSync('.git/index');", "readFileSync .git/index"),
        (
            "fs.existsSync('.git/packed-refs');",
            "existsSync .git/packed-refs",
        ),
        (
            "execFileSync('/bin/cat',['.git/HEAD']);",
            "a command with .git/HEAD",
        ),
    ] {
        println!("{body}");
        let (_t, mut e) = with_git("git-below", false, body);
        gives_up(&mut e, &format!("{NOT_HELD} ({look}"));
        e.shutdown().unwrap();
        // A machine gets no index.
        let body = &format!("try{{{body}}}catch{{}}");
        let (_t, mut e) = on_machine("git-there-below", false, ONE, body);
        for _ in 0..3 {
            assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
        }
        e.shutdown().unwrap();
    }
}

/// As `rsync --exclude .git`: a program that gets the name may never look.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_command_with_git_alone_is_saved_as_ever() {
    let (t, mut e) = with_git("git-named", false, "execFileSync('/bin/echo',['.git']);");
    assert_eq!(result(&mut e, 0).files[0].decision, Decision::Accepted);
    assert!(e.keyed_git().is_none());
    switch(&t, "two");
    git(&t, &["config", "test.allowed", "no"]);
    stays(&mut e);
    e.shutdown().unwrap();
}

/// `git pack-refs` makes a name in `.git`, and the branch stays. The pass from
/// before must not answer, also not after a restart.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_list_of_git_never_answers_for_another_one() {
    let list = "if(fs.readdirSync('.git').includes('packed-refs'))throw Error('packed');";
    let stat = format!("fs.statSync('.git');{list}");
    for (jest, body) in [(false, list), (false, &stat), (true, list), (true, &stat)] {
        println!("{jest} {body}");
        let (_home, t) = if jest {
            let (home, t) = with_jest("git-list", body);
            (Some(home), t)
        } else {
            let t = Scratch::new("git-list");
            project(&t, "", &[], &[], body);
            (None, t)
        };
        commit(&t, "one");
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        gives_up(&mut e, NOT_HELD);
        git(&t, &["pack-refs", "--all"]);
        assert!(t.0.join("repo/.git/packed-refs").is_file());
        e.shutdown().unwrap();
        let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
        for _ in 0..3 {
            assert_ne!(result(&mut e, 0).files[0].decision, Decision::Accepted);
            assert!(!e.status().files[0].current);
        }
        e.shutdown().unwrap();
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
    for body in [WALK_UP, READ_HEAD, ONLY_HEAD, "fs.realpathSync('.git');"] {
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
            commit(&t, "one");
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

/// Each run with what its report says of `.git`.
fn told(e: &mut WorktreeEngine) -> Decision {
    let mut last = String::new();
    let mut show = |e: &WorktreeEngine| {
        let report = e.learned();
        let rows = report.iter().flat_map(|v| v["observed"].as_array());
        for row in rows.flatten().map(squeal_json::to_string) {
            if row != last {
                println!("  row {row}");
                last = row;
            }
        }
    };
    let mut batch = None;
    until(|| {
        show(e);
        batch = pump(e, 0);
        batch.is_some()
    });
    show(e);
    let batch = batch.unwrap();
    let file = &batch.files[0];
    println!(
        "  {:?} on {:?}, key {}",
        file.decision, file.remote, file.key
    );
    if file.decision == Decision::Accepted {
        assert_eq!(file.remote.as_deref(), Some("fake"));
    }
    file.decision
}

/// The settings that `git init` writes on a machine with Linux, here and there. On a
/// Mac it adds `ignorecase` and `precomposeunicode`, and such a text is refused.
fn plain_settings(t: &Scratch) {
    const PLAIN: &str = "[core]\n\trepositoryformatversion = 0\n\tfilemode = true\n\tbare = false\n\tlogallrefupdates = true\n";
    let ours = t.0.join("repo/.git/config");
    if cfg!(target_os = "linux") {
        assert_eq!(fs::read_to_string(&ours).unwrap(), PLAIN);
    }
    fs::write(ours, PLAIN).unwrap();
    fs::write(t.0.join("guest-config"), PLAIN).unwrap();
}

/// The three files of the issue ask for all that `TOOL` does. On the machine is the
/// plain repository that Squeal makes there, with our branch and our commit.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_tool_that_reads_the_repository_is_saved_from_a_machine() {
    let own = "has settings of its own";
    let commit_of_its_own = "the test machine has another commit checked out";
    // Also where it is what we have here: nobody tells when it changes there.
    let same = "[test]\n\tsecret = ours\n";
    for linked in [true, false] {
        for (config, id, why) in [
            ("", "", None),
            ("[user]\n\tname = other\n", "", Some(own)),
            (same, "", Some(own)),
            (
                "",
                "4b825dc642cb6eb9a060e54bf8d69288fbee4904\n",
                Some(commit_of_its_own),
            ),
        ] {
            println!("{linked} {why:?}");
            let t = Scratch::new("git-tool");
            project(&t, "", &[], &[], TOOL);
            switch(&t, "one");
            commit(&t, "one");
            let repo = |name: &str| fs::read_to_string(t.0.join("repo/.git").join(name)).unwrap();
            let put = |name: &str, text: String| fs::write(t.0.join(name), text).unwrap();
            put("guest-head", ONE.into());
            // Before we have settings of our own.
            plain_settings(&t);
            put("guest-config", repo("config") + config);
            put(
                "guest-ref",
                if id.is_empty() {
                    repo("refs/heads/one")
                } else {
                    id.into()
                },
            );
            git(&t, &["config", "test.secret", "ours"]);
            let there_too = fs::read_to_string(t.0.join("guest-config")).unwrap();
            assert_eq!(repo("config") == there_too, config == same);
            // The machine starts for an edit only.
            spec(&t, "a.test.mjs", &format!("{TOOL}//edit\n"));
            if linked {
                link(&t);
            }
            let mut e = there(&t);
            let mut runs = vec![];
            while runs.len() < 3 && runs.last() != Some(&Decision::Accepted) {
                runs.push(told(&mut e));
            }
            let file = &e.status().files[0];
            assert_eq!(file.current, why.is_none(), "{runs:?}");
            if let Some(why) = why {
                let known = file.known.as_ref().unwrap();
                let summary = known.states[0].summary.as_ref().unwrap().to_string_lossy();
                println!("  {summary}");
                assert!(summary.contains(why), "{summary}");
            } else {
                stays(&mut e);
            }
            e.shutdown().unwrap();
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_look_that_no_key_holds_saves_nothing_from_a_machine() {
    for linked in [true, false] {
        for body in [
            "fs.readdirSync('.git');",
            "fs.statSync('.git');fs.existsSync('.git/packed-refs');",
        ] {
            let (_t, mut e) = on_machine("git-there-unheld", linked, ONE, body);
            println!("{linked} {body}");
            for _ in 0..3 {
                assert_ne!(told(&mut e), Decision::Accepted);
            }
            let known = e.status().files[0].known.clone().unwrap();
            let summary = known.states[0].summary.as_ref().unwrap().to_string_lossy();
            assert!(summary.starts_with(NOT_HELD), "{summary}");
            e.shutdown().unwrap();
        }
    }
}

/// The machine is switched off, and the worktree runs its tests here again. Each of
/// these passes on the plain repository there, and says here what is not so here.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_from_a_machine_answers_here_only_where_git_is_the_same() {
    const KIND: &str = "if(!fs.statSync('.git').isDirectory())throw Error('a file');";
    const HEAD: &str = "fs.statSync('.git');fs.readFileSync('.git/HEAD');";
    const CONFIG: &str = "fs.statSync('.git');\
if(fs.readFileSync('.git/config','utf8').includes('secret'))throw Error('ours');";
    const REF: &str = "fs.statSync('.git');fs.readFileSync('.git/refs/heads/one');";
    for (body, linked, packed, same) in [
        (KIND, false, false, true),
        (KIND, true, false, false),
        (HEAD, false, false, true),
        (HEAD, true, false, false),
        (REF, false, false, true),
        (REF, false, true, false),
        (CONFIG, false, false, false),
    ] {
        println!("linked {linked}, packed {packed}: {body}");
        let t = Scratch::new("git-off");
        project(&t, "", &[], &[], body);
        switch(&t, "one");
        commit(&t, "one");
        let copy = |from: &str, to: &str| {
            fs::copy(t.0.join("repo/.git").join(from), t.0.join(to)).unwrap();
        };
        copy("HEAD", "guest-head");
        plain_settings(&t);
        copy("refs/heads/one", "guest-ref");
        git(&t, &["config", "test.secret", "ours"]);
        if packed {
            git(&t, &["pack-refs", "--all"]);
        }
        // The machine starts for an edit only.
        spec(&t, "a.test.mjs", &format!("{body}//edit\n"));
        if linked {
            link(&t);
        }
        let mut e = there(&t);
        let mut learned = None;
        let mut runs = vec![];
        until(|| {
            learned = e.learned().cloned().or(learned.take());
            let batch = pump(&mut e, 0);
            for file in batch.into_iter().flat_map(|b| b.files) {
                // Only a result that counts names its machine.
                let accepted = file.decision == Decision::Accepted;
                assert_eq!(file.remote.as_deref(), accepted.then_some("fake"));
                runs.push(file.decision);
            }
            runs.last() == Some(&Decision::Accepted)
        });
        assert!(runs.len() < 3, "{runs:?}");
        assert!(e.status().files[0].current);
        let was = key(&e);
        let mut seed = seed_of(&e, true);
        seed.observed = learned;
        e.shutdown().unwrap();

        fs::remove_file(t.0.join(".config/squeal/pools.json")).unwrap();
        let mut reg = t.reg();
        reg.incarnation = "again".into();
        let mut e = WorktreeEngine::start(reg, seed, 0).unwrap();
        if same {
            until(|| {
                assert!(pump(&mut e, 0).is_none());
                e.status().ready
            });
            assert_eq!(key(&e), was);
            assert!(e.status().files[0].current);
        } else {
            let file = result(&mut e, 0).files.remove(0);
            assert_eq!(file.remote, None);
            assert!(file.states.iter().any(|s| s.outcome == Outcome::Fail));
            assert_ne!(key(&e), was);
            // It is the result of this place, and that counts.
            assert_eq!(file.decision, Decision::Accepted);
            assert!(e.status().files[0].current);
        }
        e.shutdown().unwrap();
    }
}

/// What the text of the shared settings is, wherever they are.
fn settings(t: &Scratch) -> String {
    let own = t.0.join("repo/.git/config");
    fs::read_to_string(own)
        .unwrap_or_else(|_| fs::read_to_string(t.0.join("metadata/config")).unwrap())
}
/// Another worktree of the repository, with a branch that has no upstream yet.
fn beside(t: &Scratch) {
    commit(t, "one");
    git(t, &["init", "-q", "--bare", "../origin.git"]);
    git(t, &["remote", "add", "origin", "../origin.git"]);
    git(t, &["worktree", "add", "-q", "../other", "-b", "other"]);
}
/// Each writes a section of another branch into the settings, or takes it out.
const ELSEWHERE: [&[&str]; 3] = [
    &["-C", "../other", "push", "-q", "-u", "origin", "other"],
    &["branch", "-q", "--track", "third", "origin/other"],
    &["branch", "-q", "-D", "third"],
];
const STAT: &str = "fs.statSync('.git');fs.statSync('.git/config',{throwIfNoEntry:false});";

/// 032-1263. The machine has the settings that Squeal makes there, whatever is in
/// ours. In a clone with many worktrees these change all the time.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_push_in_another_worktree_leaves_a_pass_from_a_machine_alone() {
    for (look, linked) in [(TOOL, true), (TOOL, false), (STAT, true), (STAT, false)] {
        println!("linked {linked} {look}");
        let t = Scratch::new("git-push");
        let body = held(&t, look, "");
        project(&t, "", &[], &[], &body);
        switch(&t, "one");
        plain_settings(&t);
        // The folder moves away with it, and the other worktrees need its place.
        if linked {
            link(&t);
        }
        beside(&t);
        fs::write(t.0.join("guest-head"), ONE).unwrap();
        let dir = if linked { "metadata" } else { "repo/.git" };
        fs::copy(t.0.join(dir).join("refs/heads/one"), t.0.join("guest-ref")).unwrap();
        // The machine starts for an edit only.
        spec(&t, "a.test.mjs", &format!("{body}//edit\n"));
        let mut e = there(&t);
        saves(&mut e);
        let saved = key(&e);
        for args in ELSEWHERE {
            let was = settings(&t);
            git(&t, args);
            assert_ne!(settings(&t), was, "{args:?}");
            stays(&mut e);
        }
        assert_eq!(key(&e), saved);
        // And while the run lasts.
        fs::remove_file(t.0.join("entered")).unwrap();
        fs::write(t.0.join("gate"), "").unwrap();
        spec(&t, "a.test.mjs", &format!("{body}//next\n"));
        e.reconcile();
        paused(&t, &mut e);
        git(&t, &["branch", "-q", "--track", "late", "origin/other"]);
        fs::remove_file(t.0.join("gate")).unwrap();
        let file = result(&mut e, 0).files.remove(0);
        assert_eq!(file.decision, Decision::Accepted);
        assert_eq!(file.remote.as_deref(), Some("fake"));
        stays(&mut e);
        e.shutdown().unwrap();
    }
}

/// Here a linked worktree has no settings below its `.git`, which is a file. A run in
/// the main checkout can still tell it that this test looks at them (no case here):
/// then its key has ours, and a push ends its pass.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_push_in_another_worktree_leaves_a_pass_in_a_linked_one_alone() {
    const COMMON: &str = "const dir=/gitdir: (.*)/.exec(fs.readFileSync('.git','utf8'))[1];\
fs.statSync(dir+'/config');if(!fs.readFileSync(dir+'/config','utf8').includes('[core]'))throw Error('none');";
    for body in [TOOL, STAT, COMMON] {
        println!("{body}");
        let (t, mut e) = with_git("git-push-here", true, body);
        switch(&t, "one");
        beside(&t);
        e.reconcile();
        saves(&mut e);
        for args in ELSEWHERE {
            let was = settings(&t);
            git(&t, args);
            assert_ne!(settings(&t), was, "{args:?}");
            stays(&mut e);
        }
        e.shutdown().unwrap();
    }
}

/// 032-1263. The machine is lost, and its run takes place here (`whenLost`). The key
/// says the settings of the machine, so what passes with others is no result of it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_that_a_lost_machine_leaves_to_us_counts_only_with_its_settings() {
    for (ours, linked) in [(true, false), (false, false), (true, true)] {
        println!("ours {ours} linked {linked}");
        let t = Scratch::new("git-lost");
        let host = t.0.join("host");
        // The host that started the worker of this test.
        let body = format!(
            "fs.writeFileSync('{}',String(process.ppid));fs.statSync('.git');\
try{{fs.readFileSync('.git/config')}}catch{{}}",
            host.display()
        );
        project(&t, "", &[], &[], &body);
        switch(&t, "one");
        fs::write(t.0.join("guest-head"), ONE).unwrap();
        plain_settings(&t);
        if ours {
            git(&t, &["config", "test.secret", "ours"]);
        }
        if linked {
            link(&t);
        }
        let repo = t.0.join("repo");
        let settings = squeal_json::object! {"repositories"=>squeal_json::object!{repo.to_str().unwrap()=>squeal_json::object!{
            "target"=>"fake", "runners"=>squeal_json::array!["vitest"], "lanes"=>"all", "planning"=>"remote", "environmentMode"=>"remote-key",
            "whenLost"=>"local", "diskCheck"=>squeal_json::object!{"enabled"=>false}
        }}};
        let mut e = remote::loopback_pool(&t, Seed::default(), settings);
        saves(&mut e);
        fs::write(t.0.join("lost"), "").unwrap();
        let pid = fs::read_to_string(&host).unwrap();
        assert!(
            Command::new("/bin/kill")
                .args(["-9", &pid])
                .status()
                .unwrap()
                .success()
        );
        spec(&t, "a.test.mjs", &format!("{body}//edit\n"));
        e.reconcile();
        if ours || linked {
            for _ in 0..3 {
                let file = result(&mut e, 0).files.remove(0);
                assert_ne!(file.decision, Decision::Accepted);
                assert_eq!(file.remote, None);
            }
            let file = &e.status().files[0];
            assert!(!file.current);
            let state = file.known.as_ref().unwrap().states[0].clone();
            assert_eq!(state.outcome, Outcome::Unknown);
            let why =
                "3 runs in a row ran here, and their key has the Git settings of the test machine";
            let summary = state.summary.as_ref().unwrap().to_string_lossy();
            assert!(summary.starts_with(why), "{summary}");
        } else {
            let file = result(&mut e, 0).files.remove(0);
            assert_eq!(file.decision, Decision::Accepted);
            assert_eq!(file.remote, None);
        }
        e.shutdown().unwrap();
    }
}

/// The store and an export find a result by its key alone. So that of a pass on a
/// machine is the same for all worktrees that use one, and no other has it: not one
/// that runs its tests here, whatever its settings are, and not `squeal ci`, whose
/// keys have nothing of `.git`.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_from_a_machine_has_a_key_that_no_run_here_has() {
    let of = |look: &str, machine: bool, ours: bool| {
        let t = Scratch::new("git-keys");
        project(&t, "", &[], &[], look);
        switch(&t, "one");
        fs::write(t.0.join("guest-head"), ONE).unwrap();
        plain_settings(&t);
        if ours {
            git(&t, &["config", "test.secret", "ours"]);
        }
        spec(&t, "a.test.mjs", &format!("{look}//edit\n"));
        let mut e = if machine {
            // Its own environment would be in the key, and tell them apart anyway.
            let repo = t.0.join("repo");
            let settings = squeal_json::object! {"repositories"=>squeal_json::object!{repo.to_str().unwrap()=>squeal_json::object!{
                "target"=>"fake", "runners"=>squeal_json::array!["vitest"], "lanes"=>"all", "start"=>"on-demand", "planning"=>"remote",
                "environmentMode"=>"match-local", "whenLost"=>"not-run", "diskCheck"=>squeal_json::object!{"enabled"=>false}
            }}};
            remote::loopback_pool(&t, Seed::default(), settings)
        } else {
            WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap()
        };
        let first = result(&mut e, 0).files.remove(0);
        assert_ne!(first.decision, Decision::Accepted, "it has not learned yet");
        let file = result(&mut e, 0).files.remove(0);
        assert_eq!(file.decision, Decision::Accepted);
        assert_eq!(file.remote.is_some(), machine);
        e.shutdown().unwrap();
        [first.key, file.key]
    };
    // Without a look at the settings, one key is for both.
    assert_eq!(of(READ_HEAD, true, true)[1], of(READ_HEAD, false, false)[1]);
    let [exported, there] = of(STAT, true, false);
    assert_eq!(of(STAT, true, true)[1], there);
    assert_ne!(exported, there);
    for ours in [false, true] {
        assert!(!of(STAT, false, ours).contains(&there));
    }
}
