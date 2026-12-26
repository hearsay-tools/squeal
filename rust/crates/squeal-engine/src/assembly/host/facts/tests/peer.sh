#!/bin/sh
# A runner host for the tests of the tables: one project "p" with one test
# file. It needs no Node. It is `<home>/<folder>/node`, by a link. A runner has
# another project if `<home>/project-<runner>` names it.
PATH=/usr/bin:/bin
home=${0%/*/node}
mark="$(printf '\001')squeal-runner-host "
say() { printf '%s{"id":%s,"r":%s}\n' "$mark" "$1" "$2"; }
project=p
file='{"project":"p","path":"a.test.js"}'
while IFS= read -r line; do
  id=${line#*'"id":'}
  id=${id%%,*}
  ask=${line#*'"m":"'}
  ask=${ask%%'"'*}
  case $ask in
  start)
    runner=${line#*'"runner":"'}
    runner=${runner%%'"'*}
    if [ -e "$home/project-$runner" ]; then
      project=$(cat "$home/project-$runner")
      file='{"project":"'"$project"'","path":"a.test.js"}'
    fi
    say "$id" '{'"$(cat "$home/protocol")"',"host":{"pid":'$$',"nodeVersion":"v26.0.0","platform":"linux","arch":"x64"},"adapter":{"name":"'"$runner"'","adapterVersion":"1","focuses":false,"members":["recheck"]},"values":{"omittedTestFiles":0,"widths":null}}'
    ;;
  testFiles) say "$id" "[$file]" ;;
  environment) say "$id" '[{"project":"'"$project"'","runnerName":"'"$runner"'","runnerVersion":"1","adapterVersion":"1","resolvedConfig":"{}","files":[],"observedLoads":true}]' ;;
  closure) say "$id" '{"testFile":'"$file"',"paths":'"$(cat "$home/walk")" ;;
  invalidate | recheck) say "$id" '{"recreatedProjects":[]}' ;;
  affected) say "$id" '{"direct":[],"transitive":[]}' ;;
  cancel) say "$id" true ;;
  run) (
    while [ -e "$home" ] && [ ! -e "$home/go" ]; do sleep 0.02; done
    say "$id" "$(cat "$home/report")"
  ) & ;;
  policy | forced) ;;
  close)
    say "$id" null
    exit 0
    ;;
  *) say "$id" null ;;
  esac
done
