//! Keep the real bounded Git driver, porcelain parser and file stats. Only
//! the answers come from the fixture, using shell builtins (no nested Git).
use std::{
    fs::{self, File, OpenOptions},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
};

pub(crate) const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

pub(crate) struct Stub {
    pub(crate) path: PathBuf,
}

impl Stub {
    pub(crate) fn new(base: &Path) -> Self {
        let path = base.join("git");
        fs::write(
            &path,
            format!(
                r#"#!/bin/sh
set -eu
case "$*" in
    'rev-parse --verify -q HEAD'|'rev-parse --verify HEAD')
        if [ -p ../release ]; then
            # Open before publishing readiness: a fast grant may close
            # the writer before we start reading.
            exec 3< ../release
            echo waiting >> ../git.log
            : > ../entered
            read -r permit <&3
            [ "$permit" = release ] || exit 1
        fi
        echo head >> ../git.log
        echo {HEAD} ;;
    'status --porcelain=v1 -z --untracked-files=all --ignore-submodules=all')
        if [ -f 'test file' ]; then
            echo dirty >> ../git.log
            printf '?? test file\000'
        else
            echo clean >> ../git.log
        fi ;;
    *) echo "unexpected $*" >> ../git.log; exit 1 ;;
esac
"#
            ),
        )
        .unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        Self { path }
    }

    // Opening both ends keeps the release non-blocking even if the bounded
    // driver killed the child. In that case the missing answer fails the test.
    pub(crate) fn gate(&self) -> File {
        let fifo = self.path.with_file_name("release");
        let output = Command::new("mkfifo")
            .args(["-m", "600"])
            .arg(&fifo)
            .output()
            .expect("could not run mkfifo for Git gate");
        assert!(
            output.status.success(),
            "mkfifo {} failed ({}): {}",
            fifo.display(),
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        OpenOptions::new()
            .read(true)
            .write(true)
            .open(fifo)
            .unwrap()
    }

    pub(crate) fn log(&self) -> String {
        fs::read_to_string(self.path.with_file_name("git.log"))
            .unwrap_or_else(|e| format!("no Git log: {e}"))
    }
}

impl Drop for Stub {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("Git outcomes: {:?}", self.log());
        }
    }
}
