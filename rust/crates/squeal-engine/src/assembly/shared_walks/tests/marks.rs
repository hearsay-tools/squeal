//! 032-1413. What ends the memory that this worktree has made a walk. Each
//! change is one while no daemon runs: the next one only sees the files.
use super::*;
use std::fs;

/// A worktree as `git worktree add` makes it, with an installed Vitest and plugin.
fn worktree(name: &str) -> Repo {
    let r = Repo::new(name);
    r.write(".git", "gitdir: /clone/.git/worktrees/one\n");
    r.write(
        "package.json",
        r#"{"type":"module","devDependencies":{"plugin":"1","vitest":"1"}}"#,
    );
    for package in ["vitest", "plugin"] {
        let at = format!("node_modules/{package}/package.json");
        r.write(&at, &format!(r#"{{"name":"{package}","version":"1.0.0"}}"#));
    }
    r
}

/// Removes the worktree and makes it again.
fn again(r: &Repo) {
    let text = fs::read(r.0.join(".git")).unwrap();
    fs::remove_file(r.0.join(".git")).unwrap();
    // The clock of a file system has steps.
    std::thread::sleep(Duration::from_millis(20));
    fs::write(r.0.join(".git"), text).unwrap();
}

/// The first daemon makes its walk, stores it for the others and marks it.
fn made(r: &Repo, memory: &Memory) {
    store(r, memory);
    mark(r, memory);
}
fn mark(r: &Repo, memory: &Memory) {
    let p = [project()];
    let (mut tree, now) = look(&r.0, NODE, &p).unwrap();
    let kept = keepable(&mut tree, (&now, &now), &p, vec![(walk(r), LATER)]);
    let marks = marked(&now, &now, &kept);
    memory.mark(&r.0, marks.as_flattened()).unwrap();
}

#[derive(Debug, PartialEq)]
enum Next {
    /// Takes its walk over, and that is all.
    Knows,
    /// Takes one over that it has not made.
    Takes,
    /// Takes one over, but has made another one in this state.
    Doubts,
    /// Takes none over: its runner makes it.
    Walks,
}
use Next::*;

/// What the next daemon of this worktree does.
fn next_with(r: &Repo, memory: &Memory, node: &str, p: Project) -> Next {
    let p = [p];
    let (mut tree, seen) = look(&r.0, node, &p).unwrap();
    let files = [TestFileRef::new("app", "a.test.ts")];
    let taken = take(memory, &r.0, &mut tree, &seen, &p, &files);
    match (taken.walks.len(), taken.own.len(), taken.replaced.len()) {
        (1, 1, 0) => Knows,
        (1, 0, 0) => Takes,
        (1, 0, 1) => Doubts,
        (0, 0, 0) => Walks,
        other => panic!("{other:?}"),
    }
}
fn next(r: &Repo, memory: &Memory) -> Next {
    next_with(r, memory, NODE, project())
}

type Change = (&'static str, fn(&Repo), Next);

#[test]
fn a_change_while_no_daemon_ran_ends_it() {
    let vitest = "node_modules/vitest/package.json";
    let changes: [Change; 12] = [
        ("nothing", |_| {}, Knows),
        (
            "a file that is no part of it",
            |r| r.write("README.md", "x"),
            Knows,
        ),
        (
            "another version of Vitest, put there by hand",
            |r| {
                r.write(
                    "node_modules/vitest/package.json",
                    r#"{"name":"vitest","version":"1.0.1"}"#,
                );
            },
            Walks,
        ),
        (
            "another version of a plugin, put there by hand",
            |r| {
                r.write(
                    "node_modules/plugin/package.json",
                    r#"{"name":"plugin","version":"1.0.1"}"#,
                );
            },
            Walks,
        ),
        (
            "a plugin that is gone",
            |r| fs::remove_dir_all(r.0.join("node_modules/plugin")).unwrap(),
            Walks,
        ),
        (
            "the lockfile",
            |r| {
                r.write(
                    "node_modules/.pnpm/lock.yaml",
                    "lockfileVersion: '9.0'\npackages:\n  a@1.0.0: {}\n",
                );
            },
            Walks,
        ),
        ("a file of the settings", |r| r.write(".env", "A=2"), Walks),
        (
            "a linked package",
            |r| r.write("packages/p/main.js", "import 'q';"),
            Walks,
        ),
        (
            "where a package link leads",
            |r| r.link("node_modules/p", "../packages/q"),
            Walks,
        ),
        (
            "a file of the walk",
            |r| r.write("src/a.ts", "import 'q';"),
            Walks,
        ),
        (
            "the worktree was removed, and made again at the same path",
            again,
            Takes,
        ),
        (
            "nothing tells which worktree it is",
            |r| fs::remove_file(r.0.join(".git")).unwrap(),
            Takes,
        ),
    ];
    for (n, (what, change, then)) in changes.into_iter().enumerate() {
        let (r, memory) = (worktree(&format!("marks-{n}")), Memory::default());
        assert!(r.0.join(vitest).exists());
        made(&r, &memory);
        assert_eq!(next(&r, &memory), Knows, "{what}, before");
        change(&r);
        assert_eq!(next(&r, &memory), then, "{what}");
    }
}

/// Its `.git` is a folder, and has the marks.
#[test]
fn the_first_worktree_of_a_clone_knows_too() {
    let (r, memory) = (worktree("marks-clone"), Memory::default());
    fs::remove_file(r.0.join(".git")).unwrap();
    r.write(".git/HEAD", "ref: refs/heads/main\n");
    made(&r, &memory);
    r.write(".git/HEAD", "ref: refs/heads/other\n");
    assert_eq!(next(&r, &memory), Knows);
}

/// Changed and changed back is the state that it was made in.
#[test]
fn a_branch_that_comes_back_is_known_again() {
    let (r, memory) = (worktree("marks-back"), Memory::default());
    made(&r, &memory);
    let old = fs::read_to_string(r.0.join("src/late.js.jsx")).unwrap();
    r.write("src/late.js.jsx", "2;");
    assert_eq!(next(&r, &memory), Walks);
    made(&r, &memory);
    assert_eq!(next(&r, &memory), Knows);
    r.write("src/late.js.jsx", &old);
    assert_eq!(next(&r, &memory), Knows);
}

#[test]
fn another_runner_or_version_of_squeal_ends_it() {
    let (r, memory) = (worktree("marks-runner"), Memory::default());
    made(&r, &memory);
    assert_eq!(next(&r, &memory), Knows);
    assert_eq!(next_with(&r, &memory, "v27", project()), Walks);
    // `Project::of` puts the versions of Squeal, Vitest and the adapter and the
    // resolved settings in there.
    let other = Project {
        said: [1; 32],
        ..project()
    };
    assert_eq!(next_with(&r, &memory, NODE, other), Walks);
}

/// The store holds another list, whoever put it there. Most have the same print.
#[test]
fn a_list_that_was_changed_in_the_store_is_in_doubt() {
    type Change = fn(&mut Closure);
    fn module(c: &mut Closure) -> &mut FileImports {
        Arc::get_mut(&mut c.imports.as_mut().unwrap()[1]).unwrap()
    }
    fn packages(c: &mut Closure) -> &mut RunnerPackages {
        c.packages.as_mut().unwrap()
    }
    let changes: [(&str, Change); 8] = [
        ("a path twice", |c| c.paths.push(c.paths[0].clone())),
        ("a module less", |c| drop(c.imports.as_mut().unwrap().pop())),
        ("the bytes of a module", |c| {
            module(c).sha1 = "0".repeat(40);
        }),
        ("an import less", |c| module(c).static_paths.clear()),
        ("a later import less", |c| module(c).dynamic.clear()),
        ("another kind of package", |c| {
            packages(c).imports[0].manifest = true;
        }),
        ("a builtin more", |c| packages(c).builtins.push("fs".into())),
        ("a package of the runner", |c| {
            packages(c).runner.push(package("x"));
        }),
    ];
    for (what, change) in changes {
        let (r, memory) = (worktree("marks-list"), Memory::default());
        made(&r, &memory);
        assert_eq!(next(&r, &memory), Knows);
        change(&mut memory.0.lock().unwrap()[0].2);
        assert_eq!(next(&r, &memory), Doubts, "{what}");
    }
    // These have another print too.
    let others: [Change; 2] = [|c| drop(c.paths.pop()), |c| packages(c).imports.clear()];
    for change in others {
        let (r, memory) = (worktree("marks-list"), Memory::default());
        made(&r, &memory);
        change(&mut memory.0.lock().unwrap()[0].2);
        assert_eq!(next(&r, &memory), Walks);
    }
}

#[test]
fn of_two_worktrees_only_the_one_that_made_it_knows() {
    let memory = Memory::default();
    let (a, b) = (worktree("marks-a"), worktree("marks-b"));
    made(&a, &memory);
    assert_eq!(next(&b, &memory), Takes);
    // Not even with the file of the other one.
    let marks = memory.marks(&a.0);
    memory
        .mark(&b.0, &marks.into_iter().collect::<Vec<_>>())
        .unwrap();
    assert_eq!(next(&b, &memory), Takes);
    mark(&b, &memory);
    assert_eq!([next(&a, &memory), next(&b, &memory)], [Knows, Knows]);
}

/// It is not the worktree any more that the walks were asked for in.
#[test]
fn a_change_since_the_question_gives_no_mark() {
    let r = worktree("marks-since");
    let p = [project()];
    let before = seen(&r, &p[0]);
    again(&r);
    let (mut tree, now) = look(&r.0, NODE, &p).unwrap();
    let kept = keepable(&mut tree, (&before, &now), &p, vec![(walk(&r), LATER)]);
    assert_eq!(kept.len(), 1, "the files are the same");
    assert!(marked(&before, &now, &kept).is_empty());
    assert_eq!(marked(&now, &now, &kept).len(), 1);
}

/// Its own plugin can lead an import by something that no mark tells of. So it
/// has none, and one that is there proves nothing.
#[test]
fn a_project_that_cannot_be_sure_of_its_plugins_has_no_marks() {
    let (r, memory) = (worktree("marks-doubted"), Memory::default());
    made(&r, &memory);
    let doubted = || Project {
        doubted: true,
        ..project()
    };
    assert_eq!(next(&r, &memory), Knows);
    assert_eq!(next_with(&r, &memory, NODE, doubted()), Takes);
    let p = [doubted()];
    let (mut tree, now) = look(&r.0, NODE, &p).unwrap();
    let kept = keepable(&mut tree, (&now, &now), &p, vec![(walk(&r), LATER)]);
    assert_eq!(kept.len(), 1);
    assert!(marked(&now, &now, &kept).is_empty());
}
