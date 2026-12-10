#!/bin/bash
# Throwaway probe (ci-runner-savings): for each main push run of this repository, the smallest
# number of non-docs paths that differ from an earlier green CI run (cand/* or main) within 72 h.
# Reads $TMPDIR/crs/squeal-pushes.txt ("M|C sha conclusion created branch", newest first).
# for each main push run, smallest diff to an earlier green CI'd SHA (cand or main) within 72h
tac $TMPDIR/crs/squeal-pushes.txt > $TMPDIR/crs/pushes-asc.txt
declare -a GS GT
while read k s c t b; do
  if [ "$k" = M ]; then
    best=""; bestn=999999; bestcls=""
    now=$(date -d "$t" +%s)
    for i in "${!GS[@]}"; do
      [ $((now-GT[$i])) -gt 259200 ] && continue
      files=$(git diff --name-only ${GS[$i]} $s)
      n=$(printf "%s\n" "$files" | grep -v '^$' | grep -cv '^docs/')
      if [ $n -lt $bestn ]; then bestn=$n; best=${GS[$i]}; 
        probes=$(printf "%s\n" "$files" | grep -c '^docs/.*/probes/'); docs=$(printf "%s\n" "$files" | grep -c '^docs/'); bestcls="docs=$docs probes=$probes"; fi
    done
    echo "$s $c nonDocs=$bestn $bestcls vs=${best:0:10}"
  fi
  if [ "$c" = success ]; then GS+=("$s"); GT+=($(date -d "$t" +%s)); fi
done < $TMPDIR/crs/pushes-asc.txt
