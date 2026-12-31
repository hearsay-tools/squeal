set +e
one() { timeout 900 cargo test --locked -p squeal-cli --test cli -- status_wait::remote::waits status_wait::remote::each --include-ignored --nocapture --test-threads=1 2>&1 | cut -c1-900; return ${PIPESTATUS[0]}; }
one; n=$?
if [ $n = 0 ]; then for i in 1 2 3; do one >$RUNNER_TEMP/n.log || { n=1; cat $RUNNER_TEMP/n.log; }; done; fi
cargo fmt --check; f=$?
git checkout -q 5ef72c8909 -- crates/squeal-cli/src crates/squeal-daemon/src crates/squeal-engine/src crates/squeal-remote/src
echo OLD; one; r=$?
echo "RESULT new=$n fmt=$f old=$r"
[ $n$f = 00 ] && [ $r != 0 ]
