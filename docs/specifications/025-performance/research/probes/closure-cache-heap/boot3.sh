#!/usr/bin/env bash
# Throwaway (sandbox only): prepares the sandbox and runs every life of closure-cache-heap.md,
# detached from one call. Inputs pushed to /home/user/in: repo.tgz (git archive of squeal--v0.1.735,
# the replay's repository, as in ../daemon-alloc/), plugin-rel.tgz and plugin-cand.tgz (git archive
# of plugins/claude-code at squeal--v0.1.737 and at the candidate). Probes in /home/user/probe:
# ../watcher-cpu/setup.sh, ../daemon-busy/{denv,running}.*, ../daemon-alloc/* and this folder.
# Usage: boot3.sh <step>... (chain3.sh steps)
set -u
sudo sysctl -w fs.inotify.max_user_watches=501369 >/dev/null
mkdir -p /home/user/p/out
bash /home/user/probe/setup.sh > /home/user/setup.log 2>&1 || { echo SETUP-FAILED; exit 1; }
for b in rel cand; do
  rm -rf /home/user/plugin-$b && mkdir -p /home/user/plugin-$b && tar xzf /home/user/in/plugin-$b.tgz -C /home/user/plugin-$b --strip-components=2
  (cd /home/user/plugin-$b/dist/cli && node /home/user/probe/patch2.mjs squeal.mjs gc && node squeal.mjs --version)
done
. /home/user/probe/denv2.sh
use() { rm -rf /home/user/plugin && cp -a /home/user/plugin-$1 /home/user/plugin; }
# The seed: the main checkout's release daemon runs the whole suite once (../daemon-busy/seed.sh).
use rel; cd $R
start_daemon $R gc $P/out/seed-daemon.log 9300
sleep 8; d=$(daemon_pid $R); echo "seed daemon $d"
mark $P/out/seed-phases.jsonl $d start
$S status --wait 600000 >/dev/null 2>&1; mark $P/out/seed-phases.jsonl $d started
$S run --all --wait > $P/out/seed-run.log 2>&1; echo "seed run exit $?"
quiet $d 10 7200; mark $P/out/seed-phases.jsonl $d done
$S status > $P/out/seed-status.txt 2>&1; $S stop > /dev/null 2>&1; sleep 5
echo SEED-DONE
cd /home/user; exec bash /home/user/probe/chain3.sh "$@"
