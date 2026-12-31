set +e
P=$RUNNER_TEMP/r; mkdir -p $P
D="cargo test --locked --no-fail-fast -p squeal-daemon --features squeal-daemon/dev-harness --lib --"
$D boundary:: consumers:: test_news:: --include-ignored --test-threads=4 >$P/n.log 2>&1; r=$?
grep -E '^test result|\.\.\. FAILED|panicked at|^error|^warning' $P/n.log | cut -c1-300
echo "count reread: $(grep -c '^test .*::reread::.* ok$' $P/n.log)"
if [ $r != 0 ]; then
 grep -A12 'panicked at' $P/n.log | cut -c1-600 | head -90
 F=$(grep -E '^test .*FAILED' $P/n.log | awk '{print $2}' | sort -u)
 for i in 1 2 3; do echo AGAIN $i; $D $F --exact --include-ignored --test-threads=1 2>&1 | grep -E '^test '; done
 echo BASE; git checkout -q d3bd53d16cc33ca0f1239de46e3c6c6548f22e3f -- crates
 $D $F --exact --include-ignored --test-threads=1 2>&1 | grep -E '^test '
fi
echo "RESULT boundary=$r"; exit $r
