set +e
P=$RUNNER_TEMP/r; mkdir -p $P
t() { l=$1; shift; "$@" >$P/$l.log 2>&1; r=$?; grep -E '^test .*(another_filesystem|does_not_finish).* ok|^test result|SKIPPED|\.\.\. FAILED|panicked at|^error|^warning' $P/$l.log | cut -c1-300; [ $r = 0 ] || grep -A12 'panicked at\|^error' $P/$l.log | cut -c1-1200 | head -90; return $r; }
C="cargo test --locked --no-fail-fast -p squeal-remote --test remote --"
cargo fmt --check; f=$?; stat -c '%n %d' /dev/shm /tmp
echo OLD; git checkout -q HEAD^^ -- crates/squeal-remote/src; t old $C staged_content a_pack_of_staged --include-ignored --nocapture; git checkout -q HEAD -- crates; git status --short | head -3
o=$(grep -cE 'another_filesystem.*FAILED' $P/old.log)
echo NEW; t new $C staged_content a_pack_of_staged --include-ignored --nocapture; n=$?
[ $n = 0 ] || { echo "RESULT old=$o new=$n fmt=$f"; exit 1; }
t all cargo test --locked --no-fail-fast -p squeal-remote -- --include-ignored --test-threads=4; a=$?
cargo clippy --locked --workspace --all-targets -- -D warnings 2>&1 | tail -8; c=${PIPESTATUS[0]}
echo "RESULT old=$o new=$n fmt=$f all=$a clippy=$c"; [ $o != 0 ] && [ $f$a$c = 000 ]
