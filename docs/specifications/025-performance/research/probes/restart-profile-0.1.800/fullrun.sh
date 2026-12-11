#!/usr/bin/env bash
# Throwaway: fills the project's store with one full run (restart-profile-0.1.800 probe), with the 0.1.793 build.
source ~/.nvm/nvm.sh >/dev/null; nvm use 26.13.0 >/dev/null
SQ="node $HOME/b793/plugins/claude-code/dist/cli/squeal.mjs"
cd ~/proj
date -u +%FT%TZ; s=$(date +%s)
$SQ start
$SQ run --all --wait > ~/fullrun.out 2>&1; echo "run exit=$?"
echo "full run $(( $(date +%s) - s )) s"
$SQ status > ~/fullrun.status 2>&1
echo FULLRUN-DONE
