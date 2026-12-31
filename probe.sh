set +e
cargo test --locked --no-fail-fast -p squeal-ci --test ci -- select --include-ignored; b=$?
cargo clippy --locked -p squeal-ci --all-targets -- -D warnings; a=$?
echo "RESULT select $b clippy $a"
[ $a$b = 00 ]
