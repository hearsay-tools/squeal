p="$RUNNER_TEMP/review1394"
part=$1
base=8e530fd8385270c4a2a0f78a3236a0935d1b761c
head=38bfae1ebaf13c0c242b35dabac633ba1de52c25
bad=0
if [ "$part" = groups ]; then
  "$FLOOR_NODE" -v
  SQUEAL_NODE="$FLOOR_NODE" cargo test --locked -p squeal-engine --test assembly -- root_names:: --include-ignored --test-threads=1 || bad=1
  "$SQUEAL_NODE" -v
  cargo test --locked -p squeal-engine --test assembly -- root_names:: own_writes:: --include-ignored --test-threads=1 || bad=1
  exit "$bad"
fi
for side in base head; do
  echo "build $side ${!side}"
  if [ "$side" = base ]; then
    here="$RUNNER_TEMP/prev"
    mkdir "$here"
    git -C "$GITHUB_WORKSPACE" archive "$base" | tar xf - -C "$here"
    for path in node_modules dist; do ln -s "$GITHUB_WORKSPACE/$path" "$here/$path"; done
  else here="$GITHUB_WORKSPACE"; fi
  cd "$here/rust/crates/squeal-engine"
  if [ "$part" = regular ]; then
    cp "$p/regular.rs" tests/assembly/review1394.rs
    echo '#[path="assembly/review1394.rs"] mod review1394;' >> tests/assembly.rs
    echo 'impl WorktreeEngine {pub fn hash1394(&self,d:&str)->Option<&str> {self.listing.hash(&self.ledger,d)}}' >>src/assembly/mod.rs
    if [ "$side" = head ]; then
      echo 'impl WorktreeEngine {pub fn hidden1394(&self)->bool { self.listing.restless_due()!=u64::MAX }}' >>src/assembly/mod.rs
      sed -i '/self.hidden = true;/a\        eprintln!("HIDE1394 {now} {}", self.pause);' src/listing/restless.rs
      sed -i '/fn free(\&mut self, now: u64) {/a\        eprintln!("FREE1394 {now}");' src/listing/restless.rs
    else
      echo 'impl WorktreeEngine {pub fn hidden1394(&self)->bool { false }}' >>src/assembly/mod.rs
    fi
  elif [ "$side" = base ]; then
    cp "$GITHUB_WORKSPACE/rust/crates/squeal-engine/tests/assembly/busy_folder.rs" tests/assembly/
    echo '#[path="assembly/busy_folder.rs"] mod busy_folder;' >>tests/assembly.rs
  fi
  cargo test --locked --test assembly --no-run --message-format=json > "$TMPDIR/$side.json" || { jq -r '.message.rendered // empty' "$TMPDIR/$side.json"; exit 1; }
  exe=$(jq -r 'select(.executable != null and .target.name == "assembly") | .executable' "$TMPDIR/$side.json" | tail -1)
  cp "$exe" "$TMPDIR/$side"
done
case "$part" in
  regular) count=3; name=review1394::ordinary ;;
  busy) count=20; name=busy_folder::a_test_rests_no_longer_than_the_folder_moves ;;
esac
for i in $(seq 1 "$count"); do
  for side in base head; do
    echo "PAIR $part $i $side"
    if "$TMPDIR/$side" "$name" --exact --include-ignored --nocapture; then result=ok; else result=failed; bad=1; fi
    echo "RESULT $part $i $side $result"
  done
done
exit "$bad"
