//! The installer can keep a 0.1.812 dist, but never downloads or ships one.
//! Recheck the tagged file set at rollback, before stopping any daemon.
use super::{Node, Node::File, Paths, Result, digest, quote};
use std::{collections::BTreeMap, fs, path::Path};

const ROOT: &str = "rollback/0.1.812";

// SHA256 of sorted `dist/path sha256\n` lines, from squeal--v0.1.812.
const PACKAGES: &[(&str, &str)] = &[
    (
        "claude-code",
        "11a67faf443246f91ea1af5352f30497ec7d8a39a31a87e5ac31ef60484e9691",
    ),
    (
        "codex",
        "0b60175302ecde69add8a4c6bc7e341b67d82dd0c3f403ffc24ea6cfaa232f61",
    ),
    (
        "pi",
        "24ea49d8f5bc3ce3dfb5058ed193e8fc5bc235bd316b39bf1b7470291d9691b1",
    ),
    (
        "opencode",
        "f0a4821d43c2ab34c28891989adfe2f6ff708fd39b8151ae2f0679de3732aab0",
    ),
    (
        "antigravity",
        "337726a047e7d451d2b4b28bdd4dc0aa3233db9b9a70d9052d01f8a645b7eeb2",
    ),
];

fn collect(dir: &Path, subdir: &Path, files: &mut BTreeMap<String, String>) -> Result<()> {
    let root = dir.join(subdir);
    super::parents(&root)?;
    if !root.symlink_metadata()?.is_dir() {
        return Err("unsafe retained directory".into());
    }
    for child in fs::read_dir(root)? {
        let entry = child?;
        let name = subdir.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            if entry.file_name() != "__pycache__" {
                collect(dir, &name, files)?;
            }
        } else {
            let File(data, _) = Node::read(&entry.path())? else {
                return Err("unsafe retained file".into());
            };
            files.insert(
                name.to_str().ok_or("invalid retained name")?.into(),
                digest(&data),
            );
        }
    }
    Ok(())
}

impl Paths {
    pub(super) fn retained_launcher(&self, names: &str, current: &Node) -> Result<Node> {
        let Node::Link(link) = current else {
            return Err("no native version to roll back".into());
        };
        let mut cli = None;
        for name in names.split(',') {
            let (_, expected) = PACKAGES
                .iter()
                .find(|(role, _)| *role == name)
                .ok_or("unknown retained package")?;
            let dir = self.native.join(ROOT).join(name);
            let mut files = BTreeMap::new();
            collect(&dir, Path::new("dist"), &mut files)?;
            let lines: String = files
                .into_iter()
                .map(|(path, hash)| format!("{path} {hash}\n"))
                .collect();
            if digest(lines.as_bytes()) != *expected {
                return Err(format!("retained {name} 0.1.812 changed; not rolling back").into());
            }
            cli.get_or_insert_with(|| quote(&dir.join("dist/cli/squeal.mjs")));
        }
        let cli = cli.ok_or("no retained Squeal 0.1.812")?;
        let update = quote(&self.native.join(link).join("bin/squeal"));
        Ok(File(
            format!(
                r#"#!/bin/sh
# squeal-launcher format 12
if [ "${{1-}}" = update ]; then
  shift
  if [ "$#" -eq 0 ]; then exec {update} update --yes; fi
  exec {update} update "$@"
fi
exec node --disable-warning=ExperimentalWarning {cli} "$@"
"#
            )
            .into_bytes(),
            0o755,
        ))
    }
}
