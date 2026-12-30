#!/bin/bash
# cold|warm: three worktrees at three commits, base against head, paired.
set -euo pipefail
mode=$1 base=$2 head=$3 src=$4
H=$RUNNER_TEMP/bench; mkdir -p "$H"; cd "$H"
cat > git <<'S'
#!/bin/sh
case "$*" in
*"bundle create"*"^"*|*"bundle create"*--stdin*) echo small >> "$HOME/packs" ;;
*"bundle create"*) echo whole >> "$HOME/packs" ;;
esac
exec /usr/bin/git "$@"
S
cat > ssh <<'S'
#!/bin/bash
cd "$HOME"; f=$(mktemp "$HOME/bytes/XXXXXX")
tee >(wc -c > "$f") | /bin/sh -c "${@: -1}"
S
chmod +x git ssh
git clone -q --mirror "file://$src" main.git
G="/usr/bin/git -C $H/main.git"
$G config user.name t; $G config user.email t@example.com
$G worktree add -q --detach "$H/w0" "$HEAD_SHA~30"
for n in 1 2 3; do
  $G worktree add -q --detach "$H/w$n" "$HEAD_SHA~$((n * 7))"
  echo $n > w$n/new-$n; /usr/bin/git -C w$n add new-$n; /usr/bin/git -C w$n commit -qm $n
done
echo "history $($G rev-list --count $HEAD_SHA) commits, $($G tag | wc -l) tags; $(nproc) CPUs"
run() {
  rm -rf machine-w0 machine-w1 machine-w2 machine-w3 main.git/squeal bytes; mkdir bytes
  if [ $mode = warm ]; then "$2" "$H" w0 > /dev/null; fi
  sleep 1; rm -rf bytes packs; mkdir bytes; : > packs
  echo "$mode pair $3 $1"
  "$2" "$H" w1 w2 w3
  sleep 1
  echo "  bytes $(cat bytes/* | awk '{s+=$1} END {print s}'), packs: $(sort packs | uniq -c | tr -s ' \n' ' ')"
}
for i in 1 2 3; do
  if [ $((i % 2)) = 1 ]; then run base "$base" $i; run head "$head" $i
  else run head "$head" $i; run base "$base" $i; fi
done | tee -a "$GITHUB_STEP_SUMMARY"
