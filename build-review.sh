set -eu
export SQUEAL_NODE="$(command -v node)"
head=bc573926b6ed9f919d123e4ac1f508ba20c05187
base=f55fffc6a4c902ba06f6fd4c99f21a4a2f1586ed
old=42c5c4bf2f27b14638229819ff1e3c0a6238b37d
stable=ace84ed8f3eb094a23aca0bf28fb20aa36366dfe
build(){
 dir="$TMPDIR/$1"; mkdir -p "$dir"; git archive "$2" plugins/claude-code/dist package.json | tar -C "$dir" -xf -
 git restore --source="$2" -- rust/Cargo.lock rust/crates package.json plugins/claude-code/dist
 if [[ $1 == compat ]]; then git restore --source="$old" -- package.json plugins/claude-code/dist;git archive "$old" plugins/claude-code/dist package.json | tar -C "$dir" -xf -; fi
 (cd rust; cargo build -q --locked -p squeal-cli); cp rust/target/debug/squeal "$dir"; echo "$1 $2"; "$dir/squeal" --version
}
if [[ $MODE == hold ]]; then bash first.sh; exit;fi
if [[ $MODE == repeat ]]; then source repeat.sh; exit;fi
if [[ $MODE == controls ]]; then bash -o pipefail controls.sh; exit;fi
build head "$head"
if [[ $MODE == mixed ]]; then
 mkdir "$TMPDIR/stable";git archive "$stable" plugins/claude-code/dist |tar -C "$TMPDIR/stable" -xf -
 build base "$base"; build old "$old"; build compat "$head"
elif [[ $MODE == pair* || $MODE == turn* || $MODE == first || $MODE == more* || $MODE == retry* || $MODE == renew || $MODE == last || $MODE == cause || $MODE == votes || $MODE == short || $MODE == default ]]; then build base "$base"
 mkdir "$TMPDIR/stable";git archive "$stable" plugins/claude-code/dist |tar -C "$TMPDIR/stable" -xf -
fi
