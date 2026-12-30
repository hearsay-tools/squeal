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
cd "$HOME"; last=${@: -1}; id=$(grep -o 'machine-w[0-9]' <<< "$last" | head -1); f=$(mktemp "$HOME/bytes/XXXXXX")
from=$(date +%s%3N)
tee >(wc -c > "$f") | /bin/sh -c "$last"; code=${PIPESTATUS[1]}
while [ ! -s "$f" ]; do sleep 0.01; done
echo "$id $from $(date +%s%3N) $(cat "$f")" >> "$HOME/calls"
exit $code
S
chmod +x git ssh
# Like a repository in use: many packs, whose objects are no deltas of each other's.
/usr/bin/git init -q --bare main.git
G="/usr/bin/git -C $H/main.git"
$G config gc.auto 0; $G config maintenance.auto false; $G config fetch.unpackLimit 1
/usr/bin/git -C "$src" config uploadpack.allowAnySHA1InWant true
for i in $(seq 30 -1 0); do
  $G fetch -q --no-tags "file://$src" "$(/usr/bin/git -C "$src" rev-parse "$HEAD_SHA~$((i * 650))"):refs/heads/main"
done
$G fetch -q --tags "file://$src"
$G count-objects -vH | grep -E "packs|size-pack" | tr '\n' ' '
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
  sleep 1; rm -rf bytes packs calls; mkdir bytes; : > packs
  echo "$mode pair $3 $1"
  t0=$(date +%s%3N)
  "$2" "$H" w1 w2 w3
  sleep 1
  sort -k2,2n calls | awk -v t0=$t0 '$4 > 1000000 && !($1 in s) {s[$1]=1; printf "  %s ready to send after %.1fs, unpacked %.1fs later\n", $1, ($2-t0)/1000, ($3-$2)/1000}'
  echo "  bytes $(cat bytes/* | awk '{s+=$1} END {print s}'), packs: $(sort packs | uniq -c | tr -s ' \n' ' ')"
}
for i in 1 2 3; do
  if [ $((i % 2)) = 1 ]; then run base "$base" $i; run head "$head" $i
  else run head "$head" $i; run base "$base" $i; fi
done | tee -a "$GITHUB_STEP_SUMMARY"
