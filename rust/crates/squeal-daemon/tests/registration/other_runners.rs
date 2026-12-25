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

#[path = "../../../squeal-engine/tests/assembly/python.rs"]
mod python;
mod reasons;
mod refused;

/// `python.rs` writes to the `repo` of this folder.
struct Scratch(PathBuf);
impl Scratch {
    fn write(&self, file: &str, body: &str) {
        fs::write(self.0.join("repo").join(file), body).unwrap();
    }
}

/// The Docker commands of a container for each worktree. The commands inside
/// run here, in the worktree that the call names. `$HOME/js` holds its Node.
const DOCKER: &str = r#"#!/bin/sh
set -eu
dir=$HOME
for x in "$@"; do case "$x" in --workdir=*) dir=${x#*=};; esac; done
cd "$dir"
case $1 in
version) echo 26;;
image) echo '{"Id":"sha256:abc","Architecture":"arm64","Os":"linux","Config":{"Env":["PATH=/image/bin"]}}';;
ps) for f in "$HOME"/live.*; do if [ -f "$f" ]; then case "$*" in
    *--filter=name=*) /usr/bin/cut -f1,2 "$f";;
    *--filter=id=*) /usr/bin/cut -f1 "$f";;
    *) /bin/cat "$f";;
  esac; fi; done;;
run)
  for x in "$@"; do case "$x" in
    --name=*) name=${x##*=};;
    --label=org.squeal.worktree=*) wt=${x##*=};;
    --label=org.squeal.target=*) target=${x##*=};;
    --label=org.squeal.pid=*) pid=${x##*=};;
    --label=org.squeal.config=*) stamp=${x##*=};;
    sha256:*) image=$x;;
  esac; done
  id=$(echo "$wt" | /usr/bin/cut -c1-12)
  printf '%s\t%s\trunning\t%s\t%s\t%s\t%s\t%s\n' "$id" "$name" "$wt" "$target" "$image" "$pid" "$stamp" > "$HOME/live.$id"
  echo "$id";;
rm) /bin/rm -f "$HOME/live.$4";;
exec)
  shift; while case $1 in -*) true;; *) false;; esac; do shift; done; shift
  case $1 in
    stat) /usr/bin/stat -c '%d:%i' . 2>/dev/null || /usr/bin/stat -f '%d:%i' .;;
    sh)
      if [ "${4##*/}" = exit ]; then
        if [ -f "$HOME/js" ]; then read -r PATH < "$HOME/js"; export PATH; fi
        shift; exec /bin/sh "$@"
      fi
      echo executable;;
    *) exit 92;;
  esac;;
*) exit 95;;
esac
"#;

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
        let bin = self.repo.root.parent().unwrap().join("bin");
        s.env = [("PATH".into(), bin.into())].into();
        s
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
/// key than `from`. A refresh would start a listing each time, which leaves a
/// container no time for the run.
fn current(h: &Handle, from: Option<&Known>) -> Known {
    let mut known = None;
    wait(|| {
        let mut d = h.status(true, end()).unwrap().detail.unwrap();
        let Some(f) = d.files.pop() else { return false };
        known = f.known.filter(|k| {
            f.current && k.key.as_ref() == Some(&f.key) && from.is_none_or(|o| o.key != k.key)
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
        assert_eq!(two.runs(&root), 2, "{runner:?}");
        end_all([h]);
    }
}
