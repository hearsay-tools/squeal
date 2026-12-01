#!/usr/bin/env bash
# Throwaway: commits the probe's own edits, makes branch b100 (85 docs files and 15 test files
# changed from main), a bare origin and a second clone that pushes the commits a fetch brings.
set -eu
source /home/user/probe/env.sh
cd $R
git add -A && git commit -qm "probe: before" || true
git branch -f b100 main
git checkout -q b100
git ls-files 'docs/specifications/*.md' | head -85 > /tmp/b100.txt
git ls-files 'test/scheduler/*.test.ts' | head -15 >> /tmp/b100.txt
while read f; do printf '\n<!-- probe b100 -->\n' >> "$f"; done < <(grep '\.md$' /tmp/b100.txt)
while read f; do printf '\n// probe b100\n' >> "$f"; done < <(grep '\.ts$' /tmp/b100.txt)
git commit -qam "probe: b100" && git checkout -q main
git diff --stat main b100 | tail -1
rm -rf /home/user/origin.git /home/user/other
git clone -q --bare $R /home/user/origin.git
git remote remove origin 2>/dev/null || true; git remote add origin /home/user/origin.git; git fetch -q origin
git clone -q /home/user/origin.git /home/user/other
echo PREP-DONE
