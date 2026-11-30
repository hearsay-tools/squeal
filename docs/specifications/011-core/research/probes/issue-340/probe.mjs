// Throwaway, direct-source probe. No daemon, test runner, browser or persistent store.
import assert from 'node:assert/strict';
import { SetupFailures } from '../../../../../../src/core/scheduler/setup.ts';
import { nextStep } from '../../../../../../src/core/status/next-step.ts';
import { stepText } from '../../../../../../src/core/status/next-step-text.ts';
import { readVerdict } from '../../../../../../src/cli/verdict.ts';

const check = { kind: 'setup', project: 'e2e', testPath: 'e2e/setup.ts' };
const error = { message: 'probe setup failure', stack: null, location: null };
const ledger = new SetupFailures();
ledger.fail(check, error, null);
assert.equal(ledger.take().length, 1);
ledger.pass(new Set(['unit']), null);
assert.deepEqual(ledger.take(), []);
console.log('PASS unrelated project start does not clear e2e setup failure');
// Restore is the bootstrap seam; persistence IO and revision advancement are not exercised.
const state = { check, outcome: 'fail', validity: 'current', observedAt: 59 };
const restarted = new SetupFailures();
restarted.restore([state]);
restarted.pass(new Set(['unit']), null);
assert.deepEqual(restarted.take(), []);
restarted.pass(new Set(['e2e']), null);
assert.deepEqual(restarted.take(), [{ check, commit: null, error: null }]);
console.log('PASS restore retains failure; e2e project start emits recovery');

const files = [{ project: 'unit', path: 'unit.test.ts' }, { project: 'e2e', path: 'e2e.test.ts' }];
const reads = {
  states: { notable: [state], files: new Map() },
  keys: files.map(testFile => ({ testFile, key: null, pending: null, revision: 72 })),
  header: { revision: 72, runnerPartPending: false, awaitingInstall: false },
};
for (const [label, selected, expected] of [
  ['unit project selection', [files[0]], 0],
  ['e2e project selection', [files[1]], 1],
  ['whole worktree selection', null, 1],
]) {
  const result = readVerdict({}, 'probe', selected, false, reads);
  assert.equal(result.failures.setups ?? 0, expected);
  console.log(`PASS ${label}: ${expected} setup failure(s)`);
}
const hint = stepText(nextStep({ kind: 'never-run', lookupOnly: false, notCurrent: 116 }).step,
  Array.from({ length: 13 }, (_, i) => `unit-${i}.test.ts`), 'squeal');
assert.match(hint, /squeal run --all --wait/);
console.log(`HINT ${hint}`);
console.log(`Runtime ${process.version}; all direct-source assertions passed`);

// Checkpoint selection seam; the fake ledger supplies one queued file per project.
// This does not execute groups or exercise their moment gates.
const { queueFullSuite } = await import('../../../../../../src/core/scheduler/checkpoint-requests.ts');
const queued = files.map(ref => ({ ref, key: 'key', blocked: null, phase: 'queued' }));
const checkpointLedger = {
  files: new Map(queued.map((file, i) => [i, file])), revision: { number: 72 },
  confirmHeld() {}, commit() {}, settle(refs) { assert.deepEqual(refs, []); return []; },
  checkpoints: {
    active: null, covers() { return false; },
    start(id, kind, revision, testFiles) { return { id, kind, revision, testFiles }; },
  },
};
assert.deepEqual(queueFullSuite(checkpointLedger, false).testFiles, files);
console.log('PASS default checkpoint selection includes both queued projects without a moment filter');
const { groupTierText } = await import('../../../../../../src/core/state/group-text.ts');
const groupLine = groupTierText({
  name: 'browser', at: 'manual', after: [], quietMs: 0,
  testFiles: 103, current: 0, pending: 103, notRun: 0, activity: null,
}, 72, false, 'squeal');
assert.match(groupLine, /only on request/);
console.log(`GROUP ${groupLine}`);
