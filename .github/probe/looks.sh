set -uo pipefail
here=$PWD
body=$(gh api "repos/$GITHUB_REPOSITORY/issues/392/comments" --paginate -q '.[].body')
repo=$(grep -oE 'Repository: [A-Za-z0-9_/-]+' <<<"$body" | head -1 | cut -d' ' -f2)
mapfile -t files < <(grep -oE '^- [a-z-]+/[a-z.-]+\.test\.ts' <<<"$body" | cut -c3- | sort -u)
echo "${#files[@]} files"
git clone -q "https://github.com/$repo" "$RUNNER_TEMP/project" && cd "$RUNNER_TEMP/project"
pnpm install --frozen-lockfile > "$RUNNER_TEMP/npm" 2>&1 || tail -20 "$RUNNER_TEMP/npm"
for f in "${files[@]}"; do
  export SPY_ROOT=$PWD SPY_OUT="$RUNNER_TEMP/spy-$(basename "$f")"; : > "$SPY_OUT"
  NODE_OPTIONS="--require=$here/.github/probe/spy.cjs" timeout 400 pnpm exec vitest run --project server "packages/cezar/src/$f" 2>&1 | tail -8
  echo "=== $f"; sort "$SPY_OUT" | uniq -c | sort -rn | head -80
done
