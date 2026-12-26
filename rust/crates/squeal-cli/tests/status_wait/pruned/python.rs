//! The same for pytest passes that were taken over (032-736), here and in a
//! container.
use super::*;
use std::os::unix::fs::PermissionsExt;

#[path = "../../../../squeal-engine/tests/assembly/python.rs"]
#[allow(dead_code)]
mod fixture;

/// `python.rs` writes to the `repo` of this folder.
struct Scratch(PathBuf);
impl Scratch {
    fn write(&self, file: &str, body: &str) {
        fs::write(self.0.join("repo").join(file), body).unwrap();
    }

    /// An environment that does not name its worktree, as uv makes it.
    fn python(&self) {
        fixture::python(self);
        let cfg = self.0.join("repo/.venv/pyvenv.cfg");
        let text = fs::read_to_string(&cfg).unwrap();
        let lines = text.lines().filter(|l| !l.starts_with("command = "));
        fs::write(cfg, lines.collect::<Vec<_>>().join("\n")).unwrap();
        fs::remove_file(self.0.join("repo/test_sample.py")).unwrap();
    }
}

const DOCKER: &str =
    include_str!("../../../../squeal-daemon/tests/registration/other_runners/docker.sh");

const LIB: [&str; 3] = ["lib.py", "GOOD = False\n", "GOOD = True\n"];

fn told(container: &str) {
    let main = Repo::new();
    let t = Scratch(main.home.clone());
    fs::remove_file(main.root.join("x.test.mjs")).unwrap();
    t.python();
    // The stand-in that `python.rs` has for pytest runs one file at a time.
    let project = |name| {
        format!(
            r#"{{"name":"{name}","include":["test_{name}.py"],"python":".venv/bin/python"{container}}}"#
        )
    };
    let projects = ["x", "z"].map(project).join(",");
    t.write(
        "squeal.config.json",
        &format!(
            r#"{{"pytest":[{projects}],
            "containers":{{"backend":{{"image":"demo","keyMode":"image-id"}}}},
            "coverage":{{"enabled":false}},"complexity":{{"enabled":false}}}}"#
        ),
    );
    t.write(LIB[0], LIB[2]);
    let uses = "import lib\ndef test_uses():\n    assert lib.GOOD\n";
    t.write("test_x.py", uses);
    // The edits leave this one current, with a result that lost its run.
    t.write("test_z.py", "def test_alone():\n    assert True\n");
    main.git(&["add", "-A"]);
    main.git(&["commit", "-qm", "tests"]);
    let peer = main.peer();
    let there = main.home.join("there");
    fs::create_dir(&there).unwrap();
    symlink(&peer.root, there.join("repo")).unwrap();
    Scratch(there).python();
    peer.git(&["checkout", "-q", "."]);

    let bin = main.home.join("bin");
    fs::create_dir(&bin).unwrap();
    fs::write(bin.join("docker"), DOCKER).unwrap();
    fs::set_permissions(bin.join("docker"), fs::Permissions::from_mode(0o755)).unwrap();
    let consent = r#"{"enabled":true,"targets":["backend"]}"#;
    let allow = [&main.root, &peer.root].map(|r| format!("{r:?}:{consent}"));
    fs::create_dir_all(main.home.join(".config/squeal")).unwrap();
    fs::write(
        main.home.join(".config/squeal/containers.json"),
        format!(r#"{{"allow":{{{}}}}}"#, allow.join(",")),
    )
    .unwrap();
    told_after_the_clean_up((main, peer), LIB, true);
}

#[test]
fn hooks_tell_pytest_after_the_clean_up_took_the_runs() {
    told("");
}

#[test]
fn hooks_tell_pytest_in_a_container_after_the_clean_up_took_the_runs() {
    told(r#","container":"backend""#);
}
