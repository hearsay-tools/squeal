#!/usr/bin/env bash
# rounds.sh <rounds> <load> : both versions in turn, the whole `startup` binary. Counts reds, hides none.
set +e
rounds=$1 load=$2 out=$GITHUB_WORKSPACE/out; mkdir -p "$out"
pids=()
if [[ $load == cpu* || $load == both* ]]; then for _ in 1 2 3 4; do (while :; do :; done) & pids+=($!); done; fi
if [[ $load == *disk* || $load == both* ]]; then
  (while :; do dd if=/dev/zero of=/tmp/diag-load bs=1M count=512 conv=fsync 2>/dev/null; done) & pids+=($!)
fi
threads=(); [[ $load == *8 ]] && threads=(--test-threads=8)
declare -A red=([before]=0 [after]=0) ran=([before]=0 [after]=0)
for ((n = 1; n <= rounds; n++)); do
  order=(before after); ((n % 2)) || order=(after before)
  for v in "${order[@]}"; do
    [[ $load == cold* ]] && { sync; echo 3 | sudo tee /proc/sys/vm/drop_caches >/dev/null; }
    log=$out/$load-$v-$n.log
    (cd "$GITHUB_WORKSPACE/$v/rust/crates/squeal-cli" && timeout 300 ../../../startup-test --show-output "${threads[@]}") >"$log" 2>&1
    code=$?
    ran[$v]=$((ran[$v] + 1))
    ((code == 0)) || red[$v]=$((red[$v] + 1))
    grep -q "no worktree Node" "$log" && echo "VOID $load $v $n: Squeal has no Node"
    echo "ROUND $load $v $n exit=$code $(grep -E '^test .*FAILED' "$log" | awk '{print $2}' | tr '\n' ' ')"
  done
done
kill "${pids[@]}" 2>/dev/null
for v in before after; do echo "TOTAL $load $v red=${red[$v]} ran=${ran[$v]}"; done | tee "$out/total-$load.txt"
exit 0
