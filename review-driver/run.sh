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
if [[ $CASE == refs || $CASE == damage || $CASE == replace || $CASE == extra ]]; then build "$BEFORE" before; fi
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
  export D=$TMPDIR/$side-data
  mkdir "$D"; cd "$D"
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
side=after
case "$CASE" in
replace)
for side in before after; do
  for variant in replace grafts; do (
    export D=$TMPDIR/$side-$variant
    mkdir "$D"; cd "$D"; git init -q -b trunk one; cd one
    echo base > project; git add project; git commit -qm common
    echo middle > project; git commit -qam middle
    echo tip > project; git commit -qam tip
    tip=$(git rev-parse HEAD)
    unset GIT_NO_REPLACE_OBJECTS
    if [[ $variant == replace ]]; then git replace --graft "$tip"; else echo "$tip" > .git/info/grafts; fi
    echo "$side $variant source"; git log --oneline HEAD; git for-each-ref
    copy one warm
    echo "$side $variant warm"; git -C "$D/warm/root" log --oneline HEAD || echo unreadable; git -C "$D/warm/root" for-each-ref
    if [[ $variant == replace ]]; then git replace -d "$tip"; else unlink .git/info/grafts; fi
    git tag new-name
    copy one fresh
    echo "$side $variant: after removal, tag-only; sends $(wc -l < "$D/fresh/count")"
    git log --oneline HEAD
    git -C "$D/fresh/root" log --oneline HEAD || echo unreadable
    git -C "$D/fresh/root" fsck --full || echo 'fsck failed'
  ); done
done
  ;;
extra)
# Prove a difference even when the local clone no longer holds the object.
for side in before after; do
  export D=$TMPDIR/$side-retired
  mkdir "$D"; cd "$D"; git init -q -b main one; cd one
  echo base > project; git add project; git commit -qm common
  git worktree add -qb release ../two
  blob=$(echo removed | git hash-object -w --stdin)
  tree=$(printf '100644 blob %s\tdraft\n' "$blob" | git mktree)
  old=$(git commit-tree "$tree" -p HEAD -m never-pushed)
  git tag -a -m archive retired "$old"
  copy one warm
  git tag -d retired
  git gc -q --prune=now
  cd "$D/two"; echo fresh > project; git commit -qam public
  copy two fresh
  compare two fresh
  for where in two fresh/root; do
    echo "$side $where retired object check:"
    git -C "$D/$where" for-each-ref
    if git -C "$D/$where" cat-file -e "$old"; then echo 'retired is present'; else echo 'retired absent'; fi
    if test -z "$(git -C "$D/$where" fsck --full)"; then echo 'no dangling objects: PASS'; else echo 'no dangling objects: FAIL'; git -C "$D/$where" fsck --full; fi
  done
done
# Verify what was already observable on reuse before the patch.
side=before
fixture
copy two warm
compare two warm
git -C "$D/warm/root" for-each-ref
git -C "$D/warm/root" reflog --all
git -C "$D/warm/root" cat-file -e "$blob" && echo 'pre-change, reused destination: blob present'
  ;;
damage)
for side in before after; do
  export D=$TMPDIR/$side-damage
  mkdir "$D"; cd "$D"; git init -q -b trunk one; cd one
  echo base > project; git add project; git commit -qm common
  ancestor=$(git rev-parse HEAD)
  echo middle > project; git commit -qam middle
  copy one warm
  file=$(echo "$D"/one/.git/squeal/remote-bundles/*.bundle)
  cp "$file" "$D/good"
  git clone --quiet --depth=1 --no-tags "file://$D/one" "$D/thin"
  git -C "$D/thin" bundle create "$D/incomplete" HEAD --tags
  git bundle list-heads "$D/incomplete"; git bundle list-heads "$file"
  git tag new-name
  # Same header, complete pack stream from a shallow source lacking an ancestor.
  mv "$D/incomplete" "$file"
  copy one short
  echo "$side: same header but incomplete history: sends $(wc -l < "$D/short/count")"
  if git -C "$D/short/root" cat-file -e "$ancestor"; then echo 'ancestor present'; else echo 'ancestor missing'; fi
  git -C "$D/short/root" log --all --oneline || echo 'history unreadable'
  git -C "$D/short/root" fsck --full || echo 'fsck failed'
  # A separate new commit, no exact cache hit, physically shortened base.
  echo next > project; git commit -qam next
  mkdir "$D/saved"; mv .git/squeal/remote-bundles/*.bundle "$D/saved/"
  head -c -19 "$D/good" > "$file"
  copy one damaged
  compare one damaged
  echo "$side: damaged pack sends $(wc -l < "$D/damaged/count")"
  # Fresh valid cache, truncate in transit before unbundle, not on disk.
  mv .git/squeal/remote-bundles/*.bundle "$D/remnant-$(basename "$file")" 2>/dev/null || { mkdir "$D/discard"; mv .git/squeal/remote-bundles/*.bundle "$D/discard/"; }
  cp "$D/good" "$file"
  if [[ $side == after ]]; then
    PART=yes copy one partial
    compare one partial
    echo "$side: partial pack sends $(wc -l < "$D/partial/count")"
  fi
done
  ;;
refs)
  side=before; checkrefs
  side=after; checkrefs
  diff -u "$TMPDIR/before-data/show" "$D/show"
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
  test "$(git -C "$D/retry/root" rev-parse HEAD)" = "$old"
  git -C "$D/retry/root" for-each-ref
  copy two retry
  compare two retry
  view "$D/retry/root"
  test "$(wc -l < "$D/retry/count")" = 3
  ;;
*) exit 2;;
esac
