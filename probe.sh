set +e
P=$RUNNER_TEMP/r; mkdir -p $P
t() { l=$1; shift; "$@" >$P/$l.log 2>&1; r=$?; grep -E '^test .*products::.* ok|^test result|\.\.\. FAILED|panicked at|^error|^warning: unused' $P/$l.log | cut -c1-300; [ $r = 0 ] || grep -A8 'panicked at' $P/$l.log | cut -c1-900 | head -70; return $r; }
F=crates/squeal-engine/src/assembly/remote/proof.rs
t first cargo test --locked --no-fail-fast -p squeal-engine --test assembly -- products:: --include-ignored || exit 1
t new cargo test --locked --no-fail-fast -p squeal-engine --test assembly -- remote:: --include-ignored --test-threads=4; n=$?
echo MUTANT; cp $F $P/keep; sed -i 's/!(own.contains(p) \&\& \(.*\))$/!(\1)/; s/^\( *\)let own = &row.fresh;/\1let _ = \&row.fresh;/' $F; git diff --stat; t mutant cargo test --locked --no-fail-fast -p squeal-engine --test assembly -- products:: --include-ignored; m=$?
echo OLD; git show HEAD^^:rust/$F >$F; for f in mod proof; do git show HEAD^^:rust/crates/squeal-remote/src/lane/$f.rs >crates/squeal-remote/src/lane/$f.rs; done
t old cargo test --locked --no-fail-fast -p squeal-engine --test assembly -- products:: --include-ignored; o=$?
git checkout -q HEAD -- crates
t remote cargo test --locked --no-fail-fast -p squeal-remote -- --test-threads=4; r=$?
cargo fmt --check; f=$?
cargo clippy --locked --workspace --all-targets -- -D warnings 2>&1 | tail -20; c=${PIPESTATUS[0]}
echo "RESULT new=$n mutant=$m old=$o remote=$r fmt=$f clippy=$c"; [ $n$r$f$c = 0000 ] && [ $m != 0 ] && [ $o != 0 ]
