set -euo pipefail
cd rust && rustup toolchain install && cd ..
O=$TMPDIR/compare-job
mkdir "$O"
trap 'tail -80 "$O/compare.log" || :; tail -50 "$O/faults.log" || :' ERR
sh bench/independent/cmp/run.sh "$B" "$H" "$O"
trap - ERR
result=0
"$O/compare" --ignored --nocapture distribution_review || result=1
"$O/compare" --ignored --nocapture review_shapes || result=1
C1313_SEEDS=18131..18341 "$O/compare" --ignored --nocapture old_and_new || result=1
C1313_SEEDS=872..879 C1313_SAME=1 "$O/compare" --ignored --nocapture old_and_new || result=1
for i in {1..8}; do
  t=old_and_new; if [ "$i" -gt 6 ]; then t=review_shapes; fi
  echo "FAULT $i"
  if C1313_SEEDS=18131..18176 C1313_FAULT=$i "$O/faults" --ignored --nocapture "$t" > "$O/f$i" 2>&1; then
    cat "$O/f$i"; result=1
  else
    tail -40 "$O/f$i" | cut -c1-240
    grep -q '^OLD$' "$O/f$i" || result=1
  fi
done
exit "$result"
