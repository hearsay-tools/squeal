set +e
P=$RUNNER_TEMP/r; mkdir -p $P
t() { l=$1; shift; "$@" >$P/$l.log 2>&1; r=$?; grep -E '^test result|\.\.\. FAILED|panicked at|^error' $P/$l.log | cut -c1-300; [ $r = 0 ] || grep -A12 'panicked at' $P/$l.log | cut -c1-900 | head -60; return $r; }
if [ "$1" = cli ]; then
  python3 -m pip install -q --break-system-packages pytest || python3 -m pip install -q pytest; python3 -c 'import pytest;print("pytest",pytest.__version__)'
  t cli cargo test --locked --no-fail-fast -p squeal-cli --test cli -- status_wait:: daemon::remote daemon::node_moved --include-ignored --test-threads=4; w=$?
  git fetch -q origin probe/1021-old66; git checkout -q ce79f9652a69bbcfc2234b6697b4a22fbddbe453 -- crates/squeal-cli/src crates/squeal-daemon/src crates/squeal-engine/src crates/squeal-store/src
  echo OLD; t old cargo test --locked -p squeal-cli --test cli -- a_stale_file_says_which_input_changed --include-ignored; o=$?
  echo "RESULT cli=$w old=$o"; [ $w = 0 ] && [ $o != 0 ]
else
  cargo fmt --check; f=$?
  cargo clippy --locked --workspace --all-targets -- -D warnings; c=$?
  t daemon cargo test --locked --no-fail-fast -p squeal-daemon --features squeal-daemon/dev-harness --lib -- registration:: ledger:: journal:: --include-ignored --test-threads=4; d=$?
  t engine cargo test --locked --no-fail-fast -p squeal-engine --test assembly -- git_ nowhere:: --include-ignored --test-threads=2; e=$?
  echo "RESULT fmt=$f clippy=$c daemon=$d engine=$e"; [ $f$c$d$e = 0000 ]
fi
