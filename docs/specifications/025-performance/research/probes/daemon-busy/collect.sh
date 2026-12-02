#!/usr/bin/env bash
# Throwaway (sandbox only): phases.mjs --json for every finished life and multi run under $P/out
# (one with its profile written), into <dir>/phases[-w].json; prints "<name> <file>" per result.
. /home/user/probe/denv.sh
for O in $P/out/*/; do n=$(basename $O)
  for pf in $O/phases*.jsonl; do [ -e "$pf" ] || continue
    s=$(basename $pf .jsonl); w=${s#phases}; prof=$O/prof$w.cpuprofile; log=$O/daemon$w.log
    [ -e $prof ] || continue; out=$O/$s.json
    [ -e $out ] || node $PR/phases.mjs $pf $log $prof $O/prof$w.log $CLI/squeal-instr.mjs --json > $out
    echo "$n$w $out"
  done
done
