#!/usr/bin/env bash
# one.sh <S|A|B>: stable, or one of two betas. Both betas use the same clone and home, one after the other: the store knows its worktree by the path.
set -euo pipefail
who=$1; s=B; [ "$who" = S ] && s=S
# Each side starts from the clone and the /tmp of the setup: Vitest keeps a results cache in
# node_modules/.vite, and tests leave ignored files behind.
cd /home/user/$s; [ -d w0 ] || cp -a w w0
rm -rf /home/user/$s/w; cp -a w0 w; sudo rm -rf /home/user/$s/tmp; mkdir /home/user/$s/tmp; chmod 1777 /home/user/$s/tmp
cd /home/user/$s/w; git status --short
rm -rf /home/user/$s/out; mkdir -p /home/user/$s/out .git/squeal; chmod 700 .git/squeal
gunzip -c /home/user/pair/$s/out/full.sqlite.gz > .git/squeal/store.sqlite; chmod 600 .git/squeal/store.sqlite
if [ $s = B ]; then
  v=/home/user/B/home/.local/share/squeal/native/versions/0.2.0-beta.238
  rm -rf "$v"; mkdir "$v"; tar xzf /home/user/bundles/bundle-$who/squeal-linux-x64.tar.gz -C "$v"
  . /home/user/in/env.sh B; clean squeal --version
fi
echo "$(date +%s%3N) #### $who" >> /home/user/trace.log
rc=0; WHO=$who bash /home/user/in/side.sh $s || rc=$?
cp -r /home/user/$s/out /home/user/all/$who; exit $rc
