#!/usr/bin/env bash
set -euo pipefail
mkdir -p installs/{base,head,counted} evidence
for side in base head counted; do
  name=$side
  [[ $side == base ]] && name=beta
  (cd bundles/$side && sha256sum -c "$name.sha256")
  tar -xzf "bundles/$side/$name.tar.gz" -C "installs/$side"
done
for side in base head; do
  tar xzOf bundles/$side/*.tar.gz --wildcards '*bundle.json' | tee evidence/$side-bundle.json
done
grep 'a58efe197f109949032062a27017e76e77d1c553' evidence/base-bundle.json
grep '109402171c2912ac02af4cdb435df2ff30d4a064' evidence/head-bundle.json
docker build -q -t review1065:base -f scripts/review-1065/Dockerfile .
docker tag review1065:base review1065:original
docker build -q -t review1065:changed - <<'DOCKER'
FROM review1065:base
ENV REVIEW_CHANGED_IMAGE=1
DOCKER
# The existing diagnostic bundle writes here. It is never timed against clean builds.
result_dir=$(printf '/%s/%s/%s' home user results)
sudo mkdir -p "$result_dir"
sudo chown "$USER" "$result_dir"
: > "$result_dir/hits.txt"
