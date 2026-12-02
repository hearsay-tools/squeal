#!/usr/bin/env bash
# Throwaway (sandbox only): runs scenario steps one after another, detached. Usage: chain.sh <step>...
#   a step is "life:<id>:<variant>:<port>[:spread]", "short:<id>:<variant>:<port>", "semi:<id>:<variant>:<port>" (a life with NODEFLAGS=--max-semi-space-size=64) or "multi:<id>:<variant>" or "build".
. /home/user/probe/denv.sh
for step in "$@"; do
  IFS=: read -r kind id v port spread <<< "$step"
  echo "$(date -u +%FT%TZ) start $step"
  case $kind in
    build) (cd $CLI && node $PR/patch.mjs squeal.mjs instr instr+exists instr+reuse instr+pre instr+exists+reuse instr+exists+reuse+pre) ;;
    life) bash $PR/life.sh $id $v $port ${spread:-0} > $P/out/life-$id.out 2>&1 ;;
    semi) NODEFLAGS=--max-semi-space-size=64 bash $PR/life.sh $id $v $port > $P/out/life-$id.out 2>&1 ;;
    short) SHORT=1 bash $PR/life.sh $id $v $port > $P/out/life-$id.out 2>&1 ;;
    multi) bash $PR/multi.sh $id $v > $P/out/multi-$id.out 2>&1 ;;
  esac
  echo "$(date -u +%FT%TZ) end $step"
done
echo CHAIN-DONE
