#!/usr/bin/env bash
# rounds.sh <set> <rounds> [load]: each test before and after in turn. Counts reds, hides none.
set +e
set=$1 rounds=$2 load=$3 out=$GITHUB_WORKSPACE/out; mkdir -p "$out"
hand='store journal::handover::an_unprovable_committed_result_stays_owed_and_runs_once'
grow='daemon service::faults::hooks_test::driver::boundary::live::growth::the_old_result_of_a_file_that_grew_is_not_told'
again='daemon service::faults::hooks_test::driver::boundary::live::busy::again::a_fix_that_lands_after_the_hook_of_its_edit_is_confirmed'
flaky='daemon service::faults::hooks_test::driver::boundary::live::busy::again::a_second_look_that_passes_is_told_as_flaky'
moves='daemon registration::faults::moves::the_report_of_a_commit_comes_with_the_same_call'
second='store registration::second::a_second_run_does_not_wait_for_the_files_that_changed_before_the_start'
p='cli status_at::live::provenance'
case $set in
  small) tests=("$hand" "$grow" "$again" "$flaky" "$moves") ;;
  gitonly) tests=("$hand" "$grow") ;;
  second) tests=("$second") ;;
  provenance) tests=("$p::rejected_pass_cannot_cross_commits" "$p::a_run_that_ends_during_the_stop_keeps_its_proof" "$p::a_run_that_ends_after_the_stop_has_died_keeps_its_proof") ;;
  refused) tests=("cli daemon::after_crash::refused") ;;
esac
pids=()
[[ $load == cpu ]] && for _ in 1 2 3 4 5 6; do (while :; do :; done) & pids+=($!); done
: > "$out/results.txt"
for ((n = 1; n <= rounds; n++)); do
  order=(before after); ((n % 2)) || order=(after before)
  for t in "${tests[@]}"; do
    read -r bin name <<<"$t"
    crate=daemon; [[ $bin == cli ]] && crate=cli
    for v in "${order[@]}"; do
      log=$out/${name##*::}-$v-$n.log
      exact=(--exact); [[ $set == refused ]] && exact=()
      began=$SECONDS
      # The tests start their daemons in a runtime folder of their own.
      (cd "$GITHUB_WORKSPACE/$v/rust/crates/squeal-$crate" && SQUEAL_BIN=$GITHUB_WORKSPACE/$v/rust/target/debug/squeal "$GITHUB_WORKSPACE/$v/bin/$bin" "$name" "${exact[@]}" --include-ignored --test-threads=1 --show-output) >"$log" 2>&1
      code=$?
      ran=$(sed -n 's/^running \([0-9]*\) test.*/\1/p' "$log")
      [[ $ran == 0 ]] && continue
      echo "$v ${name##*::} $([[ $code == 0 ]] && echo ok || echo RED)" >> "$out/results.txt"
      echo "ROUND $v $n ${name##*::} exit=$code $((SECONDS - began))s"
      [[ $code == 0 ]] || grep -aE -A3 'panicked|the engine ended' "$log" | cut -c1-400
      grep -aE 'try [0-9] of|did not confirm|silent start' "$log"
    done
  done
done
kill "${pids[@]}" 2>/dev/null
echo "TOTAL $set load=${load:-none}"; sort "$out/results.txt" | uniq -c
exit 0
