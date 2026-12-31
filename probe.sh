set +e
P=$RUNNER_TEMP/r; mkdir -p $P
cargo test --locked -p squeal-daemon --features squeal-daemon/dev-harness --lib --no-run >$P/build 2>&1; tail -3 $P/build
B=$PWD/$(sed -n 's/.*Executable.*(\(.*\))$/\1/p' $P/build); [ -x "$B" ] || exit 1
one() { cd crates/squeal-daemon; timeout 60 $1 retirement_saves_a_result_that_was_rolled_back --include-ignored --nocapture >$2/$3.out 2>&1 && grep -q "1 passed" $2/$3.out && echo ok || echo bad $3; }
export -f one
b=$(date +%s); seq 360 | xargs -P 8 -I{} bash -c "one $B $P {}" >$P/all; echo "seconds $(( $(date +%s)-b ))"
sort $P/all | sed 's/ .*//' | uniq -c
for x in $(sed -n 's/bad //p' $P/all | head -3); do echo BAD $x; grep -hE 'panicked|left|right' $P/$x.out | cut -c1-300; done
(cd crates/squeal-daemon && $B registration::faults --include-ignored --test-threads=4 | grep -E 'FAILED|test result'); t=${PIPESTATUS[0]}
cargo fmt --check; f=$?
cargo clippy --locked -p squeal-daemon --all-targets --features squeal-daemon/dev-harness -- -D warnings 2>&1 | tail -3; c=${PIPESTATUS[0]}
echo "RESULT bad=$(grep -c bad $P/all) fmt=$f clippy=$c"; [ "$(grep -c ok $P/all)$f$c" = 36000 ]
