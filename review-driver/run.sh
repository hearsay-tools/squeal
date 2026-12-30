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
(cd "$TMPDIR/beta/rust"; export CARGO_TARGET_DIR="$TMPDIR/beta-target"; build "$BETA" previous)
build "$PIN" after
export GIT_AUTHOR_NAME=review GIT_AUTHOR_EMAIL=review@example.invalid GIT_COMMITTER_NAME=review GIT_COMMITTER_EMAIL=review@example.invalid GIT_AUTHOR_DATE='2026-03-01T10:00:00Z' GIT_COMMITTER_DATE='2026-03-01T10:00:00Z'
export HOME=$TMPDIR/isolated
mkdir "$HOME"
copy() (
  cd "$D/$1"
  export OUT=$D/$2 LABEL=$2
  mkdir -p "$OUT"
  if [[ $side == legacy ]]; then node "$TMPDIR/driver/legacy.mjs"; else "$TMPDIR/$side"; fi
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
fixture
stage two
git worktree add -qb alternate ../three "$baseid"
cd "$D/three"
echo alternate > alt; git add alt; git commit -qm third
stage three
export WORKHOME=$D
place() {
  local cache="$1 custom's location"
  if [[ $1 == machine-* ]]; then cache="$D/$cache"; fi
  export TREE=$("$TMPDIR/after" "$cache")
  rel=${TREE#"$D/"}
  echo "handling $1: $TREE"
}
for kind in container machine; do
  for client in after previous legacy; do
    place "$kind-$client"
    CUT=yes copy two "$rel"
    test -f "$D/$rel/killed"
    test -f "$D/$rel/git.first/squeal"
    grep -Fx "head $old" "$D/$rel/git.first/squeal"
    test -z "$(git -C "$D/$rel/root" for-each-ref)"
    test -z "$(git -C "$D/$rel/root" ls-files)"
    names "$rel"
    if git -C "$D/$rel/root" rev-parse --verify -q HEAD; then exit 1; fi
  done
done
git tag -fa moved -m third; git tag -d public
for client in after previous legacy; do
  for kind in container machine; do
    place "$kind-$client"
    side=$client
    copy three "$rel"
    compare three "$rel"
    names "$rel"
    if [[ $client == after ]]; then
      test ! -e "$D/$rel/git.first"
      test "$(wc -l < "$D/$rel/count")" = 4
    else
      test -f "$D/$rel/git.first/squeal"
      test "$(wc -l < "$D/$rel/count")" = 3
      side=after
      copy two "$rel"
      compare two "$rel"
      test ! -e "$D/$rel/git.first"
    fi
    echo "validated $kind-$client"
  done
done
