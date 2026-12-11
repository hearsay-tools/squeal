#!/bin/sh
id=$1
[ -s jobs/$id.json ] && exit 0
gh api "repos/hearsay-tools/squeal/actions/runs/$id/jobs?per_page=100" --jq "[.jobs[] | {name, conclusion, started_at, completed_at}]" > jobs/$id.json.tmp && mv jobs/$id.json.tmp jobs/$id.json
