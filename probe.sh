set +e
one() { timeout 600 cargo test --locked -p squeal-cli --test cli -- status_wait::remote::each_wait --include-ignored --nocapture --test-threads=1; }
n=0; for i in 1 2 3 4 5; do one | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || n=1; done
cargo fmt --check; f=$?
cargo clippy --locked -p squeal-cli --all-targets -- -D warnings; a=$?
git checkout -q 4eccfab74a -- crates/squeal-cli/src crates/squeal-daemon/src crates/squeal-engine/src crates/squeal-remote/src
echo OLD; one | cut -c1-900; r=${PIPESTATUS[0]}
echo OLD WITHOUT THE COUNT; sed -i '/reason.contains(why)/d; s/assert_eq!(runs(), told, "wait.*/told = runs();/' crates/squeal-cli/tests/status_wait/remote.rs; one | cut -c1-900; q=${PIPESTATUS[0]}
echo "RESULT new=$n fmt=$f clippy=$a old=$r old2=$q"
[ $n$f$a = 000 ] && [ $r != 0 ] && [ $q != 0 ]
