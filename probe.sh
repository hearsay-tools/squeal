set +e
P=$RUNNER_TEMP/r; mkdir -p $P
if [ "$1" = new ]; then
  one() { timeout 900 cargo test --locked -p squeal-cli --test cli -- status_wait::remote:: --include-ignored --nocapture --test-threads=1 | cut -c1-900; return ${PIPESTATUS[0]}; }
  one; n=$?
  for i in 1 2 3; do one >$P/n.log || { n=1; cat $P/n.log; }; done
  cargo test --locked -p squeal-text; x=$?
  git checkout -q 5ef72c8909 -- crates/squeal-cli/src crates/squeal-daemon/src crates/squeal-engine/src crates/squeal-remote/src
  echo OLD; one; r=$?
  echo "RESULT new=$n text=$x old=$r"
  [ $n$x = 00 ] && [ $r != 0 ]
else
  cargo fmt --check; f=$?
  cargo clippy --locked --workspace --all-targets -- -D warnings; a=$?
  cargo test --locked --no-fail-fast -p squeal-cli --test cli -- status_wait:: --include-ignored --test-threads=4 >$P/w.log 2>&1; w=$?
  cargo test --locked --no-fail-fast -p squeal-daemon --features squeal-daemon/dev-harness --lib -- registration:: --include-ignored --test-threads=4 >$P/d.log 2>&1; d=$?
  cargo test --locked --no-fail-fast -p squeal-remote -- lane pool summary --include-ignored >$P/r.log 2>&1; r=$?
  grep -E 'test result|FAILED|panicked' $P/*.log; [ $w$d$r = 000 ] || tail -n 60 $P/*.log
  echo "RESULT fmt=$f clippy=$a wait=$w daemon=$d remote=$r"
  [ $f$a$w$d$r = 00000 ]
fi
