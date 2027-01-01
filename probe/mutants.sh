set -euo pipefail
for kind in served retained; do
  folder=$TMPDIR/$kind
  mkdir "$folder"
  git archive "$HEAD_PIN" src test vitest.config.ts package.json tsconfig.json | tar xf - -C "$folder"
  ln -s "$PWD/node_modules" "$folder/node_modules"
  (
    cd "$folder"
    if [[ $kind == served ]]; then
      sed -i 's/hop.transform !== null \&\& hop.transform === servedTransform(project, file)/hop.transform !== null/' src/runners/vitest/turn-hops.ts
    else
      sed -i 's/const hops = new TurnHops();/const hops = this.reviewHops ??= new TurnHops();/' src/runners/vitest/adapter.ts
    fi
    rc=0
    node node_modules/vitest/vitest.mjs run test/runners/vitest/turn-hops.test.ts --reporter=verbose >"$TMPDIR/$kind.log" 2>&1 || rc=$?
    tail -65 "$TMPDIR/$kind.log"
    [[ $rc == 1 ]] && grep -q 'AssertionError' "$TMPDIR/$kind.log" || exit 1
    echo "DETECTED $kind"
  )
done
