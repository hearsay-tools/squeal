//! 032-1220. Which new names of an ended run git ignores.
use super::*;
use squeal_json::{array, object};
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf, process::Command};

struct Tree {
    base: PathBuf,
    env: WorktreeEnv,
    inputs: Mutex<Inputs>,
}

fn tree(name: &str, files: &[(&str, &[&str])]) -> Tree {
    let base = std::env::temp_dir().join(format!("squeal-ended-{name}-{}", std::process::id()));
    let root = base.join("root");
    fs::create_dir_all(root.join("made")).unwrap();
    fs::write(root.join(".gitignore"), "*.tmp\n").unwrap();
    fs::write(root.join("made/tracked.tmp"), "").unwrap();
    for args in [&["init", "-q"][..], &["add", "-f", "-A"]] {
        let mut git = Command::new("/usr/bin/git");
        git.args(args).current_dir(&root).env_clear();
        assert!(git.status().unwrap().success());
    }
    // `cp` writes the program, not this process: Linux starts no file that is
    // open for writing, and a process another test starts would inherit it.
    let (text, git) = (base.join("git.txt"), base.join("git"));
    let log = base.join("calls");
    let script = format!(
        "#!/bin/sh\necho \"$*\" >> '{}'\nexec /usr/bin/git \"$@\"\n",
        log.display()
    );
    fs::write(&text, script).unwrap();
    let mut cp = Command::new("cp");
    assert!(cp.args([&text, &git]).status().unwrap().success());
    fs::set_permissions(&git, fs::Permissions::from_mode(0o700)).unwrap();
    let own = base.clone();
    let env = WorktreeEnv::new(root, own.clone(), own, git, None, Default::default()).unwrap();
    let files = files.iter().map(|(path, known)| {
        let proof = Proof {
            machine: MachineCore::default(),
            known: known.iter().map(|&p| p.into()).collect(),
            excluded: HashSet::new(),
            declared: vec![],
            created: vec![],
        };
        (file(path), proof)
    });
    let selected = Selected {
        coverage: HashMap::new(),
        files: files.collect(),
    };
    let runs = [("run".into(), selected)].into();
    let inputs = Mutex::new(Inputs { runs });
    Tree { base, env, inputs }
}

impl Tree {
    fn kept(&self, rows: &[Value]) -> Vec<Value> {
        let report = object! {"observed"=>rows.to_vec()};
        let run = JsString::from("run");
        let report = Inputs::filtered(&self.inputs, &self.env, report, &run).unwrap();
        let rows = report["observed"].as_array().unwrap();
        rows.iter().map(|r| r["paths"].clone()).collect()
    }
    fn calls(&self, name: &str) -> usize {
        let log = fs::read_to_string(self.base.join("calls")).unwrap();
        log.lines().filter(|l| l.contains(name)).count()
    }
}

fn file(path: &str) -> TestFileRef {
    TestFileRef::new("", path)
}

fn row(path: &str, written: &[&str], paths: Vec<String>) -> Value {
    let written = written.iter().map(|&p| p.into()).collect::<Vec<Value>>();
    object! {"testFile"=>file(path).json(), "written"=>written, "paths"=>paths}
}

#[test]
fn an_ended_run_asks_git_once_for_all_its_files() {
    let names = (0..16).map(|n| format!("{n}.test.ts")).collect::<Vec<_>>();
    let nothing: &[&str] = &[];
    let files = names.iter().map(|n| (n.as_str(), nothing));
    let tree = tree("once", &files.collect::<Vec<_>>());
    let paths = |n: usize, end: &'static str| (0..101).map(move |i| format!("made/{n}-{i}.{end}"));
    let rows = names.iter().enumerate().map(|(n, name)| {
        let read = paths(n, "tmp").chain(paths(n, "kept")).collect();
        row(name, &["made"], read)
    });
    let kept = tree.kept(&rows.collect::<Vec<_>>());
    for (n, kept) in kept.iter().enumerate() {
        let want = paths(n, "kept").map(Value::from).collect::<Vec<_>>();
        assert_eq!(kept.as_array().unwrap(), &want, "file {n}");
    }
    assert_eq!((tree.calls("ls-files"), tree.calls("check-ignore")), (1, 1));
    fs::remove_dir_all(tree.base).unwrap();
}

// One name can be new for one file and an input of another.
#[test]
fn one_answer_for_a_run_takes_an_ignored_name_only_from_the_file_that_made_it() {
    let read = ["made/a.tmp", "made/b", "made/tracked.tmp"];
    let tree = tree(
        "apart",
        &[("made", &[]), ("read", &[]), ("known", &["made/a.tmp"])],
    );
    let paths = || read.map(String::from).to_vec();
    let rows = [
        row("read", &[], paths()),
        row("made", &["made"], paths()),
        row("known", &["made"], paths()),
        row("read", &["other"], vec!["made/b".into()]),
    ];
    let all = array!["made/a.tmp", "made/b", "made/tracked.tmp"];
    let own = array!["made/b", "made/tracked.tmp"];
    let want = [all.clone(), own, all, array!["made/b"]];
    assert_eq!(tree.kept(&rows), want);
    for (row, want) in rows.iter().zip(want) {
        assert_eq!(tree.kept(std::slice::from_ref(row)), [want], "alone");
    }
    fs::remove_dir_all(tree.base).unwrap();
}
