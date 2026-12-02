#!/usr/bin/env bash
# Throwaway (sandbox only): short lives (SHORT=1, ../daemon-alloc/life2.sh) one after another, each
# with the release's or the candidate's plugin copied to /home/user/plugin first (so the CLI that
# asks `status --wait` and the daemon are one version). Step: "<id>:<rel|cand>:<port>:<none|snap>".
# The life's variant file then names the build. Ends with collect2.sh and table.mjs.
. /home/user/probe/denv2.sh
for step in "$@"; do
  IFS=: read -r id b port prof <<< "$step"
  echo "$(date -u +%FT%TZ) start $step"
  rm -rf /home/user/plugin && cp -a /home/user/plugin-$b /home/user/plugin
  SHORT=1 bash $PR/life2.sh $id gc $port $prof > $P/out/life-$id.out 2>&1
  echo "gc $b $(node /home/user/plugin/dist/cli/squeal.mjs --version)" > $P/out/$id/variant
  for p in $(pgrep -f "squeal-[a-z0-9+]*\.mjs (daemon|store-process)"); do kill $p; done; sleep 3
  git -C $R worktree remove --force /home/user/wt-$id 2>/dev/null; rm -rf /home/user/wt-$id; git -C $R worktree prune
  echo "$(date -u +%FT%TZ) end $step"
done
bash $PR/collect2.sh > /home/user/collect.out 2>&1
for d in $P/out/*/; do id=$(basename $d); [ -d $P/sum/$id ] && cp $d/variant $P/sum/$id/; done
node $PR/table.mjs $P/sum/* > $P/table.tsv 2>&1
for s in $P/out/*/end.heapsnapshot; do id=$(basename $(dirname $s))
  for w in imports sha1; do node --max-old-space-size=12000 $PR/snap-summary.mjs $s --who $w > $P/sum/$id/who-$w.txt 2>&1; done
  node --max-old-space-size=12000 $PR/snap-summary.mjs $s --top 25 > $P/sum/$id/snap-end.txt 2>&1
  node --max-old-space-size=12000 $PR/snap-summary.mjs $(dirname $s)/started.heapsnapshot --top 25 > $P/sum/$id/snap-started.txt 2>&1
done
cd $P && tar czf sum.tgz sum table.tsv out/seed-phases.jsonl
echo CHAIN-DONE
