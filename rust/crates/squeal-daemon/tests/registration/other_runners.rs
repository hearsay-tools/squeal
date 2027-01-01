//! 032-736. A second worktree with an equal environment takes over the passes
//! of pytest, and of every runner in a container, as it does those of
//! node:test here. So does an earlier state of the same worktree.
use super::fixture::*;
use crate::common::git;
use squeal_daemon::{
    registration::{Handle, Owners},
    socket::Settings,
};
use squeal_engine::outcomes::{Known, Outcome};
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::Command,
};

mod asked;
mod gone;
mod paid;
mod pruned;
#[path = "../../../squeal-engine/tests/assembly/python.rs"]
mod python;
mod reads;
mod reasons;
mod refused;
mod scores;
mod second;

/// `python.rs` writes to the `repo` of this folder.
struct Scratch(PathBuf);
impl Scratch {
    fn write(&self, file: &str, body: &str) {
        fs::write(self.0.join("repo").join(file), body).unwrap();
    }
}

/// The Docker commands of a container for each worktree. The commands inside
/// run here, in the worktree that the call names. `$HOME/js` holds its Node.
const DOCKER: &str = include_str!("other_runners/docker.sh");

#[derive(Clone, Copy, PartialEq, Debug)]
enum Runner {
    Pytest,
    PytestInContainer,
    NodeInContainer,
}
use Runner::*;

fn id(root: &Path) -> String {
    worktree_id_of_real_path(root.to_str().unwrap())
}

struct Two {
    repo: Repo,
    peer: PathBuf,
    pool: Owners,
    runner: Runner,
}

impl Two {
    fn new(runner: Runner, test: &str) -> Self {
        Self::with(runner, test, |_| {}, |_| {})
    }

    /// `both` completes the environment of each worktree, `other` changes that
    /// of the second one.
    fn with(runner: Runner, test: &str, both: impl Fn(&Scratch), other: impl Fn(&Scratch)) -> Self {
        let file = Self::file_of(runner);
        let env = |home: &Path| {
            let t = Scratch(home.into());
            python::python(&t);
            // Python writes the path of the environment here, uv does not.
            let cfg = home.join("repo/.venv/pyvenv.cfg");
            let text = fs::read_to_string(&cfg).unwrap();
            let lines = text.lines().filter(|l| !l.starts_with("command = "));
            fs::write(cfg, lines.collect::<Vec<_>>().join("\n")).unwrap();
            both(&t);
            t
        };
        let repo = Repo::init(|root| {
            env(root.parent().unwrap());
            fs::remove_file(root.join("test_sample.py")).unwrap();
            fs::write(root.join(file), test).unwrap();
            let place = if runner == Pytest {
                ""
            } else {
                r#","container":"backend""#
            };
            let project = match runner {
                NodeInContainer => {
                    format!(r#""nodeTest":[{{"name":"app","include":["*.test.mjs"]{place}}}]"#)
                }
                _ => format!(
                    r#""pytest":[{{"name":"app","include":["test_*.py"],"python":".venv/bin/python"{place}}}]"#
                ),
            };
            let config = format!(
                r#"{{{project},"containers":{{"backend":{{"image":"demo","keyMode":"image-id"}}}},
                "baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
            );
            fs::write(root.join("squeal.config.json"), config).unwrap();
        });
        let home = repo.root.parent().unwrap();
        let peer = repo.linked();
        let there = home.join("there");
        fs::create_dir(&there).unwrap();
        symlink(&peer, there.join("repo")).unwrap();
        let t = env(&there);
        git(&peer, &["checkout", "-q", "."]);
        git(&peer, &["clean", "-qfd", "*.py"]);
        other(&t);
        let bin = home.join("bin");
        fs::create_dir(&bin).unwrap();
        fs::write(bin.join("docker"), DOCKER).unwrap();
        fs::set_permissions(bin.join("docker"), fs::Permissions::from_mode(0o755)).unwrap();
        let consent = r#"{"enabled":true,"targets":["backend"]}"#;
        let allow = [&repo.root, &peer].map(|r| format!("{r:?}:{consent}"));
        fs::create_dir_all(home.join(".config/squeal")).unwrap();
        fs::write(
            home.join(".config/squeal/containers.json"),
            format!(r#"{{"allow":{{{}}}}}"#, allow.join(",")),
        )
        .unwrap();
        if runner == NodeInContainer {
            let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
            let line = format!("{}\n", node.parent().unwrap().display());
            fs::write(home.join("js"), line).unwrap();
        }
        let (pool, _) = single_slot(&repo);
        Self {
            repo,
            peer,
            pool,
            runner,
        }
    }

    fn file_of(runner: Runner) -> &'static str {
        match runner {
            NodeInContainer => "x.test.mjs",
            _ => "test_x.py",
        }
    }

    fn write(&self, root: &Path, test: &str) {
        fs::write(root.join(Self::file_of(self.runner)), test).unwrap();
    }

    fn settings(&self, root: &Path) -> Settings {
        let mut s = settings(root);
        s.node = PathBuf::new();
        s.env = [("PATH".into(), self.bin().into())].into();
        s
    }

    fn bin(&self) -> PathBuf {
        self.repo.root.parent().unwrap().join("bin")
    }

    fn start(&self, root: &Path) -> Handle {
        self.pool.start(self.settings(root)).unwrap()
    }

    fn runs(&self, root: &Path) -> i64 {
        let sql = "SELECT count(*) FROM runs WHERE worktree_id=?";
        self.repo
            .read(|tx| tx.query_row(sql, [id(root)], |r| r.get(0)))
    }
}

/// The result that the engine itself has as current, once it is of another
/// key than `from`. A refresh would start a listing each time.
fn current(h: &Handle, from: Option<&Known>) -> Known {
    let mut known = None;
    wait(|| {
        let mut d = h.status(true, end()).unwrap().detail.unwrap();
        let Some(f) = d.files.pop() else { return false };
        known = f.known.filter(|k| {
            f.current
                && !f.looks_again
                && k.key.as_ref() == Some(&f.key)
                && from.is_none_or(|o| o.key != k.key)
        });
        known.is_some()
    });
    known.unwrap()
}

fn end_all(all: impl IntoIterator<Item = Handle>) {
    for h in all {
        assert!(!h.retire(end()).unwrap().failed);
    }
}

fn failed(k: &Known) -> bool {
    k.states.iter().any(|s| s.outcome == Outcome::Fail)
}

fn pass(runner: Runner) -> &'static str {
    match runner {
        NodeInContainer => "import test from 'node:test';test('works',()=>{});",
        _ => "def test_works():\n    assert True\n",
    }
}

