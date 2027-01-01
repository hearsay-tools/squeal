p=$RUNNER_TEMP/review1394
cd crates/squeal-engine
echo 'impl Watch {pub fn lost1394(&mut self){ self.feed.report_loss(super::Loss::Dropped); }}' >> ../squeal-watch/src/native.rs
cat >>src/assembly/mod.rs <<'RUST'
impl WorktreeEngine {
 pub fn hidden1394(&self)->bool { self.listing.restless_due()!=u64::MAX }
 pub fn lost1394(&mut self) { self.watch.lost1394() }
}
RUST
echo '#[path="assembly/review1394.rs"] mod review1394;' >> tests/assembly.rs
cp "$p/scene.rs" tests/assembly/review1394.rs
sed -i '/self.hidden = true;/a\        eprintln!("HIDE1394 {now} {}", self.pause);' src/listing/restless.rs
sed -i '/fn free(\&mut self, now: u64) {/a\        eprintln!("FREE1394 {now}");' src/listing/restless.rs
sed -i '/let shown = read.clone().filter/a\        let shown = if !free \&\& std::env::var_os("FAULT1394").is_some() {self.0[\&dir].seen.clone()} else {shown};' src/listing/restless.rs
run() { cargo test --locked --test assembly -- "$1" --nocapture --test-threads=1; }
run review1394::py 2>&1 | tee "$TMPDIR/clean" || bad=1
if FAULT1394=1 run review1394::reader 2>&1 | tee "$TMPDIR/fault"; then echo 'FAULT SURVIVED'; exit 1; fi
grep 'HIDDEN KEY\|WRONG\|OLD KEY' "$TMPDIR/fault"
exit "${bad:-0}"
