set -euo pipefail
export TMPDIR=$RUNNER_TEMP
cd rust
rustup toolchain install
bad=0
for who in head base; do
 if [[ $who == base ]]; then git checkout --detach "$BASESHA"; fi
 git rev-parse HEAD
 dir=crates/squeal-daemon/src/inventory
 cp "$TMPDIR/probe.rs" "$dir/tests/mirror/probe.rs"
 echo 'mod probe;' >> "$dir/tests/mirror.rs"
 cat >> crates/squeal-engine/src/keying/index.rs <<'RUST'
impl ClosureList {pub fn probe(v:Vec<PathId>)->Self{Self(v.into_iter().map(ClosurePath::File).collect::<Vec<_>>().into())}}
RUST
 if [[ $who == head ]]; then
   echo 'impl Walks {pub(super) fn probe(&self)->(usize,usize,usize){(self.stored.len(),self.others.len(),self.others.values().map(Vec::len).sum())}}' >> "$dir/mirror.rs"
   sed -i 's/COUNTS/m.walks.probe()/;s/COUNT_START/super::super::super::walks::READ.set(0);super::super::super::lists::READ.set(0);/;s/COUNT_END/if super::super::super::walks::READ.get()+super::super::super::lists::READ.get()!=0{println!("NONZERO READ");}/' "$dir/tests/mirror/probe.rs"
   sed -i 's/COLD_RESET/let (mut m,s)=mirror::swap(Default::default()); m.walks=Default::default();mirror::swap((m,s));super::super::super::rows::COLD.set(true);/' "$dir/tests/mirror/probe.rs"
   sed -i 's/=> self.lists.keeps(file, by, \&walk.key)?,/=> if COLD.get(){self.lists.of_a_peer(file)?}else{self.lists.keeps(file, by, \&walk.key)?},/' "$dir/rows.rs"
   echo 'thread_local!{pub(super) static COLD:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}' >> "$dir/rows.rs"
   sed -i '/self.others.entry(place).or_default().push(graph);/a\            if !super::rows::COLD.get() && std::env::var_os("PLANT").is_some(){self.stored.insert(place,graph);}' "$dir/mirror.rs"
 else
   sed -i 's/COLD_RESET/;/;s/COUNTS/"no cache"/;s/COUNT_START//;s/COUNT_END//' "$dir/tests/mirror/probe.rs"
 fi
 cargo test --locked --release -p squeal-daemon --features daemon-allocator --lib review1268 --no-run
 for case in edges random empty variants cost; do
   echo "REVIEW $who $case"
   cargo test --locked --release -p squeal-daemon --features daemon-allocator --lib review1268_$case -- --nocapture || bad=1
 done
 if [[ $who == head ]]; then
    if PLANT=1 cargo test --locked --release -p squeal-daemon --features daemon-allocator --lib review1268_random -- --nocapture > "$TMPDIR/fault" 2>&1; then echo 'plant missed';bad=1;fi
    grep -E 'DIFFERENCE|PLANTED DETECTED' "$TMPDIR/fault" || bad=1
 fi
 git restore --source=HEAD -- "$dir/tests/mirror.rs" "$dir/rows.rs" "$dir/mirror.rs" crates/squeal-engine/src/keying/index.rs
done
exit "$bad"
