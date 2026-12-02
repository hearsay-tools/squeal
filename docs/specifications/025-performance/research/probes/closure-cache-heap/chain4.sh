#!/usr/bin/env bash
# Throwaway (sandbox only): chain3.sh for the second set (the repaired candidate, plugin-cand2):
# the same short lives, plus cpaths.mjs on the shared store before and after each life
# ($P/out/<id>/cpaths.txt). The snapshot summaries cover only this chain's lives.
. /home/user/probe/denv2.sh
ids=
for step in "$@"; do
  IFS=: read -r id b port prof <<< "$step"; ids="$ids $id"
  echo "$(date -u +%FT%TZ) start $step"
  rm -rf /home/user/plugin && cp -a /home/user/plugin-$b /home/user/plugin
  before=$(node $PR/cpaths.mjs $STORE 2>&1)
  SHORT=1 bash $PR/life2.sh $id gc $port $prof > $P/out/life-$id.out 2>&1
  echo "gc $b $(node /home/user/plugin/dist/cli/squeal.mjs --version)" > $P/out/$id/variant
  for p in $(pgrep -f "squeal-[a-z0-9+]*\.mjs (daemon|store-process)"); do kill $p; done; sleep 3
  printf 'before %s\nafter %s\n' "$before" "$(node $PR/cpaths.mjs $STORE 2>&1)" > $P/out/$id/cpaths.txt
  git -C $R worktree remove --force /home/user/wt-$id 2>/dev/null; rm -rf /home/user/wt-$id; git -C $R worktree prune
  echo "$(date -u +%FT%TZ) end $step"
done
bash $PR/collect2.sh > /home/user/collect.out 2>&1
for d in $P/out/*/; do id=$(basename $d); [ -d $P/sum/$id ] && cp $d/variant $P/sum/$id/ && { [ -e $d/cpaths.txt ] && cp $d/cpaths.txt $P/sum/$id/; true; }; done
node $PR/table.mjs $P/sum/* > $P/table.tsv 2>&1
for id in $ids; do s=$P/out/$id/end.heapsnapshot; [ -e $s ] || continue
  for w in imports sha1; do node --max-old-space-size=12000 $PR/snap-summary.mjs $s --who $w > $P/sum/$id/who-$w.txt 2>&1; done
  node --max-old-space-size=12000 $PR/snap-summary.mjs $s --top 25 > $P/sum/$id/snap-end.txt 2>&1
  node --max-old-space-size=12000 $PR/snap-summary.mjs $P/out/$id/started.heapsnapshot --top 25 > $P/sum/$id/snap-started.txt 2>&1
done
cd $P && tar czf sum.tgz sum table.tsv out/seed-phases.jsonl
echo CHAIN-DONE
