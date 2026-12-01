#!/usr/bin/env bash
# Throwaway, after ../watcher-cpu/setup.sh: Node 22.19.0 beside 26.13.0, the patched bundles, and the
# probe area docs/probe/ committed in the probe's repository copy (/home/user/repo), with branch co
# (100 files of docs/probe/co/ changed), a link docs/probe/ext to /home/user/outside, and a hard link
# of docs/probe/h.md at /home/user/hl/h.md.
set -eu
export NVM_DIR=$HOME/.nvm; . $NVM_DIR/nvm.sh >/dev/null
nvm install 22.19.0 >/dev/null; nvm use 26.13.0 >/dev/null
CLI=/home/user/plugin/dist/cli
node /home/user/probe/patch.mjs $CLI/squeal.mjs instr
node /home/user/wc/patch.mjs $CLI rel chokdir fsdir parcel
R=/home/user/repo; D=docs/probe
cd $R
git checkout -q main
mkdir -p $D/co $D/ovf /home/user/outside /home/user/hl
printf 'ig*/\n' > $D/.gitignore
for f in w a m h; do printf '# probe %s\n%s\n' $f "$(head -c 300 /dev/zero | tr '\0' x)" > $D/$f.md; done
for v in rel chokdir fsdir parcel fsdir22; do for n in 1 2 3; do
  mkdir -p $D/rd$v$n $D/dd$v$n
  for f in a b c; do echo "$f" > $D/rd$v$n/$f.md; echo "$f" > $D/dd$v$n/$f.md; done
  echo rf > $D/rf$v$n.md; echo df > $D/df$v$n.md
done; done
for i in $(seq -w 1 100); do echo "c $i" > $D/co/c$i.md; done
for i in $(seq -w 1 2000); do echo "o $i" > $D/ovf/o$i.md; done
echo base > /home/user/outside/base.md
# A daemon with no registered consumer stops after 60 minutes: 10 h in this copy only (as ../watcher-cpu/repair.sh).
node -e 'const f="squeal.config.json";const c=JSON.parse(require("fs").readFileSync(f,"utf8"));c.daemon={...(c.daemon??{}),idleExitMinutes:600,unusedExitMinutes:600};require("fs").writeFileSync(f,JSON.stringify(c,null,2)+"\n")'
ln -sfn /home/user/outside $D/ext
git add -A && git commit -qm "probe: area"
ln -f $D/h.md /home/user/hl/h.md
git branch -f co main && git checkout -q co
for i in $(seq -w 1 100); do echo "co $i" >> $D/co/c$i.md; done
git commit -qam "probe: co" && git checkout -q main
git diff --stat main co | tail -1
git ls-files | wc -l
echo PREP-DONE
