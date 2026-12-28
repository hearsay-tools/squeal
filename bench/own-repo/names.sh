#!/usr/bin/env bash
# names.sh <P|B>: every entry of the worktree's root that comes or goes while each file runs alone (P: plain Vitest, B: the beta)
set -euo pipefail
IN=$(cd "$(dirname "$0")" && pwd); s=$1; . "$IN/env.sh" $s; O=/home/user/names; mkdir -p $O; cd /home/user/$s/w
FILES="test/ci-shard.test.ts test/runners/vitest/filters-from.test.ts test/runners/vitest/own-provider-mocks.test.ts"
watched() { # <name> <command>...
  local n=$1; shift; echo "== $s $n"
  inotifywait -q -m -e create,delete,moved_from,moved_to,attrib --timefmt %T --format '%T %e %w%f' . test/fixtures/vitest > $O/$s-$n.events & local w=$!
  sleep 2; local rc=0; "$@" > $O/$s-$n.out 2>&1 || rc=$?; sleep 2; kill $w; echo "exit $rc"; tail -n 12 $O/$s-$n.out
  echo "-- events: $(wc -l < $O/$s-$n.events)"; head -n 40 $O/$s-$n.events
}
if [ $s = B ]; then
  python3 -I - <<'P'
import json
f='squeal.config.json'; d=json.load(open(f)); d['baseline']['onStart']='lookup-only'; open(f,'w').write(json.dumps(d,indent=2)+'\n')
P
  clean git commit -qam "look up only"
  watched start clean squeal start; sleep 60
  for f in $FILES; do watched "$(basename $f .test.ts)" clean squeal run tests $f --wait 240000; clean squeal why $f 2>&1 | grep -A2 'Known state' || true; done
  watched together clean squeal run tests $FILES --wait 240000
  clean squeal stop || echo "stop: $?"
else
  for f in $FILES; do n=$(basename $f .test.ts); watched $n clean pnpm exec vitest run $f
    watched $n-traced clean strace -f -qq -e trace=%file -o $O/$n.strace pnpm exec vitest run $f
    echo "-- writes to the root itself"; grep -E "(O_CREAT|mkdir|rename|unlink|rmdir|symlink|link)" $O/$n.strace | grep -E "\"(/home/user/P/w/|\./)?[^/\"]+\"" | grep -v ENOENT | head -n 30 || echo none
    rm -f $O/$n.strace
  done
fi
git status --short
