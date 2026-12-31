set +e
P=$RUNNER_TEMP/r; mkdir -p $P
t() { l=$1; shift; "$@" >$P/$l.log 2>&1; r=$?; grep -E '^test .*(packed_branch|a_stale_file_says|only_what_changed|stale_files_say).* ok|^test result|\.\.\. FAILED|panicked at|^error|^warning' $P/$l.log | cut -c1-300; [ $r = 0 ] || grep -A12 'panicked at\|^error' $P/$l.log | cut -c1-1200 | head -90; return $r; }
C="cargo test --locked --no-fail-fast -p squeal-cli --test cli --"
S="crates/squeal-engine/src crates/squeal-cli/src"
echo OLD; git checkout -q HEAD^^ -- $S; t old $C a_packed_branch --include-ignored; o=$?; git checkout -q HEAD -- $S; git status --short | head -3
echo NEW; t new $C a_packed_branch a_stale_file_says --include-ignored; n=$?
t engine cargo test --locked --no-fail-fast -p squeal-engine --lib -- keying:: --include-ignored --test-threads=4; e=$?
t unit cargo test --locked --no-fail-fast -p squeal-cli --bins -- status_wait; u=$?
[ $n$e$u = 000 ] || { echo "RESULT old=$o new=$n engine=$e unit=$u"; exit 1; }
t cli $C status_wait:: --include-ignored --test-threads=4; w=$?
t asm cargo test --locked --no-fail-fast -p squeal-engine --test assembly -- git_ --include-ignored --test-threads=4; a=$?
cargo fmt --check; f=$?
cargo clippy --locked --workspace --all-targets -- -D warnings 2>&1 | tail -20; c=${PIPESTATUS[0]}
echo "RESULT old=$o new=$n engine=$e unit=$u cli=$w asm=$a fmt=$f clippy=$c"; [ $o != 0 ] && [ $w$a$f$c = 0000 ]
