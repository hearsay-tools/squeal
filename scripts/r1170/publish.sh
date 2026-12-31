#!/bin/bash
# The by-hand steps of a release day, with nothing sent: publish-release.ts talks to a gh that only answers from
# local files, the tag is a dry run, and the hub commit is made in a throwaway clone.
set -euo pipefail
stage=$1 commit=$2; w=$(mktemp -d "$RUNNER_TEMP/pub.XXXX"); mkdir "$w/bin"; unset GH_TOKEN GITHUB_TOKEN || true
cat >"$w/bin/gh" <<'JS'
#!/usr/bin/env node
const fs = require('node:fs'), { createHash } = require('node:crypto'), a = process.argv.slice(2), dir = process.env.FAKE;
fs.appendFileSync(dir + '/calls', a.map((x) => x.length > 90 ? '...' + x.slice(-60) : x).join(' ') + '\n');
const cmd = a.slice(0, 2).join(' '), up = dir + '/assets.json';
if (a[0] === 'api' && a[1].includes('/commits/')) console.log(process.env.FAKE_COMMIT);
else if (cmd === 'release create') fs.writeFileSync(up, JSON.stringify(a.filter((x) => fs.existsSync(x) && x.startsWith('/')).map((f) => ({ name: f.split('/').pop(), state: 'uploaded', digest: 'sha256:' + createHash('sha256').update(fs.readFileSync(f)).digest('hex') }))));
else if (cmd === 'release view') console.log(JSON.stringify({ databaseId: 1, isDraft: true, tagName: a[2] }));
else if (a[0] === 'api' && a[1].endsWith('/assets')) { const l = JSON.parse(fs.readFileSync(up)); if (process.env.FAULT === 'digest') l[3].digest = 'sha256:0'; if (process.env.FAULT === 'missing') l.pop(); console.log(JSON.stringify(l)); }
else if (cmd === 'release edit') console.log('WOULD PUBLISH ' + a.join(' '));
else { console.error('unexpected: ' + a.join(' ')); process.exit(9); }
JS
chmod +x "$w/bin/gh"; export FAKE=$w FAKE_COMMIT=$commit
echo "== prepare again on this other runner, from the downloaded bundles, and compare all eleven"
pnpm exec tsx scripts/prepare-release.ts --commit "$commit" --bundles "$stage" --out "$w/out"
pnpm exec tsx scripts/prepare-release.ts --verify --commit "$commit" --bundles "$stage" --out "$w/out"
diff -r "$stage" "$w/out" && ls "$w/out" | wc -l
pub() { PATH="$w/bin:$PATH" pnpm exec tsx scripts/publish-release.ts --publish --commit "$commit" --bundles "$stage" --out "$w/out" --notes 'rehearsal'; }
echo "== publish-release.ts with the local gh"; pub; cat "$w/calls"
for fault in digest missing; do rm "$w/calls"; if FAULT=$fault pub 2>&1 | tail -3; then echo "NOT REFUSED: $fault"; exit 1; fi; ! grep 'release edit' "$w/calls"; echo "refused: $fault"; done
echo "== a tag that names another commit"; rm "$w/calls"; if FAKE_COMMIT=0000 pub 2>&1 | tail -3; then exit 1; fi; ! grep 'release create' "$w/calls"; echo refused
echo "== the tag, as a dry run"; PATH="$RUNNER_TEMP/tools/node_modules/.bin:$PATH"; HOME=$w claude plugin tag plugins/claude-code --dry-run
echo "== the hub commit, in a throwaway clone without a remote"; git clone -q https://github.com/hearsay-tools/marketplace "$w/hub"; cd "$w/hub"; git remote remove origin
COMMIT=$commit node -e 'const fs=require("fs");for(const f of [".claude-plugin/marketplace.json",".agents/plugins/marketplace.json"]){const m=JSON.parse(fs.readFileSync(f));for(const p of m.plugins)if(p.name==="squeal")Object.assign(p.source,{ref:"squeal--v0.2.0",sha:process.env.COMMIT});fs.writeFileSync(f,JSON.stringify(m,null,2)+"\n")}'
HOME=$w claude plugin validate .; git --no-pager diff -U0 | grep '^[+-] '; git --no-pager diff --stat
