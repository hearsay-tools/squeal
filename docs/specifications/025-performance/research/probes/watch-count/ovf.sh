#!/usr/bin/env bash
# Throwaway (question 3, queue overflow): the daemon starts while fs.inotify.max_queued_events is
# $Q (an inotify instance keeps the limit it was created with), then the limit goes back to 16,384.
# Three bursts each append to the 2,000 tracked files of docs/probe/ovf/ from one process; waitrev
# reports how many a watch batch kept and when the revisions named them. Usage: ovf.sh <tag>
set -u
source /home/user/probe/env.sh; source /home/user/probe/lib.sh; source /home/user/wc/lib-wc.sh
T=$1; O=$P/wc/$T; mkdir -p $O; export ROOTS=$R STORE=$R/.git/squeal/store.sqlite
LOG=$O/daemon-ovf.out; Q=${Q:-64}
cd $R
PATHS=$(for i in $(seq -w 1 2000); do echo docs/probe/ovf/o$i.md; done)
sudo sysctl -qw fs.inotify.max_queued_events=$Q
touch $LOG; ( sleep 1; WCLOG=$LOG start_wc $T ) & wait_watch $LOG
sudo sysctl -qw fs.inotify.max_queued_events=16384
for N in 1 2 3; do
  sleep 8; s=$(date +%s%3N)
  node -e 'const fs=require("fs");for(let i=1;i<=2000;i++)fs.appendFileSync("docs/probe/ovf/o"+String(i).padStart(4,"0")+".md",process.argv[1]+"\n")' "$T$N $s"
  r=$(node /home/user/wc/waitrev.mjs $STORE $s 200000 --log $LOG $PATHS)
  echo "{\"tag\":\"$T\",\"rep\":$N,\"case\":\"overflow-q$Q\",\"r\":$r}" | tee -a $O/cases.jsonl | cut -c1-400
done
stop_wc
echo OVF-DONE-$T
