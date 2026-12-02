#!/usr/bin/env bash
# Throwaway (sandbox only): summaries of every finished life on this sandbox into $P/sum/<id>/,
# small enough to keep: gc.json, heap.txt (whole life) and heap-<phase>.json (per phase), waste.txt
# and waste.json, low.json, threads.json, prof.json (a cpu life: analyze-prof.mjs), phases.jsonl,
# results.txt (test-file results recorded, read-only from the store), cpu.txt (BogoMIPS).
. /home/user/probe/denv2.sh

for O in $P/out/*/; do id=$(basename $O); [ -e $O/phases.jsonl ] || continue; grep -q LIFE-DONE $P/out/life-$id.out 2>/dev/null || continue
  D=$P/sum/$id; mkdir -p $D; cp $O/phases.jsonl $O/variant $D/; B=$CLI/squeal-$(cat $O/variant).mjs
  node $PR/gc-phases.mjs $O --json > $D/gc.json 2>&1
  grep -o 'a last-resort GC took .*' $O/daemon.log > $D/forced-gc.txt
  if ls $O/heap-*.json >/dev/null 2>&1; then
    node $PR/analyze-heap.mjs $B $O/heap-*.json --top 40 > $D/heap.txt
    for h in $O/heap-*.json; do n=$(basename $h .json); node $PR/analyze-heap.mjs $B $h --top 15 --json > $D/$n.sum.json; done
  fi
  [ -e $O/waste.json ] && { node $PR/waste-summary.mjs $B $O/waste.json --top 40 > $D/waste.txt; node $PR/waste-summary.mjs $B $O/waste.json --top 60 --json > $D/waste.json; cp $O/waste-*.json $D/ 2>/dev/null; }
  ls $O/low.* >/dev/null 2>&1 && for f in $O/low.*; do cp $f $D/; done
  [ -e $O/threads.json ] && cp $O/threads.json $D/
  [ -e $O/prof.cpuprofile ] && node $PR/analyze-prof.mjs $O/prof.cpuprofile $B --json > $D/prof.json 2>&1
  cp $O/status-*.txt $D/ 2>/dev/null
  t0=$(head -1 $O/phases.jsonl | grep -o '"t":[0-9]*' | cut -d: -f2); t1=$(tail -1 $O/phases.jsonl | grep -o '"t":[0-9]*' | cut -d: -f2)
  node -e 'const {DatabaseSync}=require("node:sqlite");const db=new DatabaseSync(process.argv[1],{readOnly:true});const cols=db.prepare("pragma table_info(runs)").all().map(r=>r.name);console.log(JSON.stringify({cols,runs:db.prepare("select count(*) n from runs where started_at between ? and ?").get(+process.argv[2],+process.argv[3])}))' $STORE $t0 $t1 > $D/results.txt 2>&1
  grep -c 'promotion:' $O/daemon.log >> $D/results.txt
  grep -m1 bogomips /proc/cpuinfo > $D/cpu.txt
done
cd $P && tar czf sum.tgz sum && echo COLLECTED
