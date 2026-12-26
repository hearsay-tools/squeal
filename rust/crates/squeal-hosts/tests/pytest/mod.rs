// Integration tests for `squeal_hosts::pytest` (032-276, 032-28).
mod discovery;
mod editables;
mod events;
mod interpreter;
mod live;
mod options;
mod path_bounds;
mod provenance;
mod real;
mod slots;

use squeal_worktree::WorktreeEnv;
use std::{fs, path::Path};

fn write(root: &Path, path: &str, text: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, text).unwrap();
}

fn tree() -> (tempfile::TempDir, WorktreeEnv) {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let root = base.join("project");
    fs::create_dir(&root).unwrap();
    let vars = [
        ("PATH".into(), base.join("foreign/bin").into()),
        ("VIRTUAL_ENV".into(), base.join("foreign").into()),
        ("PYTHONHOME".into(), "unused".into()),
        ("SQUEAL_OWN_COMPILE_CACHE".into(), "1".into()),
        ("NODE_COMPILE_CACHE".into(), "private".into()),
    ]
    .into();
    (
        dir,
        WorktreeEnv::new(
            root,
            base.join("temp"),
            base,
            "/usr/bin/git".into(),
            None,
            vars,
        )
        .unwrap(),
    )
}

fn python() -> std::path::PathBuf {
    let output = std::process::Command::new("python3")
        .args(["-ISc", "import sys;print(sys.executable)"])
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap().trim().into()
}

fn venv(root: &Path) {
    write(
        root,
        ".venv/pyvenv.cfg",
        "version_info = 3.13\nhome = /usr/bin\n",
    );
    write(
        root,
        ".venv/lib/python3.13/site-packages/pytest/__init__.py",
        "",
    );
    fs::create_dir_all(root.join(".venv/bin")).unwrap();
    std::os::unix::fs::symlink(python(), root.join(".venv/bin/python")).unwrap();
}

const QUOTED_SUFFIXES: [&str; 4] = [
    r#"example = """say "hi"""""#,
    r#"example = """say ""hi""""""#,
    "example = '''say 'hi''''",
    "example = '''say ''hi'''''",
];
