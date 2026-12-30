set -euo pipefail
export GIT=$(command -v git)
chmod +x "$TMPDIR/driver/transport"
build() {
  git checkout --detach "$1"
  test "$(git rev-parse HEAD)" = "$1" && test -z "$(git status --porcelain)" || exit 1
  git rev-parse HEAD
  cargo build --locked -p squeal-remote
  cp Cargo.lock "$TMPDIR/driver/Cargo.lock"
  cat > "$TMPDIR/driver/Cargo.toml" <<EOF
[package]
name="copycheck"
version="0.0.0"
edition="2024"
[[bin]]
name="copycheck"
path="copy.rs"
[dependencies]
squeal-remote={path="$PWD/crates/squeal-remote"}
squeal-worktree={path="$PWD/crates/squeal-worktree"}
EOF
  cargo build --offline --manifest-path "$TMPDIR/driver/Cargo.toml"
  cp "$CARGO_TARGET_DIR/debug/copycheck" "$TMPDIR/$2"
  test -z "$(git status --porcelain)"
}
if [[ $CASE == refs ]]; then build "$BEFORE" before; fi
build "$PIN" after
export GIT_AUTHOR_NAME=review GIT_AUTHOR_EMAIL=review@example.invalid GIT_COMMITTER_NAME=review GIT_COMMITTER_EMAIL=review@example.invalid GIT_AUTHOR_DATE='2026-03-01T10:00:00Z' GIT_COMMITTER_DATE='2026-03-01T10:00:00Z'
export HOME=$TMPDIR/isolated
mkdir "$HOME"
copy() (
  cd "$D/$1"
  export OUT=$D/$2 LABEL=$2
  mkdir -p "$OUT"
  "$TMPDIR/$side"
  cat "$OUT"/refs[0-9]
)
view() (
  cd "$1"
  for cmd in 'for-each-ref' 'log --all' 'describe' 'branch -a' 'tag' 'stash list' 'rev-list --all'; do
    echo "git $cmd"; git $cmd
  done
)
compare() (
  local there=$D/$2/root
  for cmd in 'rev-parse HEAD' 'symbolic-ref HEAD' 'ls-tree -r HEAD' 'show-ref --head --tags' 'ls-files --stage' 'diff --cached --binary' 'diff --cached --ita-visible-in-index --binary'; do
    git -C "$D/$1" $cmd > "$D/$2/want"
    git -C "$there" $cmd > "$D/$2/got"
    diff -u "$D/$2/want" "$D/$2/got"
  done
  git -C "$there" ls-files -s
  git -C "$there" ls-files --debug intent
  git -C "$there" fsck --full
  echo "matched $1 -> $2"
)
stage() (
  cd "$D/$1"
  echo "$1" > staged; chmod +x staged; ln -s staged alias; git add staged alias
  git update-index --add --cacheinfo "160000,$baseid,gitlink"
  echo later > intent; git add -N intent
)
fixture() {
  export D="$TMPDIR/custom destination/$side-data"
  mkdir -p "$D"; cd "$D"
  git init -q -b private one; cd one
  mkdir include omit; echo keep > include/f; echo omit > omit/f; git add .; git commit -qm common
  baseid=$(git rev-parse HEAD); git tag -a public -m public
  git worktree add -qb release ../two
  echo original > draft; git add draft; git commit -qm unpublished
  old=$(git rev-parse HEAD); blob=$(git rev-parse HEAD:draft)
  git tag -a moved -m moved; git tag vanished
  copy one warm
  cache=$D/one/.git/squeal/remote-bundles
  cd "$D/two"
  echo different > release; git add release; git commit -qm second
  git tag -f -a moved -m changed; git tag -d vanished
}
checkrefs() {
  fixture
  stage two
  view "$D/two" | tee "$D/local"
  copy two fresh
  compare two fresh
  rt=$D/fresh/root
  view "$rt" | tee "$D/show"
  git -C "$rt" fsck --full --no-reflogs --unreachable
  git -C "$rt" reflog show --all
  git -C "$rt" rev-list --all --reflog
  for id in "$old" "$blob"; do
    if git -C "$rt" cat-file -e "$id"; then echo "$side private object present: $id"; else echo "$side private object absent: $id"; fi
  done
  if git -C "$rt" log --reflog --format=%s | grep -Fx unpublished; then echo "$side: unexpected commit visible through reflog"; fi
  echo "$side: previous HEAD"; git -C "$rt" rev-parse --verify -q 'HEAD@{1}' || echo absent
}
names() (
  cd "$D/$1/root"
  echo "names $1"
  git for-each-ref
  git reflog --all
  git log -g HEAD --format=%s 2>/dev/null || true
  git rev-list --all --reflog | tee "$D/$1/walk"
  if grep -Fqx "$old" "$D/$1/walk"; then echo 'previous commit still named'; exit 1; fi
  if git rev-parse --verify -q 'HEAD@{1}'; then echo 'unexpected previous checkout'; exit 1; fi
  if [[ -d ../git.first ]]; then echo 'scratch repository remains'; else echo 'no scratch repository'; fi
)
side=after
case "$CASE" in
refs)
  side=before; checkrefs
  side=after; checkrefs
  names fresh
  test ! -e "$D/fresh/git.first"
  diff -u "$TMPDIR/custom destination/before-data/show" "$D/show"
  test "$(wc -l < "$D/fresh/count")" = 2
  ;;
race)
  fixture
  cd "$D/one"; echo edited > draft; git add draft; git commit -qm amended --amend
  git rebase release
  git sparse-checkout init --cone; git sparse-checkout set include
  stage one; stage two
  RACE=yes copy one a & p=$!
  RACE=yes copy two b & q=$!
  for i in {1..300}; do [[ -f $D/a/ready && -f $D/b/ready ]] && break; sleep .1; done
  test -f "$D/a/ready" && test -f "$D/b/ready" || exit 1
  ls -li "$cache"/*.whole.bundle "$TMPDIR"/squeal-git-bundle-*/full.bundle
  for f in "$cache"/*.whole.bundle; do mv "$f" "$D/pruned"; echo replacement > "$f"; done
  unlink "$D/pruned"; touch "$D/release"
  wait "$p"; wait "$q"
  compare one a; compare two b
  for i in a b; do test "$(wc -l < "$D/$i/count")" = 2; grep -Fx "head $old" "$D/$i/refs1"; done
  ;;
cut)
  fixture
  stage two
  CUT=yes copy two retry
  test -f "$D/retry/killed"
  names retry
  if git -C "$D/retry/root" rev-parse --verify -q HEAD; then exit 1; fi
  git -C "$D/retry/root" for-each-ref
  copy two retry
  compare two retry
  view "$D/retry/root"
  names retry
  test ! -e "$D/retry/git.first"
  test "$(wc -l < "$D/retry/count")" = 4
  ;;
*) exit 2;;
esac
