set +e
one() { timeout 600 cargo test --locked -p squeal-cli --test cli -- status_wait::remote:: --include-ignored --nocapture --test-threads=1; }
one; n=$?
cargo fmt --check; f=$?
cargo clippy --locked -p squeal-cli --all-targets -- -D warnings; a=$?
git checkout -q 4eccfab74a -- crates/squeal-cli/src crates/squeal-daemon/src crates/squeal-engine/src crates/squeal-remote/src
echo OLD; one; r=$?
echo "RESULT new=$n fmt=$f clippy=$a old=$r"
[ $n$f$a = 000 ] && [ $r != 0 ]
