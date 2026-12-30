#!/usr/bin/env bash
set -eu
export GIT_NO_REPLACE_OBJECTS=1
version=$1
case "$version" in
 candidate) ref=16152f134542f1deae233b99f99ec125987d909c ;;
 parent) ref=ea531d6690d37ae616b16d7e4e919ea02e39a705 ;;
 beta254) ref=073e2d03f219606da75522d0571f18ec0eb26648 ;;
 stable) ref=squeal--v0.1.812 ;;
esac
mkdir -p "$TMPDIR/$version"
git worktree add --detach "$TMPDIR/$version/source" "$ref"
source_dir="$TMPDIR/$version/source"
ln -s "$GITHUB_WORKSPACE/node_modules" "$source_dir/node_modules"
mkdir -p "$TMPDIR/$version/output"
if [ "$version" = beta254 ] || [ "$version" = candidate ]; then
  if [ "$version" = candidate ]; then
    gh run download 52662223862 --name squeal-linux-x64 --dir "$TMPDIR/$version"
    echo "dcb2e99334222151be859da99049716fbebddfbb3b1baeb7c45c7e85a6adfdce  $TMPDIR/$version/squeal-linux-x64.tar.gz" | sha256sum -c -
  else
  gh release download squeal--v0.2.0-beta.254 -p 'squeal-linux-x64.*' -D "$TMPDIR/$version"
  fi
  (cd "$TMPDIR/$version"; echo "$(jq -r '.sha256' squeal-linux-x64.sha256.json)  squeal-linux-x64.tar.gz" | sha256sum -c -; mkdir release; tar -xzf squeal-linux-x64.tar.gz -C release)
  cli_json="[\"$TMPDIR/$version/release/bin/squeal\"]"
  # The release's exact host and version travel with its binary.
  source_dir="$TMPDIR/$version/release"
  mkdir -p "$source_dir/plugins/claude-code/dist/cli"
  cp "$source_dir/dist/cli/runner-host.mjs" "$source_dir/plugins/claude-code/dist/cli/runner-host.mjs"
  ln -s "$GITHUB_WORKSPACE/node_modules" "$source_dir/node_modules"
elif [ "$version" = stable ]; then
  cli_json="[\"node\",\"$source_dir/plugins/claude-code/dist/cli/squeal.mjs\"]"
elif [ -n "${PROBE_PARENT_PACKAGE:-}" ]; then
  mkdir "$TMPDIR/$version/bin"
  cp "$PROBE_PARENT_PACKAGE/squeal" "$TMPDIR/$version/bin/squeal"
  chmod +x "$TMPDIR/$version/bin/squeal"
  cli_json="[\"$TMPDIR/$version/bin/squeal\"]"
else
  (cd "$source_dir"; pnpm run build > "$TMPDIR/$version/output/build.log" 2>&1; git diff --stat > "$TMPDIR/$version/output/build-drift.txt")
  (cd "$source_dir/rust"; CARGO_TARGET_DIR="$GITHUB_WORKSPACE/rust/target" cargo build --locked --release --features squeal-daemon/daemon-allocator -p squeal-cli)
  mkdir "$TMPDIR/$version/bin"
  cp "$GITHUB_WORKSPACE/rust/target/release/squeal" "$TMPDIR/$version/bin/squeal"
  cli_json="[\"$TMPDIR/$version/bin/squeal\"]"
fi
# Deliberately shell sourceable values; paths are runner-owned.
printf 'export PROBE_SOURCE=%q\nexport PROBE_CLI=%q\nexport PROBE_OUTPUT=%q\n' "$source_dir" "$cli_json" "$TMPDIR/$version/output" > "$TMPDIR/$version/env.sh"
