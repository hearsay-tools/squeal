#!/usr/bin/env bash
# Throwaway (question 2): squeal code --base on a wide and a narrow change, coverage off then on,
# twice each, in this repository's copy. The daemon's runs go to the fake remote (fake-ssh.sh).
set -u
source /home/user/probe/env.sh
O=/home/user/p/q2; mkdir -p $O
log() { echo "$(date -u +%FT%TZ) $*" >> $O/log; }
cd $R
$S stop >/dev/null 2>&1 || true; sleep 5
git checkout -q -f main && git clean -fdq
rm -rf .git/squeal $P/fake/home/.squeal-remote/squeal/trees
git checkout -q -B main-on main
node -e 'const f="squeal.config.json",fs=require("fs");const c=JSON.parse(fs.readFileSync(f,"utf8"));c.coverage.enabled=true;fs.writeFileSync(f,JSON.stringify(c,null,2)+"\n")'
git commit -qam "coverage on (sandbox copy)"
for base in main main-on; do
  git checkout -q -B narrow-$base $base; sed -i '33a\  void 0;' src/harness/antigravity/kept.ts; git commit -qam narrow
  git checkout -q -B wide-$base $base; sed -i '78a\  void 0;' src/core/code/gate/estimate.ts; git commit -qam wide
done
gate() { # name base
  log "gate $1 start"
  /usr/bin/time -v -o $O/$1.time $S code --base $2 --timeout 3000 --json > $O/$1.json 2> $O/$1.err
  log "gate $1 exit $?"
}
quiet() { # name
  local s=$(date +%s.%N)
  $S status --wait 3600000 > $O/$1.status 2>&1
  log "quiet $1 $(echo "$(date +%s.%N) - $s" | bc) s"
}
log "off arm (no daemon)"
for b in narrow wide; do git checkout -q $b-main; for n in 1 2; do gate off-$b-$n main; done; done
log "on arm"
git checkout -q main-on
$S start > $O/on-start.txt 2>&1
quiet on-start
for b in narrow wide; do
  git checkout -q $b-main-on
  quiet on-$b-daemon
  for n in 1 2; do gate on-$b-$n main-on; done
done
$S status --full > $O/on-final-status.txt 2>&1
log DONE
