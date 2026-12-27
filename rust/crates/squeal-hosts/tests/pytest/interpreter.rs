// What an interpreter says of itself is asked again only when its program can
// say something else (032-745, 007 D2).
use super::*;
use squeal_hosts::pytest::{
    Project,
    environment::{Interpreter, read_environment, read_environment_cancellable},
};
use std::{os::unix::fs::symlink, process::Command};

/// Whether a read with `known` starts Python. It has no place for the answer
/// then, so it fails.
fn asks(w: &WorktreeEnv, known: &Interpreter) -> bool {
    let (temp, away) = (w.temp(), w.temp().with_extension("away"));
    fs::rename(temp, &away).unwrap();
    fs::write(temp, "").unwrap();
    let p = Project::default();
    let read = read_environment_cancellable(w, &p, Some(known), None);
    let asked = read.map(|env| assert_eq!(env.interpreter.version, known.version));
    fs::remove_file(temp).unwrap();
    fs::rename(&away, temp).unwrap();
    asked.is_err()
}
/// Only Linux names the file that runs; elsewhere Python is asked each time.
fn keeps(w: &WorktreeEnv, known: &Interpreter) -> bool {
    !asks(w, known) || cfg!(not(target_os = "linux"))
}
fn read(w: &WorktreeEnv) -> Interpreter {
    let p = Project::default();
    read_environment(w, &p).unwrap().interpreter
}
/// Writes a program from another process. A test beside this one can start a
/// process that inherits our open file, and then the program is "busy".
fn by(command: &str, args: &[&Path]) {
    let done = Command::new(command).args(args).status().unwrap();
    assert!(done.success(), "{command}");
}
/// `.venv/bin/python` leads to a copy that a test can change.
fn copied() -> (tempfile::TempDir, WorktreeEnv, std::path::PathBuf) {
    let (dir, w) = tree();
    let real = python().canonicalize().unwrap();
    venv(w.root());
    let home = real.parent().unwrap().display();
    write(w.root(), ".venv/pyvenv.cfg", &format!("home = {home}\n"));
    let link = w.root().join(".venv/bin/python");
    fs::remove_file(&link).unwrap();
    let copy = w.root().join(".venv/bin/own");
    by("cp", &[&real, &copy]);
    symlink("own", link).unwrap();
    (dir, w, copy)
}

#[test]
fn an_answer_is_kept_while_its_program_stays() {
    let (_dir, w, copy) = copied();
    let known = read(&w);
    assert!(keeps(&w, &known));

    // The same file, with its old time put back.
    by("touch", &["-r".as_ref(), &copy, &copy]);
    assert!(asks(&w, &known));
    assert!(keeps(&w, &read(&w)));
}

#[test]
fn a_new_interpreter_behind_the_same_path_is_asked() {
    let (_dir, w, copy) = copied();
    let known = read(&w);
    // Even with the same bytes and times.
    let other = copy.with_extension("new");
    by("cp", &["-p".as_ref(), &copy, &other]);
    fs::rename(other, &copy).unwrap();
    assert!(asks(&w, &known));

    // The link of the environment leads to another program.
    let known = read(&w);
    assert!(keeps(&w, &known));
    let link = w.root().join(".venv/bin/python");
    fs::remove_file(&link).unwrap();
    symlink(python(), link).unwrap();
    assert!(asks(&w, &known));
}

#[test]
fn an_environment_that_is_made_again_is_asked() {
    let (_dir, w) = tree();
    venv(w.root());
    let known = read(&w);
    assert!(keeps(&w, &known));
    // It leads to the same program as before.
    let old = w.root().join(".venv");
    fs::rename(&old, w.root().join("old")).unwrap();
    venv(w.root());
    assert!(asks(&w, &known));
    assert!(keeps(&w, &read(&w)));
}

/// `.venv/bin/python` is a shim that starts another program.
fn shim(w: &WorktreeEnv, start: &str) {
    venv(w.root());
    let link = w.root().join(".venv/bin/python");
    fs::remove_file(&link).unwrap();
    write(w.root(), "script", &format!("#!/bin/bash\n{start}\n"));
    let script = w.root().join("script");
    by("install", &["-m755".as_ref(), &script, &link]);
}

#[test]
fn a_shim_is_asked_each_time() {
    let (_dir, w) = tree();
    shim(&w, &format!("exec '{}' \"$@\"", python().display()));
    assert!(asks(&w, &read(&w)));
}

/// It keeps the name it was called by, so Python stays in the environment and
/// calls the shim its own program. A file elsewhere says what it starts. Python
/// on macOS asks the system for its program and is not deceived.
#[cfg(target_os = "linux")]
#[test]
fn a_shim_that_python_takes_for_itself_is_asked_each_time() {
    let (_dir, w) = tree();
    let which = w.root().join("../which");
    fs::write(&which, python().to_str().unwrap()).unwrap();
    shim(
        &w,
        &format!("exec -a \"$0\" \"$(<'{}')\" \"$@\"", which.display()),
    );
    let own = Command::new(w.root().join(".venv/bin/python"))
        .args(["-ISc", "import sys; print(sys.executable)"])
        .output()
        .unwrap();
    let own = String::from_utf8(own.stdout).unwrap();
    assert!(own.trim().ends_with(".venv/bin/python"), "{own}");
    assert!(asks(&w, &read(&w)));
}
