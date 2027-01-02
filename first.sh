set -eu
cat first.rs >> rust/crates/squeal-daemon/tests/service/idle/admission/line.rs
cd rust
sed -i '/pub fn publish(\&self, o: Observation) {/a\        static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| std::thread::sleep(std::time::Duration::from_secs(std::env::var("REVIEW_HOLD").unwrap().parse().unwrap())));' crates/squeal-daemon/src/registration/handle/mailbox.rs
for d in 8 5 10; do
 REVIEW_HOLD=$d cargo test --locked -p squeal-daemon --features dev-harness --lib review_end_while_no_observation -- --nocapture
done
