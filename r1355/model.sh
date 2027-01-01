set -euo pipefail
cd rust
rustup toolchain install
export RUSTUP_TOOLCHAIN=$(rustup show active-toolchain | cut -d' ' -f1)
cd "$TMPDIR"
for k in old new; do
  sha=$BASE; if [ "$k" = new ];then sha=$HEAD; fi
  mkdir "$k"; git -C "$GITHUB_WORKSPACE" archive "$sha:rust/crates/squeal-json/src" | tar x -C "$k"
done
compile(){
 for k in old new; do rustc --edition 2024 -O --crate-name "$k" --crate-type rlib "$k/lib.rs"; done
 rustc --edition 2024 -O --extern old=libold.rlib --extern new=libnew.rlib "$GITHUB_WORKSPACE/r1355/model.rs" "$@" -o model
}
compile
cp model good
./good
echo 'impl Object {pub fn remove_start(&mut self){ self.entries.remove(0); }}' >> old/object.rs
echo 'impl Object {pub fn remove_start(&mut self){let Entries::Many(m)=&mut self.entries else {panic!()};m.0.remove(0);}}' >> new/object.rs
compile --cfg removal
if ./model 2>fault; then exit 1;fi
cat fault; grep -q 'lookup k1' fault
./good timing