fn fail(runner: Runner) -> &'static str {
    match runner {
        NodeInContainer => "import test from 'node:test';test('works',()=>{throw Error('red')});",
        _ => "def test_works():\n    assert False\n",
    }
}

fn a_second_worktree(runner: Runner) {
    let two = Two::new(runner, pass(runner));
    let first = two.start(&two.repo.root);
    let there = current(&first, None);
    assert_eq!(there.run.worktree, id(&two.repo.root));
    let second = two.start(&two.peer);
    assert_eq!(current(&second, None), there);
    // Another listing keeps it.
    fs::write(two.peer.join("later.txt"), "").unwrap();
    second.refresh(true, end()).unwrap();
    assert_eq!(current(&second, None), there);
    assert_eq!(two.runs(&two.peer), 0);
    end_all([second, first]);
}

#[test]
fn a_second_worktree_takes_over_pytest() {
    a_second_worktree(Pytest);
}

#[test]
fn a_second_worktree_takes_over_pytest_in_a_container() {
    a_second_worktree(PytestInContainer);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_second_worktree_takes_over_node_test_in_a_container() {
    a_second_worktree(NodeInContainer);
}

/// An edit and its undo need one run.
#[test]
fn an_earlier_state_of_this_worktree_is_taken_over() {
    for runner in [Pytest, PytestInContainer] {
        let two = Two::new(runner, pass(runner));
        let root = two.repo.root.clone();
        let h = two.start(&root);
        let before = current(&h, None);
        two.write(&root, fail(runner));
        let red = current(&h, Some(&before));
        assert!(failed(&red));
        two.write(&root, pass(runner));
        let back = current(&h, Some(&red));
        assert_eq!(
            (&back.key, &back.run),
            (&before.key, &before.run),
            "{runner:?}"
        );
        // The new failure ran once more.
        assert_eq!(two.runs(&root), 3, "{runner:?}");
        end_all([h]);
    }
}

fn with_coverage(root: &Path) {
    let config = fs::read_to_string(root.join("squeal.config.json")).unwrap();
    let on = r#""coverage":{"enabled":true},"complexity":{"enabled":true,"include":["subject.js","subject.py"]}"#;
    let config = config.replace(r#""coverage":{"enabled":false}"#, on);
    fs::write(root.join("squeal.config.json"), config).unwrap();
}

/// 032-726. Its runs measure nothing, also with coverage on. So its source is
/// unknown at once, and waits for no record.
#[test]
fn pytest_gives_no_record() {
    let test = "from subject import f\n\ndef test_works():\n    f()\n";
    let two = Two::new(Pytest, test);
    let source = two.repo.root.join("subject.py");
    fs::write(source, "def f():\n    return 1\n").unwrap();
    with_coverage(&two.repo.root);
    let h = two.start(&two.repo.root);
    current(&h, None);
    wait(|| h.last().unwrap().analysis[0].revision.is_some());
    let stats = h.last().unwrap().coverage;
    assert_eq!((stats.helpers, stats.commits, stats.drops), (0, 0, 0));
    wait(|| {
        squeal_daemon::writer::snapshot(&two.repo.scratch, squeal_store::StoreKind::Code, |tx| {
            tx.query_row(
                r#"SELECT count(*)=1 FROM meta WHERE key LIKE 'coverage:%'
                   AND json_extract(value,'$.files."subject.py".cause')='no-record'
                   AND json_extract(value,'$.files."subject.py".runners[0]')='pytest'"#,
                [],
                |r| r.get(0),
            )
        })
        .unwrap()
    });
    end_all([h]);
}

/// 032-726. A run in a container gives no record. Its source is unknown then,
/// and does not wait for one without end.
#[test]
#[ignore = "requires paired Node executables"]
fn a_run_in_a_container_leaves_its_source_without_a_record() {
    use super::coverage::every_runner::{aged, unknown};
    let two = Two::new(
        NodeInContainer,
        "import test from 'node:test';import {f} from './subject.js';test('works',()=>{f()});",
    );
    let root = &two.repo.root;
    fs::write(root.join("package.json"), r#"{"type":"module"}"#).unwrap();
    fs::write(root.join("subject.js"), "export const f=()=>1;").unwrap();
    with_coverage(root);
    let h = two.start(root);
    let known = current(&h, None);
    end_all([h]);
    aged(&two.repo, 60_000);
    let h = two.start(root);
    wait(|| unknown(&two.repo));
    assert_eq!(current(&h, None).run, known.run);
    end_all([h]);
}
