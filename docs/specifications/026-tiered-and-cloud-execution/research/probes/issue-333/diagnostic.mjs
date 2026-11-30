// Throwaway diagnostic probe. Run from the repository root; no daemon or remote is touched.
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
const path = 'src/cli/remote-outage-text.ts';
const source = readFileSync(path, 'utf8').replace(/^import .*;\n/gm, '');
const { outageOf } = await import('data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(source)).toString('base64'));
const reason = 'runner environment failed: remote agent37 unreachable since 2026-11-29T22:26:56.929Z (the host ended); not planned here (whenLost "not-run")';
for (const state of ['unreachable', 'sleeping', 'awake']) {
  const summary = `agent37 agent37:eu:vm:swt59qc3t4: ${state}; background and edit runs of vitest; planning remote; environment match-local`;
  console.log(JSON.stringify({state, outage: outageOf({summary, notes: [], reasons: [reason], unlisted: true})}));
}

console.log(JSON.stringify({state: "sleeping, same target", outage: outageOf({summary: "agent37 agent37: sleeping; planning remote", notes: [], reasons: [reason], unlisted: true})}));
