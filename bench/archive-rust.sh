#!/usr/bin/env bash
# Only committed inputs. Include the cross-workspace include_str!/include_bytes!
# payloads (store schema, Oxlint preload, pytest runtime) and version source.
set -euo pipefail
export GIT_NO_REPLACE_OBJECTS=1
ref=${1:-.}
if [[ $ref == . ]]; then ref=HEAD; fi
sha=$(git rev-parse --verify --end-of-options "$ref^{commit}")
git archive --format=tar.gz -o "$2" "$sha" rust package.json pnpm-lock.yaml \
  test/contracts/store/schema.sql src/core/lint/provider/oxlint/preload.ts \
  src/runners/pytest/runtime/{squeal_pytest,sitecustomize}.py
echo "$sha"
