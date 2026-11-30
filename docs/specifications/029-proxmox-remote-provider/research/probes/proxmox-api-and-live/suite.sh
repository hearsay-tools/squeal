#!/bin/sh
# Throwaway (029 proxmox-api-and-live). The measurement set on one guest, after bootstrap.sh.
# Probes in /tmp (copied unchanged from 026's boat-sandboxes and agent37-sandboxes). Detached:
#   ssh.sh <guest> 'nohup sh -s <label> > /tmp/suite.log 2>&1 < /dev/null &' ... (see README)
L=${1:-run}
export PATH=$HOME/.local/bin:$PATH NO_COLOR=1
R=$HOME/squeal
step() { echo "## $1 $(date -u +%T)"; }
vt() { # label, files...
  lab=$1; shift; cd $R; s=$(date +%s%N)
  out=$(node_modules/.bin/vitest run "$@" --reporter=dot 2>&1); rc=$?
  echo "$L $lab: exit $rc wall $(( ($(date +%s%N) - s) / 1000000 )) ms; $(printf '%s\n' "$out" | grep -E 'Test Files|Tests  |Duration' | tr -s ' ' | tr '\n' ';')"
  [ $rc -eq 0 ] || printf '%s\n' "$out" | grep -E "FAIL|Error|×|expected" | head -12
}
echo "## env user=$(id -un) uid=$(id -u) kernel=$(uname -r) virt=$(systemd-detect-virt 2>/dev/null) cpus=$(nproc) mem=$(free -m | awk '/Mem/{print $2}')MiB"
echo "## disk $(df -hT $HOME | tail -1)"
step dsync-1; sh /tmp/dsync.sh "$L-1"
step capacity; sh /tmp/run-tests.sh "$L-1" capacity; sh /tmp/run-tests.sh "$L-2" capacity
step git; sh /tmp/run-tests.sh "$L" git
step chmod; vt chmod test/cli/remove.test.ts test/cli/stop-lock.test.ts
step driver-vitest; node /tmp/driver.mjs vitest $R $R '"local"'
step driver-vitest-coverage; node /tmp/driver.mjs vitest $R $R '"local"' coverage
step driver-nodetest; sh /tmp/nt-fixture.sh; node /tmp/driver.mjs nodetest $HOME/nt '"local"'
step compat-home; node /tmp/compat.mjs $HOME
step compat-tmp; node /tmp/compat.mjs /tmp
step cpu; node /tmp/cpu.mjs 30
step slice50; cd $R; vt slice50 $(ls test/scheduler/*.test.ts | head -50) --maxWorkers=4
echo "load: $(cat /proc/loadavg)"
step dsync-2; sh /tmp/dsync.sh "$L-2"
echo SUITE-DONE $(date -u +%T)
