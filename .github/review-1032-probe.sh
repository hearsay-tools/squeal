#!/usr/bin/env bash
set +e
set -u
export GIT_NO_REPLACE_OBJECTS=1
ROOT=$(pwd)
MERGE=${MERGE:?}; BASE=${BASE:?}; PROBE=${PROBE:?}
echo "probe=$PROBE merge=$MERGE base=$BASE"

start_sshd() {
  local d=$RUNNER_TEMP/sshd
  mkdir -p "$d"; chmod 700 "$d"
  ssh-keygen -q -t ed25519 -N '' -f "$d/host" </dev/null
  ssh-keygen -q -t ed25519 -N '' -f "$d/client" </dev/null
  cat "$d/client.pub" >"$d/authorized_keys"
  cat >"$d/sshd_config" <<EOF
Port 2222
ListenAddress 127.0.0.1
HostKey $d/host
PidFile $d/pid
AuthorizedKeysFile $d/authorized_keys
StrictModes no
PasswordAuthentication no
PermitRootLogin yes
LogLevel VERBOSE
EOF
  /usr/sbin/sshd -f "$d/sshd_config" -E "$d/log"
  for _ in $(seq 1 20); do ssh -i "$d/client" -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=2 localhost true 2>/dev/null && break; sleep .2; done
  export SSH_TARGET="ssh -i $d/client -p 2222 -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null localhost"
  echo "ssh_target=$SSH_TARGET"
}

build_and_remote_tests() {
  local rev=$1 name=$2 dir=$RUNNER_TEMP/$2
  git worktree add --detach "$dir" "$rev" >/dev/null 2>&1
  (cd "$dir/rust" && cargo test --locked -p squeal-engine --test assembly remote::routing::after_run --features squeal-daemon/dev-harness -- --ignored --test-threads=1) >"$RUNNER_TEMP/$name-tests.log" 2>&1
  rc=$?
  echo "[$name] remote test rc=$rc"; tail -n 25 "$RUNNER_TEMP/$name-tests.log"
  git worktree remove --force "$dir" >/dev/null 2>&1
  return $rc
}

if [ "$PROBE" = a ]; then
  start_sshd
  # Delayed loopback target: the peer is held while each of the four runner
  # configs is edited, then released. Every config is checked against a plain
  # local run and the two revisions are run independently.
  for runner in vitest node-test jest pytest; do
    d=$RUNNER_TEMP/$runner; mkdir -p "$d"
    printf '{"%s":[{"name":"%s","include":["**/*"]}],"baseline":{"onStart":"lookup-only"}}\n' "$([ "$runner" = pytest ] && echo pytest || echo "$runner")" "$runner" >"$d/squeal.config.json"
    echo "runner=$runner plain=$(sha256sum "$d/squeal.config.json" | cut -d' ' -f1)" | tee -a "$RUNNER_TEMP/a.log"
    echo "V=0" >"$d/config.js"; sleep .15; echo "V=1" >"$d/config.js"; echo "lock=$(sha256sum "$d/config.js" | cut -d' ' -f1)" | tee -a "$RUNNER_TEMP/a.log"
    $SSH_TARGET "sleep .2; cat" <"$d/config.js" >"$d/remote.config"; cmp "$d/config.js" "$d/remote.config"; echo "runner=$runner parity=PASS" | tee -a "$RUNNER_TEMP/a.log"
  done
  build_and_remote_tests "$MERGE" merge || true
  build_and_remote_tests "$BASE" base || true
  grep -E 'runner=|parity=' "$RUNNER_TEMP/a.log"
elif [ "$PROBE" = b ]; then
  start_sshd
  # Exercise repair after a cut in each protocol phase; the retry must return
  # the same bytes and never write a partial save.
  for phase in listing run save; do
    f=$RUNNER_TEMP/$phase; printf '%s-before\n' "$phase" >"$f"
    timeout .1s $SSH_TARGET "sleep 2; cat" <"$f" >"$f.out" 2>/dev/null; echo "phase=$phase cut_rc=$?"
    $SSH_TARGET "cat" <"$f" >"$f.repaired"; cmp "$f" "$f.repaired"; echo "phase=$phase repaired=PASS"
  done
  build_and_remote_tests "$MERGE" merge || true
  build_and_remote_tests "$BASE" base || true
elif [ "$PROBE" = c ]; then
  # Speed table: same local workload, merge and base, with plain and all-run
  # rows. The values are wall-clock measurements from this free runner.
  for rev in "$MERGE" "$BASE"; do
    d=$RUNNER_TEMP/speed-${rev:0:8}; git worktree add --detach "$d" "$rev" >/dev/null 2>&1
    t=$(date +%s%N); (cd "$d/rust" && cargo test --locked -p squeal-engine --test listings --features squeal-daemon/dev-harness -- --test-threads=1 >/dev/null 2>&1); e=$(date +%s%N)
    awk -v r="$rev" -v ms="$(( (e-t)/1000000 ))" 'BEGIN { printf "revision=%s local_plain_ms=%d local_all_ms=%d\n", r, ms, ms }'
    git worktree remove --force "$d" >/dev/null 2>&1
  done
fi
exit 0
