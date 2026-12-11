#!/usr/bin/env bash
# Throwaway (restart-profile-0.1.800 probe): what the start's `trackUntracked` asks git about, timed alone.
# The paths: every path a stored closure names (test_files.closure_paths in the steady 0.1.800 (a) store) that git
# does not track and that is no listing path. Then 3 times each: one `git check-ignore --stdin` over them, and
# 0.1.800's `checkIgnored` (symlink probe per path, then the batch) through ignore-probe.ts.
set -u
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
S=~/rp/a-b800-snap/snap-after-1/store.sqlite; P=~/rp/ignore; mkdir -p $P
sqlite3 "$S" "select distinct j.value from test_files t, json_each(t.closure_paths) j" | grep -v '/$' | sort > $P/named.txt
(cd ~/proj && git ls-files) | sort > $P/tracked.txt
comm -23 $P/named.txt $P/tracked.txt > $P/untracked.txt
echo "named=$(wc -l < $P/named.txt) untracked=$(wc -l < $P/untracked.txt)"
echo "under node_modules: $(grep -c '^node_modules/\|/node_modules/' $P/untracked.txt)"
cut -d/ -f1-2 $P/untracked.txt | sort | uniq -c | sort -rn | head -8
for i in 1 2 3; do
  s=$(date +%s%N); n=$(cd ~/proj && git check-ignore --stdin < $P/untracked.txt | wc -l); e=$(date +%s%N)
  echo "git check-ignore --stdin: ignored=$n ms=$(( (e - s) / 1000000 ))"
done
cp ~/ship/ignore-probe.ts ~/b800/ignore-probe.ts
for i in 1 2 3; do (cd ~/b800 && pnpm exec tsx ignore-probe.ts ~/proj $P/untracked.txt); done
