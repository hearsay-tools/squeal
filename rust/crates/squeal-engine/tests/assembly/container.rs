use super::*;
use native::{inventory, registration};
use std::os::unix::fs::PermissionsExt;

// Model the Docker daemon's label listing, mounts and exec. Run the actual
// payload wrapper and Python behind the supplied node-free Docker PATH.
const DOCKER: &str = r#"#!/bin/sh
set -eu
if command -v node; then exit 90; fi
cd "$HOME/repo"
[ -n "${IN_SHELL-}" ] || echo "$1" >> "$HOME/calls"
# The line of the container, or nothing. Calls go side by side, so one look says
# both whether it is there and what it is.
live() { /bin/cat "$HOME/live" 2>/dev/null || :; }
id() { live | /usr/bin/cut -f1; }
image() {
  image=abc; [ ! -f "$HOME/rebuilt" ] || image=def
  extra=''
  if [ "$image" = def ] && [ -f "$HOME/change-env" ];then extra=',"PYTEST_DISABLE_PLUGIN_AUTOLOAD=1"';fi
  echo '{"Id":"sha256:'"$image"'","Architecture":"arm64","Os":"linux","Config":{"Env":["PATH=/image/bin"'"$extra"']}}'
}
case $1 in
version) if [ -f "$HOME/delay-version" ];then echo $$ > "$HOME/entered";exec /bin/sleep 1;fi;echo 26;;
image)
  if [ -f "$HOME/delay-image" ]; then echo $$ > "$HOME/entered";exec /bin/sleep 1;fi
  image;;
inspect)
  id=$(id); if [ -z "$id" ]; then echo 'No such object: abcd' >&2; exit 1; fi
  if [ -f "$HOME/meet" ]; then
    n=0; until /usr/bin/grep -q listed "$HOME/calls" || [ $n = 300 ]; do n=$((n+1)); /bin/sleep 0.01; done
    [ $n -lt 300 ] || echo alone >> "$HOME/calls"
  fi
  start=one; [ ! -f "$HOME/restarted" ] || start=two
  echo '{"Id":"'"$id"'","State":{"Status":"running","StartedAt":"'"$start"'"}}'; image;;
ps) case "$*" in
    *--filter=name=*) live | /usr/bin/cut -f1,2;;
    *--filter=id=*) id;;
    *) live;;
  esac;;
run)
  for x in "$@"; do case "$x" in
    --name=*) name=${x##*=};;
    --label=org.squeal.worktree=*) wt=${x##*=};;
    --label=org.squeal.target=*) target=${x##*=};;
    --label=org.squeal.pid=*) pid=${x##*=};;
    --label=org.squeal.config=*) stamp=${x##*=};;
    sha256:*) image=$x;;
  esac; done
  id=abcd
  if [ -f "$HOME/ids" ]; then echo x >> "$HOME/ids"; id=abcd$(( $(/usr/bin/wc -l < "$HOME/ids") )); fi
  printf "$id"'\t%s\trunning\t%s\t%s\t%s\t%s\t%s\n' "$name" "$wt" "$target" "$image" "$pid" "$stamp" > "$HOME/live.$$"
  /bin/mv -f "$HOME/live.$$" "$HOME/live"
  if [ -f "$HOME/delay-run" ]; then echo $$ > "$HOME/entered";exec /bin/sleep 10;fi
  echo "$id";;
rm) if [ -f "$HOME/fail-rm" ];then echo busy >&2;exit 1;fi
  if [ -f "$HOME/delay-rm" ];then /bin/sleep 1;fi
  # As Docker with --force: a container that is gone is told, and no error.
  id=$(id); if [ -z "$id" ];then echo "No such container: $4" >&2;exit 0;fi
  [ "$4" = "$id" ]; /bin/rm -f "$HOME/live"
  # Everything in a container ends with it.
  if [ -f "$HOME/ids" ]; then for p in $(/bin/cat "$HOME/payloads"); do kill -KILL "$p" 2>/dev/null || :; done; fi;;
