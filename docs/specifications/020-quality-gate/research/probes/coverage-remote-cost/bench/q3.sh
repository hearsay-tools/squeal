#!/usr/bin/env bash
# Throwaway (questions 2 and 3 on the bench project): squeal code --base after the daemon's remote runs,
# coverage on with the remote on this Node (26.13.0) or another (24.22.1), and coverage off; twice each.
set -u
source /home/user/b/probe/env.sh
O=$P/q3; mkdir -p $O
log() { echo "$(date -u +%FT%TZ) $*" >> $O/log; }
for w in 0 1 2; do (cd $W/wt$w && $S stop >/dev/null 2>&1); done
cd $W/wt0
git checkout -q -f main && git clean -fdq
# A Node pin that lets a Node 24 remote serve under remote-key (D10.2); the template has none.
node -e 'const fs=require("fs");const p=JSON.parse(fs.readFileSync("package.json","utf8"));p.engines={node:">=22"};fs.writeFileSync("package.json",JSON.stringify(p,null,2)+"\n")'
git commit -qam "engines >=22 (probe)"
edit() { if [ $1 = core ]; then sed -i 's/return n % 7;/return (n % 7) + 0;/' src/core.ts; else sed -i "s/ + $1;\$/ + $1 + 0;/" src/m$1.ts; fi; }
gate() { /usr/bin/time -v -o $O/$1.time $S code --base main --json > $O/$1.json 2> $O/$1.err; log "gate $1 exit $?"; }
run_case() { # name remoteNode on|off edit
  local name=$1 node=$2 arm=$3 e=$4
  $S stop > /dev/null 2>&1; sleep 2
  git checkout -q -f main && git clean -fdq; rm -rf .git/squeal
  bash /home/user/b/probe/fake-ssh.sh $node > $O/$name.remote.json
  if [ $arm = off ]; then echo '{ "coverage": { "enabled": false } }' > squeal.config.json; else echo '{}' > squeal.config.json; fi
  if [[ $name == *nopin* ]]; then node -e 'const fs=require("fs");const p=JSON.parse(fs.readFileSync("package.json","utf8"));delete p.engines;fs.writeFileSync("package.json",JSON.stringify(p,null,2)+"\n")'; fi
  git commit -qam "config $arm" --allow-empty
  local base=$(git rev-parse HEAD)
  git checkout -q -B case-$name main; edit $e; git commit -qam "change $e"
  if [ $arm = on ]; then
    git checkout -q main; $S start > $O/$name.start 2>&1; $S status --wait 600000 > $O/$name.settle 2>&1
    git checkout -q case-$name; local s=$(date +%s%3N)
    $S status --wait 600000 > $O/$name.daemon 2>&1; log "$name daemon quiet $(( $(date +%s%3N) - s )) ms"
  else
    git checkout -q case-$name
  fi
  gate $name-1; gate $name-2
  $S status --full > $O/$name.status 2>&1
  git checkout -q main
}
log start
run_case wide-on-same node on core
run_case narrow-on-same node on 150
run_case wide-off node off core
run_case narrow-off node off 150
run_case narrow-on-other /usr/local/bin/node on 150
run_case narrow-on-nopin-other /usr/local/bin/node on 150
$S stop > /dev/null 2>&1
log DONE
