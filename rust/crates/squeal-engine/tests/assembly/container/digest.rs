//! What the digest of a Python environment says of its worktree (032-736).
use super::*;
use std::path::Path;

/// The digest that a container of `image` gives at `root`.
fn digest(image: &Path, root: &Path, path: &str) -> String {
    let probe = include_str!("../../../src/assembly/host/container/probe.py");
    let out = Command::new(image.join(".venv/bin/python"))
        .args(["-I", "-S", "-c"])
        .arg(format!("{probe}\nprint(probe({{}}, None)[0][1])"))
        .current_dir(root)
        .env("PYTHONPATH", path)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

/// Two builds of an image can name the worktree that each is for, and differ in
/// more than any key holds. Stable keys the variable as it is.
#[test]
fn a_variable_that_names_its_worktree_tells_two_apart() {
    let t = Scratch::new("digest");
    python(&t);
    let image = t.0.join("repo");
    let roots = ["one", "two"].map(|name| {
        let root = t.0.join(name);
        fs::create_dir(&root).unwrap();
        root.canonicalize().unwrap()
    });
    let [one, two] = roots
        .each_ref()
        .map(|r| digest(&image, r, &format!("{}/src", r.display())));
    assert_ne!(one, two);
    let [one, two] = roots.each_ref().map(|r| digest(&image, r, "/image/src"));
    assert_eq!(one, two);
}
