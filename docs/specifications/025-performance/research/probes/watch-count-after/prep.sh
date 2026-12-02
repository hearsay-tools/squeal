#!/usr/bin/env bash
# Throwaway, after setup.sh: the probe area docs/probe/ committed in the probe's repository copy, as
# ../watch-count/prep.sh makes it (per-case files and directories for the tags bef and aft, branch co
# with 100 changed files, a .gitignore with ig*/, a link docs/probe/ext to /home/user/outside, a hard
# link of docs/probe/h.md at /home/user/hl/h.md, daemon idle exits raised in this copy only), and the
# worktree /home/user/q1 at the commit before the probe area (this repository as it is).
set -eu
export NVM_DIR=$HOME/.nvm; . $NVM_DIR/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
R=/home/user/repo; D=docs/probe
cd $R
git checkout -q main
mkdir -p $D/co $D/ovf /home/user/outside /home/user/hl
printf 'ig*/\n' > $D/.gitignore
for f in w a m h; do printf '# probe %s\n%s\n' $f "$(head -c 300 /dev/zero | tr '\0' x)" > $D/$f.md; done
for v in bef aft; do for n in 1 2 3; do
  mkdir -p $D/rd$v$n $D/dd$v$n
  for f in a b c; do echo "$f" > $D/rd$v$n/$f.md; echo "$f" > $D/dd$v$n/$f.md; done
  echo rf > $D/rf$v$n.md; echo df > $D/df$v$n.md
done; done
for i in $(seq -w 1 100); do echo "c $i" > $D/co/c$i.md; done
echo base > /home/user/outside/base.md
node -e 'const f="squeal.config.json";const c=JSON.parse(require("fs").readFileSync(f,"utf8"));c.daemon={...(c.daemon??{}),idleExitMinutes:600,unusedExitMinutes:600};require("fs").writeFileSync(f,JSON.stringify(c,null,2)+"\n")'
ln -sfn /home/user/outside $D/ext
git add -A && git commit -qm "probe: area"
ln -f $D/h.md /home/user/hl/h.md
git branch -f co main && git checkout -q co
for i in $(seq -w 1 100); do echo "co $i" >> $D/co/c$i.md; done
git commit -qam "probe: co" && git checkout -q main
[ -d /home/user/q1 ] || git worktree add -q --detach /home/user/q1 main~1
git ls-files | wc -l
stat -c '%h %n' $D/h.md
echo PREP-DONE
