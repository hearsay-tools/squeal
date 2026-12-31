set +e
P=$RUNNER_TEMP/r; mkdir -p $P
t() { l=$1; shift; "$@" >$P/$l.log 2>&1; r=$?; grep -E '^test .*(another_filesystem|outlives_pruning|under_old_key|in_the_middle|damaged_base).* ok|^test result|SKIPPED|\.\.\. FAILED|panicked at|^error|^warning' $P/$l.log | cut -c1-300; [ $r = 0 ] || grep -A12 'panicked at\|^error' $P/$l.log | cut -c1-1200 | head -90; return $r; }
C="cargo test --locked --no-fail-fast -p squeal-remote --test remote --"
cargo fmt --check; f=$?; stat -c '%n %d' /dev/shm /tmp
echo OLD; git checkout -q HEAD^^ -- crates/squeal-remote; t old $C second_history --include-ignored --nocapture; git checkout -q HEAD -- crates; git status --short | head -3
o=$(grep -cE 'second_history.*FAILED' $P/old.log)
echo NEW; t new $C first_copy cache_sh second_history --include-ignored --nocapture; n=$?
[ $n = 0 ] || { echo "RESULT old=$o new=$n fmt=$f"; exit 1; }
t all cargo test --locked --no-fail-fast -p squeal-remote -- --include-ignored --test-threads=4; a=$?
t store cargo test --locked -p squeal-store --test withdrawn; s=$?
cargo clippy --locked --workspace --all-targets -- -D warnings 2>&1 | tail -8; c=${PIPESTATUS[0]}
echo "RESULT old=$o new=$n fmt=$f all=$a store=$s clippy=$c"; [ $o != 0 ] && [ $f$a$s$c = 0000 ]
