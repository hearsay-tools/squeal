#!/bin/bash
# Throwaway probe (ci-runner-savings): for each "<kind> <sha> ..." line on stdin, print
# "<sha> <id>": a hash of the commit's tree listing without docs/ (docs/**/probes/** kept),
# the paths this repository's CI path filter says can change a test result.
# Run inside a checkout that holds the commits.
while read -r k sha rest; do
  id=$(git ls-tree -r "$sha" | awk -F'\t' '$2 !~ /^docs\// || $2 ~ /^docs\/.*\/probes\//' | sha1sum | cut -c1-16)
  echo "$sha $id"
done