exec)
  while [ "${1#abcd}" = "$1" ];do case $1 in --env=SQUEAL_*) export "${1#--env=}";; esac;shift;done
  [ "$1" = "$(id)" ] || exit 1
  shift
  case $1 in
    stat) /usr/bin/stat -c '%d:%i' . 2>/dev/null || /usr/bin/stat -f '%d:%i' .;;
    sh)
      if [ -f "$HOME/rebuilt" ] && [ -f "$HOME/change-env" ];then export PYTEST_DISABLE_PLUGIN_AUTOLOAD=1;fi
      if [ "$#" = 1 ];then
        echo shell >> "$HOME/calls"
        # A run of tests there is as one of a `docker exec`.
        { echo "sh() { IN_SHELL=1 /bin/sh '$0' exec \"\$(/usr/bin/cut -f1 \"\$HOME/live\")\" sh \"\$@\"; }"
          echo 'node() { :; }; stat() { if [ -f "$HOME/node-file" ];then /bin/cat "$HOME/node-file";else echo first;fi; }'
          while IFS= read -r line;do
            case $line in *'not the graph'*) echo checked >> "$HOME/calls";; *squeal-graph*) echo listed >> "$HOME/calls";; esac
            printf '%s\n' "$line"
          done; } | /bin/sh
        exit
      fi
      case $3 in
        *'%Z'*) if [ -f "$HOME/node-file" ];then /bin/cat "$HOME/node-file";else echo first;fi;exit 0;;
        *dpkg-query*) echo none;exit 0;;
        own=*) shift; exec /bin/sh "$@";;
      esac
      if [ "${4##*/}" = exit ]; then
        case ${9-} in
          *'not the graph'*) echo asked >> "$HOME/calls"; shift; exec /bin/sh "$@";;
          *squeal-graph*) echo listed >> "$HOME/calls"; shift; exec /bin/sh "$@";;
        esac
        echo payload >> "$HOME/calls"
        if [ -f "$HOME/empty" ];then printf 0 > "$4"; exit 0;fi
        if [ -f "$HOME/block" ];then : > "$TMPDIR/started"; exec /bin/sleep 60;fi
        if [ -f "$HOME/js" ];then read -r PATH < "$HOME/js";export PATH;fi
        if [ -f "$HOME/daemon" ];then
          # A real daemon owns the payload: it goes on when its client is killed.
          shift; /usr/bin/setsid /bin/sh -c 'echo $$ >> "$HOME/payloads"; exec /bin/sh "$@"' sh "$@" & wait $!
          exit
        fi
        echo $$ >> "$HOME/payloads"
        shift; exec /bin/sh "$@"
      fi
      echo executable;;
    node) echo hosted >> "$HOME/calls"; echo $$ > "$HOME/host-pid"
      if [ -f "$HOME/no-host" ];then exit 7;fi
      read -r PATH < "$HOME/js";export PATH;exec "$@";;
    *) exit 92;;
  esac;;
