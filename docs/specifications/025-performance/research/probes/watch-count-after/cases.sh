#!/usr/bin/env bash
# Throwaway: ../watch-count/cases.sh for this probe's tags (bef, aft; bef22, aft22 on Node 22.19.0):
# every kind of edit against one daemon, three repetitions (skipped with CASES=0), then
# three rescan windows (a new ignored directory under a watched one). Usage: cases.sh <tag>
# tag: bef (squeal--v0.1.735), aft (the candidate, 0.1.736); a "22" suffix runs Node 22.19.0.
# Each case: the action, then waitrev.mjs until every path is in a revision (NET ms) or, for the
# --absent cases, 40 s in which none may be. "keptMs" = the watcher's batch kept the path.
set -u
source /home/user/probe/env.sh; source /home/user/probe/lib.sh; source /home/user/wc/lib-wc.sh; source /home/user/wca/lib-wca.sh
T=$1; O=$P/wc/$T; mkdir -p $O; export ROOTS=$R STORE=$R/.git/squeal/store.sqlite
D=docs/probe; NET=${NET:-150000}; LOG=$O/daemon.out
cd $R
case_() { # <name> <timeout> <action> <path|--absent>...
  local name=$1 to=$2 act=$3; shift 3
  sleep 3
  local s=$(date +%s%3N)
  ( eval "$act" ) > $O/action.log 2>&1
  local r=$(node /home/user/wc/waitrev.mjs $STORE $s $to --log $LOG "$@")
  echo "{\"tag\":\"$T\",\"rep\":$N,\"case\":\"$name\",\"r\":$r}" | tee -a $O/cases.jsonl | cut -c1-300
}
stamp() { echo "$T $N $(date +%s%N)"; }
start_wc $T; wait_watch $LOG; sleep 30
node /home/user/wc/watches.mjs $(daemon_pid $R) $R /home/user/outside > $O/watches-start.json; cat $O/watches-start.json
grep '"k":"watch"' $LOG | tail -1
for N in $( [ "${CASES:-1}" = 0 ] || echo 1 2 3); do
  X=${T%22}$N
  case_ write $NET "printf '\nw %s\n' \"$(stamp)\" >> $D/w.md" $D/w.md
  case_ atomic $NET "cp $D/a.md $D/.a.md.tmp.4242 && printf '\na %s\n' \"$(stamp)\" >> $D/.a.md.tmp.4242 && mv $D/.a.md.tmp.4242 $D/a.md" $D/a.md
  # The rename and delete cases need the files prep.sh made per tag (bef, aft); skipped for other tags.
  if [ -e $D/rf$X.md ]; then
    case_ rename-file $NET "mv $D/rf$X.md $D/rf${X}x.md" $D/rf$X.md $D/rf${X}x.md
    case_ delete-file $NET "rm $D/df$X.md" $D/df$X.md
    case_ rename-dir $NET "mv $D/rd$X $D/rd${X}x" $D/rd$X/a.md $D/rd$X/b.md $D/rd$X/c.md $D/rd${X}x/a.md $D/rd${X}x/b.md $D/rd${X}x/c.md
    case_ write-in-renamed $NET "printf '\nr %s\n' \"$(stamp)\" >> $D/rd${X}x/a.md" $D/rd${X}x/a.md
    case_ delete-dir $NET "rm -rf $D/dd$X" $D/dd$X/a.md $D/dd$X/b.md $D/dd$X/c.md
  fi
  case_ new-dir $NET "mkdir -p $D/nd$X/a/b && echo 1 > $D/nd$X/f.md && echo 1 > $D/nd$X/a/f.md && echo 1 > $D/nd$X/a/b/f.md" $D/nd$X/f.md $D/nd$X/a/f.md $D/nd$X/a/b/f.md
  case_ new-dir-late-write $NET "printf 'late %s\n' \"$(stamp)\" >> $D/nd$X/a/b/f.md" $D/nd$X/a/b/f.md
  case_ checkout-100 $NET 'if [ "$(git branch --show-current)" = main ]; then git checkout -q co; else git checkout -q main; fi' $(for i in $(seq -w 1 100); do echo $D/co/c$i.md; done)
  case_ via-symlinked-dir $NET "printf '\nl %s\n' \"$(stamp)\" >> .agents/skills/researcher/SKILL.md" .claude/skills/researcher/SKILL.md .agents/skills/researcher/SKILL.md
  case_ behind-linked-dir $NET "printf '\no %s\n' \"$(stamp)\" >> /home/user/outside/base.md" $D/ext/base.md
  case_ behind-linked-dir-new $NET "echo n > /home/user/outside/n$X.md" $D/ext/n$X.md
  case_ hard-link-elsewhere $NET "printf '\nh %s\n' \"$(stamp)\" >> /home/user/hl/h.md" $D/h.md
  case_ mmap $NET "python3 /home/user/probe/mmap-write.py $D/m.md $((30 + RANDOM % 200)) $(printf '%x' $((RANDOM % 16)))" $D/m.md
  case_ gi-setup $NET "mkdir -p $D/gi$X && echo 1 > $D/gi$X/f.md" $D/gi$X/f.md
  case_ gi-exclude $NET "printf 'gi%s/\n' $X >> $D/.gitignore" $D/.gitignore
  case_ gi-excluded-write 40000 "printf 'e %s\n' \"$(stamp)\" >> $D/gi$X/f.md" --absent $D/gi$X/f.md
  case_ gi-include $NET "sed -i '/^gi$X\/\$/d' $D/.gitignore" $D/.gitignore $D/gi$X/f.md
  case_ gi-included-write $NET "printf 'i %s\n' \"$(stamp)\" >> $D/gi$X/f.md" $D/gi$X/f.md
  case_ nested-repo 40000 "mkdir $D/nest$X && git -C $D/nest$X init -q && echo a > $D/nest$X/a.md" --absent $D/nest$X/a.md
  case_ nested-repo-write 40000 "echo b >> $D/nest$X/a.md" --absent $D/nest$X/a.md
done
# Rescan windows: main-thread CPU from the new ignored directory until the daemon is quiet.
O0=$O; O=$O/rescan; mkdir -p $O
for N in 1 2 3; do settle; window ignored-$N "mkdir $D/ig$T$N && echo x > $D/ig$T$N/x.txt"; done
O=$O0
node /home/user/wc/watches.mjs $(daemon_pid $R) $R /home/user/outside > $O/watches-end.json; cat $O/watches-end.json
grep '"k":"update"' $LOG > $O/updates.jsonl || true
stop_wc
grep -E '"k":"(watch|files)"' $LOG > $O/watch-lines.jsonl || true
echo CASES-DONE-$T
