//! Shared by the integration tests and the library-only owner probes.
use super::{Repo, Settings, settings};
use squeal_json::{Value, array, object, to_string};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

pub(super) fn remote_settings(repo: &Repo, planning: &str) -> Settings {
    let mut s = settings(&repo.root);
    let config = s.home.join(".config/squeal");
    fs::create_dir_all(&config).unwrap();
    let pools = object! {"repositories"=>object!{repo.root.to_str().unwrap()=>object!{
        "target"=>"fake","start"=>"on-demand","runners"=>squeal_json::array!["node-test"],"lanes"=>"all","planning"=>planning,"whenLost"=>"not-run","diskCheck"=>object!{"enabled"=>false}
    }}};
    fs::write(config.join("pools.json"), squeal_json::to_string(&pools)).unwrap();
    let mut child = Command::new("/bin/sh")
        .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "script"])
        .arg(s.home.join("ssh"))
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(
            br##"#!/bin/sh
set -eu
: > "$HOME/entered"
if [ -f "$HOME/peer.cjs" ]; then
 cd "$HOME"
 for cmd; do :; done
 case "$cmd" in
  *" runner-host "*) exec node peer.cjs;;
  *) PATH="$PATH:/bin:/usr/bin" exec sh -c "$cmd";;
 esac
fi
i=0
while [ ! -f "$HOME/release" ] && [ "$i" -lt 200 ]; do /bin/sleep 0.05; i=$((i+1)); done
if [ ! -f "$HOME/exec" ]; then exit 255; fi
PATH="$PATH:/usr/bin:/bin"
HOME="$HOME/there"
export HOME
mkdir -p "$HOME"
cd "$HOME"
for cmd; do :; done
exec sh -c "$cmd"
"##,
        )
        .unwrap();
    assert!(child.wait().unwrap().success());
    s.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(
            &s.home.join("ssh"),
            s.env
                .get(std::ffi::OsStr::new("PATH"))
                .map(|p| p.as_os_str()),
        )
        .unwrap(),
    );
    s
}

pub(super) const PEER: &str = if cfg!(target_os = "macos") {
    "linux"
} else {
    "darwin"
};
pub(super) fn fixture(loss: &str, always: bool, coverage: &str) -> (Repo, Settings) {
    let repo = Repo::live("import test from 'node:test';test('works',()=>{})", true);
    let s = remote_settings(&repo, "remote");
    let write = |name: &str, data: Value| fs::write(s.home.join(name), to_string(&data)).unwrap();
    fs::write(
        repo.root.join("y.test.mjs"),
        "import test from 'node:test';test('here',()=>{})",
    )
    .unwrap();
    let local = if always {
        array!["y.test.mjs"]
    } else {
        array![]
    };
    write(
        "repo/squeal.config.json",
        object! {"checks"=>array![object!{"name"=>"suite","runner"=>"nodeTest","at"=>"edit","limits"=>object!{"maxParallel"=>2}}],"nodeTest"=>array![object!{"name"=>"app","include"=>array!["**/*.test.mjs"]}],"baseline"=>object!{"onStart"=>"lookup-then-run-missing"},"coverage"=>object!{"enabled"=>true},"remote"=>object!{"alwaysLocal"=>local}},
    );
    write(
        ".config/squeal/pools.json",
        object! {"repositories"=>object!{repo.root.to_str().unwrap()=>object!{"target"=>"fake","start"=>"eager","runners"=>"all","lanes"=>"all","planning"=>"remote","environmentMode"=>"remote-key","coverage"=>coverage,"whenLost"=>loss,"diskCheck"=>object!{"enabled"=>false}}}},
    );
    fs::write(
        s.home.join("peer.cjs"),
        include_str!("../../../squeal-engine/tests/assembly/remote/peer.cjs"),
    )
    .unwrap();
    write(
        "peer.json",
        object! {"files"=>array!["x.test.mjs","y.test.mjs"],"core"=>object!{"platform"=>PEER},"read"=>"bad"},
    );
    (repo, s)
}
