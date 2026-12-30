set -eu
cd rust/crates/squeal-daemon
# A separate test crate root with the hunt's cfg(test) wiring. No source edits.
cp src/lib.rs src/review_test.rs
cat >> src/review_test.rs <<'RUST'
#[cfg(test)] #[path="../tests/hunt/mod.rs"] mod hunt;
#[cfg(test)] #[allow(dead_code)] #[path="../tests/common/engine/mod.rs"] mod hunt_engine;
RUST
printf '\n[lib]\npath = "src/review_test.rs"\n' >> Cargo.toml
