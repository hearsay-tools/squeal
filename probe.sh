set +e
P=$RUNNER_TEMP/r; mkdir -p $P
if [ "$1" = cli ]; then
  one() { timeout 600 cargo test --locked -p squeal-cli --test cli -- status_wait::remote:: --include-ignored --nocapture --test-threads=1; }
  one; n=$?
  cargo test --locked --no-fail-fast -p squeal-cli --test cli -- status_wait:: --include-ignored --test-threads=4 >$P/w.log 2>&1; w=$?
  tail -n 60 $P/w.log
  git checkout -q 4eccfab74a -- crates/squeal-cli/src crates/squeal-daemon/src crates/squeal-engine/src crates/squeal-remote/src
  echo OLD; sed -i "/reason.contains(why)/d" crates/squeal-cli/tests/status_wait/remote.rs; one; r=$?
  echo "RESULT new=$n wait=$w old=$r"
  [ $n$w = 00 ] && [ $r != 0 ]
else
  cargo fmt --check; f=$?
  cargo clippy --locked --workspace --all-targets -- -D warnings; a=$?
  cargo test --locked --no-fail-fast -p squeal-engine --test assembly -- git_ remote:: --include-ignored --test-threads=2 >$P/e.log 2>&1; e=$?
  cargo test --locked --no-fail-fast -p squeal-daemon --features squeal-daemon/dev-harness --lib -- registration:: --include-ignored --test-threads=4 >$P/d.log 2>&1; d=$?
  tail -n 40 $P/e.log; tail -n 60 $P/d.log
  echo "RESULT fmt=$f clippy=$a engine=$e daemon=$d"
  [ $f$a$e$d = 0000 ]
fi
