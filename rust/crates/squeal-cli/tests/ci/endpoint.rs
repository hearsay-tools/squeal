use super::{env, fs};
#[test]
fn recorder_death_stops_endpoint_git() {
    use std::{
        os::unix::fs::PermissionsExt,
        thread,
        time::{Duration, Instant},
    };
    let r = super::super::proof::Repo::new();
    r.put("a.test.cjs", "require('node:test')('one',()=>1)");
    r.commit();
    let bin = r.root().parent().unwrap().to_owned();
    let tick = bin.join("tick");
    r.put("../git", r#"#!/bin/sh
case "$*" in *ls-tree*)
if test -f ../live; then
  sleep 0.3
  echo done >>../seen
  exec /usr/bin/git "$@"
fi
exec node -e 'setInterval(()=>require("fs").appendFileSync("../tick","x"),25);setTimeout(()=>process.exit(),7000)' ;; esac
exec /usr/bin/git "$@"
"#);
    fs::set_permissions(bin.join("git"), fs::Permissions::from_mode(0o700)).unwrap();
    let mut cmd = r.command(env!("CARGO_BIN_EXE_squeal"));
    cmd.env(
        "PATH",
        format!("{}:{}", bin.display(), env::var("PATH").unwrap()),
    )
    .args([
        "ci",
        "record",
        "--out",
        "../parts",
        "--",
        "node",
        "--test",
        "a.test.cjs",
    ]);
    r.put("../live", "");
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(
        !String::from_utf8_lossy(&out.stderr).contains("no endpoint hashes"),
        "{out:?}"
    );
    assert!(bin.join("seen").is_file(), "{out:?}");
    fs::remove_file(bin.join("live")).unwrap();
    let mut cli = cmd.spawn().unwrap();
    let start = Instant::now();
    while !tick.exists()
        && start.elapsed() < Duration::from_secs(15)
        && cli.try_wait().unwrap().is_none()
    {
        thread::sleep(Duration::from_millis(10));
    }
    cli.kill().unwrap();
    cli.wait().unwrap();
    thread::sleep(Duration::from_millis(250));
    let stopped = fs::metadata(&tick).unwrap().len();
    thread::sleep(Duration::from_millis(250));
    assert_eq!(stopped, fs::metadata(tick).unwrap().len());
}
