#!/usr/bin/env bash
# Throwaway (sandbox only): runs lives one after another, detached. Usage: chain2.sh <step>...
#   a step is "<id>:<variant>:<port>:<prof>[:short][:nodeflags]"; "build:<variant>,<variant>..." patches first.
. /home/user/probe/denv2.sh
for step in "$@"; do
  IFS=: read -r id v port prof short flags <<< "$step"
  echo "$(date -u +%FT%TZ) start $step"
  if [ "$id" = build ]; then (cd $CLI && node $PR/patch2.mjs squeal.mjs ${v//,/ }); continue; fi
  THREADS=${THREADS:-} SHORT=${short:-} NODEFLAGS=${flags:-} bash $PR/life2.sh $id $v $port $prof > $P/out/life-$id.out 2>&1
  echo "$(date -u +%FT%TZ) end $step"
done
echo CHAIN-DONE
