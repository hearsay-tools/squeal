set +e
P=$RUNNER_TEMP/r; mkdir -p $P
cargo test --locked --no-fail-fast -p squeal-ci -- --include-ignored >$P/ci.log 2>&1; c=$?
grep -E '^test result|FAILED|panicked|^error' $P/ci.log | head -40; [ $c = 0 ] || tail -60 $P/ci.log
cargo clippy --locked --workspace --all-targets -- -D warnings; a=$?
cargo fmt --check; f=$?
cargo test --locked --no-fail-fast -p squeal-cli --test cli -- transfer:: ci:: imported --include-ignored --test-threads=4 >$P/cli.log 2>&1; l=$?
tail -30 $P/cli.log
cargo test --locked --no-fail-fast -p squeal-daemon --features squeal-daemon/dev-harness --lib -- imported shared --include-ignored --test-threads=4 >$P/d.log 2>&1; d=$?
tail -30 $P/d.log
git checkout -q 0d58b34b43 -- crates/squeal-ci/src/transfer crates/squeal-ci/src/record/raw/observe.rs
echo OLD; cargo test --locked --no-fail-fast -p squeal-ci -- git_looks a_look_into_git | grep -E '^test |panicked|left|right'; r=${PIPESTATUS[0]}
echo "RESULT ci=$c clippy=$a fmt=$f cli=$l daemon=$d old=$r"
[ $c$a$f$l$d = 00000 ] && [ $r != 0 ]
