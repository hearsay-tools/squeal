//! 032-525: a saved result reaches a batch while another run settles. The
//! lane is scripted: it holds its next list until the test lets it go, so the
//! window between a run's last test and its acknowledgement stays open.
use super::*;

#[path = "settling_tree.rs"]
mod tree;
use tree::*;

#[test]
#[ignore = "requires paired Node executables"]
fn a_saved_change_is_told_once_while_another_run_settles() {
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "broken", "fail");
    t.window(&f, "b.test.mjs");
    told(t.batch(&f), FAILED, "a.test.mjs");
    t.silent(&f);
    t.release("testFiles");
    t.settled(&f, "b.test.mjs", "pass");
    t.silent(&f);

    t.edit(&f, "a.test.mjs", "repaired", "pass");
    t.window(&f, "c.test.mjs");
    told(t.batch(&f), FIXED, "a.test.mjs");
    t.silent(&f);
    t.release("testFiles");
    t.settled(&f, "c.test.mjs", "pass");
    t.silent(&f);
}

/// The disk is compared before the answer leaves, whoever changed it: an edit,
/// or the finished run itself.
#[test]
#[ignore = "requires paired Node executables"]
fn a_result_whose_inputs_moved_in_the_window_is_not_told() {
    type Move = fn(&Path);
    let moves: [(&str, Move); 4] = [
        ("edited", |root| {
            fs::write(root.join("a.test.mjs"), format!("{PASS}// again")).unwrap()
        }),
        ("deleted", |root| {
            fs::remove_file(root.join("a.test.mjs")).unwrap()
        }),
        ("a new test file", |root| {
            fs::write(root.join("new.test.mjs"), PASS).unwrap()
        }),
        ("another configuration", |root| {
            let path = root.join("squeal.config.json");
            let text = fs::read_to_string(&path).unwrap();
            fs::write(path, text.replace("**/*.test.mjs", "**/[a-d].test.mjs")).unwrap()
        }),
    ];
    thread::scope(|scope| {
        for (what, change) in moves {
            scope.spawn(move || {
                let (f, t) = start(peer_config());
                t.edit(&f, "a.test.mjs", "broken", "fail");
                t.window(&f, "b.test.mjs");
                change(&t.root);
                eprintln!("{what}");
                t.untold(&f);
                t.untold(&f);
            });
        }
    });
}

/// The disk cannot show another runner environment. The lane names it before
/// the walks that follow, and from then on the old publication is refused.
#[test]
#[ignore = "requires paired Node executables"]
fn a_lane_that_answers_differently_ends_the_window() {
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "broken", "fail");
    t.window(&f, "b.test.mjs");
    fs::write(t.home.join("resolved"), r#"{"another":true}"#).unwrap();
    t.hold("closure");
    t.release("testFiles");
    wait(|| t.held("closure") > 0);
    t.untold(&f);
}

/// What the finished run read before any test file is an input of every file.
#[test]
#[ignore = "requires paired Node executables"]
fn a_startup_input_the_run_found_ends_the_window() {
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "broken", "fail");
    fs::write(t.home.join("startup"), "tracked").unwrap();
    t.window(&f, "b.test.mjs");
    t.untold(&f);
}

/// Its old failure is untold, the run that just ended fixed it at the same key.
#[test]
#[ignore = "requires paired Node executables"]
fn the_old_failure_of_the_finished_run_itself_is_not_told() {
    let (f, t) = start(peer_config());
    t.edit(&f, "a.test.mjs", "broken", "fail");
    fs::write(t.home.join("fails"), "").unwrap();
    t.hold("testFiles");
    let force = Request::Explicit {
        root: t.root.clone(),
        registration: t.id.clone(),
        action: crate::socket::Explicit::Force(vec![TestFileRef::new("app", "a.test.mjs")]),
    };
    let before = t.held("testFiles");
    f.service.dispatch(force, end()).unwrap();
    wait(|| t.held("testFiles") > before);
    t.untold(&f);
    t.release("testFiles");
    t.settled(&f, "a.test.mjs", "pass");
    t.silent(&f);
}

/// Two worktrees with a lane each, both in the window at once.
#[test]
#[ignore = "requires paired Node executables"]
fn a_second_worktree_gets_its_own_news_only() {
    let (f, first) = start(peer_config());
    let root = first.root.parent().unwrap().join("peer");
    repo::git(
        &first.root,
        &["worktree", "add", "-q", "--detach", "../peer"],
    );
    files(&root);
    let mut s = f.settings.clone();
    s.root = root.clone();
    let home = root.parent().unwrap().join("peer-lane");
    lane(&mut s, home.clone(), peer_config());
    let reply = f.service.register(s, None, end()).unwrap();
    let second = Tree {
        root,
        home,
        id: reply["registration"].as_str().unwrap().into(),
        session: "peer".into(),
    };
    second.introduce(&f);
    first.edit(&f, "a.test.mjs", "broken", "fail");
    second.request(&f, "b.test.mjs");
    second.settled(&f, "b.test.mjs", "pass");
    first.window(&f, "c.test.mjs");
    second.window(&f, "d.test.mjs");
    second.silent(&f);
    told(first.batch(&f), FAILED, "a.test.mjs");
    first.silent(&f);
    second.silent(&f);
    for (t, name) in [(&first, "c.test.mjs"), (&second, "d.test.mjs")] {
        t.release("testFiles");
        t.settled(&f, name, "pass");
        t.silent(&f);
    }
}
