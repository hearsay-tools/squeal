//! The shell wire contract is shared with the existing bootstrap. Only .git changes.
pub const INDEX_SCRIPT: &str = r##"set -eu
D=$(cd "$1" && pwd -P)
E=$D/git.index; A=$D/git.intent; P=$D/git.pack
trap 'rm -f "$E" "$A" "$P"' EXIT
: > "$E"; : > "$A"
while IFS= read -r l; do [ "$l" = . ] && break; printf '%s\n' "$l" >> "$E"; done
while IFS= read -r l; do [ "$l" = . ] && break; printf '%s\n' "$l" >> "$A"; done
cat > "$P"
cd "$1/root"
if [ -s "$P" ]; then git unpack-objects -q < "$P" || exit 3; fi
git hash-object -w --stdin < /dev/null > /dev/null
git read-tree --reset HEAD
if [ -s "$E" ]; then git update-index --index-info < "$E" || exit 3; fi
if [ -s "$A" ]; then GIT_LITERAL_PATHSPECS=1 git reset -q -N HEAD --pathspec-from-file="$A" || exit 3; fi
"##;
pub const INDEX_HASH: &str = r##"{ git ls-files -s -z; printf '.\0'; git diff --cached --no-renames --no-color --no-ext-diff --ignore-submodules=none --name-status -z; } | git hash-object --stdin"##;
pub const STATE: &str = r##"git symbolic-ref -q HEAD || true
echo .
git show-ref --head --tags || true
echo .
{ git ls-files -s -z; printf '.\0'; git diff --cached --no-renames --no-color --no-ext-diff --ignore-submodules=none --name-status -z; } | git hash-object --stdin"##;
pub const LOOK: &str = r##"command -v git >/dev/null 2>&1 || { printf 'squeal-missing git\n' >&2; exit 4; }
cd "$1/root" 2>/dev/null && [ -d .git ] || { echo missing; exit 0; }
"##;
/// The first of two steps (032-1216): only objects reach the repository. A
/// bundle needs refs to build on, so these are in a directory of their own
/// beside it, and no HEAD, reflog or ref of the repository ever names them.
pub const FIRST: &str = r##"set -eu
T=$1
mkdir -p "$T/root"
D=$(cd "$T" && pwd -P)
B=$D/git.bundle; F=$D/git.first
rm -rf "$F"
trap 'rm -f "$B"' EXIT
git init -q --bare "$F"
while IFS= read -r l; do [ "$l" = . ] && break; printf '%s\n' "$l" >> "$F/squeal"; done
cat > "$B"
cd "$T/root"
[ -d .git ] || git init -q
GIT_DIR=$F GIT_OBJECT_DIRECTORY=$D/root/.git/objects; export GIT_DIR GIT_OBJECT_DIRECTORY
git bundle unbundle "$B" > /dev/null || exit 3
{
  sed -n 's/^head \(.*\)$/update refs\/heads\/first \1/p' "$F/squeal"
  sed -n 's/^tag \([^ ]*\) \(.*\)$/update \2 \1/p' "$F/squeal"
} | git update-ref --stdin || exit 3
unset GIT_DIR GIT_OBJECT_DIRECTORY
"##;
/// With "first" as its second argument, the bundle builds on `FIRST`'s refs.
pub const SYNC: &str = r##"set -eu
T=$1
mkdir -p "$T/root"
D=$(cd "$T" && pwd -P)
B=$D/git.bundle; R=$D/git.refs; N=$D/git.tags; F=$D/git.first
trap 'rm -rf "$B" "$R" "$N" "$F"' EXIT
[ "${2-}" = first ] || rm -rf "$F"
: > "$R"
while IFS= read -r l; do [ "$l" = . ] && break; printf '%s\n' "$l" >> "$R"; done
cat > "$B"
cd "$T/root"
[ -d .git ] || git init -q
if [ -s "$B" ]; then
  if [ -d "$F" ]; then
    GIT_DIR=$F GIT_OBJECT_DIRECTORY=$D/root/.git/objects git bundle unbundle "$B" > /dev/null || exit 3
  else git bundle unbundle "$B" > /dev/null || exit 3; fi
fi
H=$(sed -n 's/^head //p' "$R"); S=$(sed -n 's/^ref //p' "$R")
sed -n 's/^tag [^ ]* //p' "$R" > "$N"
{
  git for-each-ref --format='%(refname)' refs/tags | grep -vxF -f "$N" | sed 's/^/delete /'
  sed -n 's/^tag \([^ ]*\) \(.*\)$/update \2 \1/p' "$R"
  if [ -n "$S" ]; then echo "update $S $H"; fi
} | git update-ref --stdin || exit 3
if [ -n "$S" ]; then git symbolic-ref HEAD "$S"; else git update-ref --no-deref HEAD "$H" || exit 3; fi
git read-tree --reset HEAD
"##;
