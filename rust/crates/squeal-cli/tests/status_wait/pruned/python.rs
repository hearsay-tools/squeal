//! The same for pytest passes that were taken over (032-736), here and in a
//! container.
use super::*;
use std::os::unix::fs::PermissionsExt;

#[path = "../../../../squeal-engine/tests/assembly/python.rs"]
#[allow(dead_code)]
mod fixture;

/// `python.rs` writes to the `repo` of this folder.
pub(in super::super) struct Scratch(pub PathBuf);
impl Scratch {
    fn write(&self, file: &str, body: &str) {
        fs::write(self.0.join("repo").join(file), body).unwrap();
    }

    /// An environment that does not name its worktree, as uv makes it.
    pub fn python(&self) {
        fixture::python(self);
        let cfg = self.0.join("repo/.venv/pyvenv.cfg");
        let text = fs::read_to_string(&cfg).unwrap();
        let lines = text.lines().filter(|l| !l.starts_with("command = "));
        fs::write(cfg, lines.collect::<Vec<_>>().join("\n")).unwrap();
        fs::remove_file(self.0.join("repo/test_sample.py")).unwrap();
    }

    pub fn site(&self) -> PathBuf {
        fixture::site(self)
    }
}

/// A project for each of these tests: the stand-in that `python.rs` has for
/// pytest runs one file at a time.
pub(in super::super) fn config(tests: &[&str], container: bool, more: &str) -> String {
    let place = if container {
        r#","container":"backend""#
    } else {
        ""
    };
    let project = |name| {
        format!(
            r#"{{"name":"{name}","include":["test_{name}.py"],"python":".venv/bin/python"{place}}}"#
        )
    };
    let projects = tests.iter().map(project).collect::<Vec<_>>().join(",");
    format!(
        r#"{{"pytest":[{projects}],"containers":{{"backend":{{"image":"demo","keyMode":"image-id"}}}},
        "coverage":{{"enabled":false}},"complexity":{{"enabled":false}}{more}}}"#
    )
}

/// Its commands run here, and these worktrees may use it.
pub(in super::super) fn docker(home: &Path, roots: &[&Path]) {
    let bin = home.join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(bin.join("docker"), DOCKER).unwrap();
    fs::set_permissions(bin.join("docker"), fs::Permissions::from_mode(0o755)).unwrap();
    let consent = r#"{"enabled":true,"targets":["backend"]}"#;
    let allow: Vec<_> = roots.iter().map(|r| format!("{r:?}:{consent}")).collect();
    fs::create_dir_all(home.join(".config/squeal")).unwrap();
    fs::write(
        home.join(".config/squeal/containers.json"),
        format!(r#"{{"allow":{{{}}}}}"#, allow.join(",")),
    )
    .unwrap();
}

const DOCKER: &str =
    include_str!("../../../../squeal-daemon/tests/registration/other_runners/docker.sh");

pub(super) const LIB: [&str; 3] = ["lib.py", "GOOD = False\n", "GOOD = True\n"];

/// Two worktrees with an equal environment. `alone` is what `test_z.py` does.
pub(super) fn bed(container: bool, alone: &str, more: &str) -> (Repo, Repo) {
    let main = Repo::new();
    let t = Scratch(main.home.clone());
    fs::remove_file(main.root.join("x.test.mjs")).unwrap();
    t.python();
    t.write("squeal.config.json", &config(&["x", "z"], container, more));
    t.write(LIB[0], LIB[2]);
    let uses = "import lib\ndef test_uses():\n    assert lib.GOOD\n";
    t.write("test_x.py", uses);
    t.write("test_z.py", &format!("def test_alone():\n    {alone}\n"));
    main.git(&["add", "-A"]);
    main.git(&["commit", "-qm", "tests"]);
    let peer = main.peer();
    let there = main.home.join("there");
    fs::create_dir(&there).unwrap();
    symlink(&peer.root, there.join("repo")).unwrap();
    Scratch(there).python();
    peer.git(&["checkout", "-q", "."]);
    docker(&main.home, &[&main.root, &peer.root]);
    (main, peer)
}

fn told(container: bool) {
    // The edits leave `test_z.py` current, with a result that lost its run.
    told_after_the_clean_up(bed(container, "assert True", ""), LIB, true);
}

#[test]
fn hooks_tell_pytest_after_the_clean_up_took_the_runs() {
    told(false);
}

#[test]
fn hooks_tell_pytest_in_a_container_after_the_clean_up_took_the_runs() {
    told(true);
}

#[test]
fn pytest_keeps_only_the_report_and_console_here_and_in_the_container() {
    for container in [false, true] {
        let (r, _peer) = bed(container, "assert False", "");
        let mut child = r.start();
        r.run(&["run", "--all", "--wait=15000"], 1);
        r.stop();
        assert!(child.wait().unwrap().success());
        let sql = "SELECT log_dir FROM runs WHERE test_files LIKE '%test_z.py%'
            ORDER BY rowid DESC LIMIT 1";
        let dir: String = r.store().query_row(sql, [], |row| row.get(0)).unwrap();
        let logs = Path::new(&dir).join("pytest/z");
        for name in ["run.json", "stdout-0.log", "stderr-0.log"] {
            assert!(
                logs.join(name).is_file(),
                "container={container} {logs:?}/{name}"
            );
        }
        assert_eq!(fs::read_dir(logs).unwrap().count(), 3);
    }
}