*) exit 95;;
esac
"#;
pub(super) fn docker(t: &Scratch) -> Registration {
    let reg = registration(t);
    let script = t.0.join("bin/docker");
    fs::write(&script, DOCKER).unwrap();
    fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
    fs::create_dir_all(t.0.join(".config/squeal")).unwrap();
    reg
}
pub(super) fn allow(t: &Scratch, enabled: bool) {
    let root = t.0.join("repo");
    let policy = object! {"allow"=>object!{root.to_str().unwrap()=>object!{"enabled"=>enabled,"targets"=>array!["backend"]}}};
    let file = t.0.join(".config/squeal/containers.json");
    fs::write(file, squeal_json::to_string(&policy)).unwrap();
}
fn fixture(t: &Scratch) -> Registration {
    python(t);
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"],"python":".venv/bin/python","container":"backend"}],"containers":{"backend":{"image":"demo","keyMode":"image-id"}},"baseline":{"onStart":"lookup-then-run-missing"},"env":{"allowlist":["PATH"]}}"#);
    docker(t)
}
fn refused(e: &mut WorktreeEngine) {
    until(|| {
        pump(e, 0);
        e.control().problem.is_some()
    });
    assert!(
        e.control().problem.unwrap().contains("allow-container"),
        "{:?}",
        e.status()
    );
    assert!(!e.control().ready);
}
#[test]
fn live_consent_no_node_and_close() {
    let t = Scratch::new("consent");
    let reg = fixture(&t);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    refused(&mut e);
    assert!(!t.0.join("calls").exists());
    e.shutdown().unwrap();
    allow(&t, true);
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    inventory(&mut e, |index| {
        let d = &index.projects["py"].environment.descriptor;
        assert_eq!(d.node_version, "native");
        assert_eq!(d.arch, "arm64");
        assert_eq!(d.installed_dependencies, "container");
        assert_eq!(
            d.env_hash,
            squeal_keys::digest::sha256_text(r#"[["PATH","/image/bin"]]"#)
        );
    });
    assert!(t.0.join("live").exists());
    allow(&t, false);
    refused(&mut e);
    e.shutdown().unwrap();
    assert!(!t.0.join("live").exists());
    assert!(
        !fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .contains("payload")
    );
}
#[test]
fn container_rekeys_and_cancels_without_node() {
    let t = Scratch::new("container");
    let reg = fixture(&t);
    allow(&t, true);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    inventory(&mut e, |_| {});
    fs::write(t.0.join("rebuilt"), "").unwrap();
    let stale = result(&mut e, 0);
    assert_ne!(stale.files[0].decision, Decision::Accepted);
    assert!(
        !fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .contains("payload")
    );
    let pass = result(&mut e, 0);
    assert_eq!(pass.files[0].decision, Decision::Accepted, "{pass:?}");
    assert_ne!(stale.files[0].key, pass.files[0].key);
    assert_eq!(pass.files[0].states[0].outcome, Outcome::Pass);
    assert_eq!(pass.files[0].remote.as_deref(), Some("container backend"));
    t.write(
        "test_sample.py",
        "def test_sample():\n    assert False, 'broken'\n",
    );
    e.reconcile();
    let fail = result(&mut e, 1);
    assert_eq!(fail.files[0].states[0].outcome, Outcome::Fail, "{fail:?}");
    assert!(fail.files[0].states[0].fingerprint.is_some());
    fs::write(t.0.join("block"), "").unwrap();
    t.write("test_sample.py", "def test_sample(): pass\n");
    e.reconcile();
    native::cancel(&t, &mut e, 2);
    assert!(
        fs::read_to_string(t.0.join("calls"))
            .unwrap()
            .matches("rm\n")
            .count()
            >= 2
    );
    e.shutdown().unwrap();
    assert!(!t.0.join("live").exists());
}

#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn container_node_test_uses_verified_image_host() {
    let t = Scratch::new("image-node");
    let reg = docker(&t);
    t.write("squeal.config.json",r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"],"container":"backend"}],"containers":{"backend":{"image":"demo","keyMode":"image-id"}},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    allow(&t, true);
    let js = t.reg();
    let node = js.env.session_node().unwrap();
    fs::write(
        t.0.join("js"),
        format!("{}\n", node.parent().unwrap().display()),
    )
    .unwrap();
    let version = Command::new(node).arg("-v").output().unwrap();
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    inventory(&mut e, |index| {
        let d = &index.projects["app"].environment.descriptor;
        assert_eq!(
            d.node_version,
            std::str::from_utf8(&version.stdout).unwrap().trim()
        );
    });
    let pass = result(&mut e, 0);
    assert_eq!(pass.files[0].decision, Decision::Accepted, "{pass:?}");
    assert_eq!(pass.files[0].states[0].outcome, Outcome::Pass);
    assert_eq!(pass.files[0].remote.as_deref(), Some("container backend"));
    drop(e);
    assert!(!t.0.join("live").exists());
}

#[test]
fn nested_pytest_closes_on_policy_replacement() {
    let t = Scratch::new("nested");
    let reg = fixture(&t);
    allow(&t, true);
    fs::create_dir(t.0.join("repo/api")).unwrap();
    t.write(
        "api/test_nested.py",
        "import os\ndef test_sample(): assert os.getcwd().endswith('/api')\n",
    );
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","cwd":"api","include":["test_nested.py"],"python":"../.venv/bin/python","container":"backend"}],"containers":{"backend":{"image":"demo","keyMode":"image-id"}},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let pass = result(&mut e, 0);
    assert_eq!(pass.files[0].decision, Decision::Accepted, "{pass:?}");
    assert_eq!(pass.files[0].states[0].outcome, Outcome::Pass);
    assert!(t.0.join("live").exists());
    t.write(
        "squeal.config.json",
        r#"{"pytest":[{"name":"py","include":["test_sample.py"]}]}"#,
    );
    e.reconcile();
    inventory(&mut e, |_| {});
    assert!(!t.0.join("live").exists());
    e.shutdown().unwrap();
}

#[test]
fn docker_success_without_report_is_not_a_pass() {
    let t = Scratch::new("empty");
    let reg = fixture(&t);
    allow(&t, true);
    fs::write(t.0.join("empty"), "").unwrap();
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    inventory(&mut e, |_| {});
    let batch = result(&mut e, 0);
    assert_eq!(batch.end, End::Crashed);
    assert!(
        batch
            .failure
            .unwrap()
            .to_string_lossy()
            .contains("exit code 0")
    );
    assert!(batch.files[0].states.is_empty());
    assert!(!e.status().files[0].current);
    fs::remove_file(t.0.join("empty")).unwrap();
    e.request(&[batch.files[0].file.clone()], 500).unwrap();
    assert_eq!(result(&mut e, 1).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
    assert!(!t.0.join("live").exists());
}

fn rebuild(strict: bool, change: bool) {
    let t = Scratch::new("writer");
    let reg = fixture(&t);
    if !strict {
        t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"],"python":".venv/bin/python","container":"backend"}],"containers":{"backend":{"image":"demo"}},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    }
    if change {
        fs::write(t.0.join("change-env"), "").unwrap();
    }
    t.write(
        "test_sample.py",
        "import os\ndef test_sample(): assert not os.getenv('PYTEST_DISABLE_PLUGIN_AUTOLOAD')\n",
    );
    allow(&t, true);
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    inventory(&mut e, |_| {});
    inventory(&mut e, |_| fs::write(t.0.join("rebuilt"), "").unwrap());
    let before = result(&mut e, 0);
    if change || strict {
        assert_ne!(before.files[0].decision, Decision::Accepted, "{before:?}");
        assert!(before.files[0].states.is_empty());
    } else {
        assert_eq!(before.files[0].decision, Decision::Accepted, "{before:?}");
    }
    e.shutdown().unwrap();
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let after = result(&mut e, 0);
    assert_eq!(
        before.files[0].key == after.files[0].key,
        !strict && !change
    );
    assert_eq!(after.files[0].decision, Decision::Accepted, "{after:?}");
    assert_eq!(
        after.files[0].states[0].outcome,
        if change { Outcome::Fail } else { Outcome::Pass }
    );
    e.shutdown().unwrap();
    assert!(!t.0.join("live").exists());
}
#[test]
fn rebuild_strict_image_id() {
    rebuild(true, true);
}
#[test]
fn rebuild_mandatory_env() {
    rebuild(false, true);
}
#[test]
fn rebuild_equivalent_content() {
    rebuild(false, false);
}
#[path = "container/beside.rs"]
mod beside;
#[path = "container/broad.rs"]
mod broad;
#[path = "container/bytecode.rs"]
mod bytecode;
#[path = "container/coverage.rs"]
mod coverage;
#[path = "container/digest.rs"]
mod digest;
#[path = "container/kept.rs"]
mod kept;
#[path = "container/lifetime.rs"]
mod lifetime;
#[cfg(target_os = "linux")]
#[path = "container/second.rs"]
mod second;
#[path = "container/warm.rs"]
mod warm;
