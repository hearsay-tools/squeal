use super::*;
use squeal_json::{array, object, to_string};
use std::os::unix::fs::PermissionsExt;

// Model just the Docker lifecycle. Run the actual exec wrapper and reporter
// locally, with no machine Docker access. A live label survives until rm.
const DOCKER: &str = r#"#!/bin/sh
set -eu
if command -v node; then exit 90; fi
cd "$HOME/repo"
case $1 in
version) echo 26;;
image) echo '{"Id":"sha256:abc","Architecture":"arm64","Os":"linux","Config":{"Env":["PATH=/image/bin"]}}';;
ps) if [ -f "$HOME/live" ]; then /bin/cat "$HOME/live"; fi;;
run)
  for x in "$@"; do case "$x" in
    --label=org.squeal.worktree=*) wt=${x##*=};;
    --label=org.squeal.target=*) target=${x##*=};;
    --label=org.squeal.pid=*) pid=${x##*=};;
    --label=org.squeal.config=*) stamp=${x##*=};;
  esac; done
  printf 'abcd\ttest\trunning\t%s\t%s\tsha256:abc\t%s\t%s\n' "$wt" "$target" "$pid" "$stamp" > "$HOME/live"
  echo abcd;;
rm) [ "$4" = abcd ]; /bin/rm "$HOME/live";;
exec)
  while [ "$1" != abcd ]; do shift; done; shift
  case $1 in
    stat) /usr/bin/stat -c '%d:%i' . 2>/dev/null || /usr/bin/stat -f '%d:%i' .;;
    sh)
      if [ "${4##*/}" = exit ]; then
        : > "$HOME/payload"
        shift; exec /bin/sh "$@"
      fi
      echo executable;;
    *) exit 92;;
  esac;;
*) exit 95;;
esac
"#;

#[test]
fn shutdown_removes_the_managed_pytest_container_without_node() {
    let (_tmp, s) = fixture();
    let home = s.home.clone();
    let docker = home.join("bin/docker");
    fs::write(&docker, DOCKER).unwrap();
    fs::set_permissions(docker, fs::Permissions::from_mode(0o755)).unwrap();
    let consent = object! {"enabled"=>true,"targets"=>array!["backend"]};
    let policy = object! {"allow"=>object!{s.root.to_str().unwrap()=>consent}};
    fs::create_dir_all(home.join(".config/squeal")).unwrap();
    fs::write(
        home.join(".config/squeal/containers.json"),
        to_string(&policy),
    )
    .unwrap();
    fs::write(
        s.root.join("squeal.config.json"),
        r#"{
        "pytest":[{"name":"py","include":["test_sample.py"],
                   "python":".venv/bin/python","container":"backend"}],
        "containers":{"backend":{"image":"demo","keyMode":"image-id"}},
        "baseline":{"onStart":"lookup-then-run-missing"}
    }"#,
    )
    .unwrap();
    let (d, id) = register_native(s);
    settled(&d, &id, 0);
    assert!(home.join("payload").exists());
    assert!(home.join("live").exists());
    d.shutdown();
    assert!(!home.join("live").exists());
}
