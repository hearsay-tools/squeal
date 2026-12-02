// Throwaway source-level probe. No daemon, sockets, real store or remote.
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { fileURLToPath } from 'node:url';
registerHooks({ resolve(specifier, context, next) {
  if (specifier.startsWith('.') && specifier.endsWith('.js') && context.parentURL) {
    const url = new URL(specifier.slice(0, -3) + '.ts', context.parentURL);
    if (existsSync(fileURLToPath(url))) return next(url.href, context);
  }
  return next(specifier, context);
}});
const root = new URL('../../../../../../', import.meta.url);
const load = path => import(new URL(path, root));
const { WaitAsks, heldOutcome } = await load('src/cli/status-wait-ask.ts');
const { recordUnknownFiles } = await load('src/core/scheduler/unknown-files.ts');
const { writeRemoteSummary } = await load('src/core/status/remote-status.ts');
const { notRunText, healsOnRecovery } = await load('src/core/not-run.ts');
const { decideStatusWait } = await load('src/cli/wait/decide.ts');
const { STATUS_WAITS } = await load('src/cli/wait/status-table.ts');
const ref = { project: '', path: 'test/probe.test.ts' };
const row = { worktreeId: 'probe', testFile: ref, key: 'key', revision: 1, pending: null };
const meta = new Map();
const store = {
  meta: { get: key => meta.get(key) ?? null, set: (key, value) => meta.set(key, value) },
  testFileKeys: { list: () => [row], claimed: () => false },
  knownStates: { list: () => [] },
};
const reason = { kind: 'not-planned', remote: 'agent37', state: 'unreachable',
  why: "Agent37 acquire stopped: the daemon's exit began", since: '2026-12-02T18:03:52.904Z' };
recordUnknownFiles(store, 'probe', [{ testFile: ref, key: 'key', reason: notRunText(reason),
  notRun: reason, ran: false, samples: [], revision: 1, at: 1 }], () => true);
const request = { id: 'r', testFile: ref, key: 'key', session: 'probe', reason: 'environment',
  askedAt: 1, askedIn: 'probe', claim: null, end: null, noResult: true };
meta.set('retries', JSON.stringify([request]));
// This fact is deliberately not consulted by WaitAsks: its store reads concern
// the old file reason and retry acknowledgement, not the current remote summary.
writeRemoteSummary(store, 'probe', 'agent37: awake; background and edit runs of vitest; planning remote; environment match-local');
const asks = new WaitAsks(true);
const eligible = asks.toAsk(store, 'probe', [ref], 100);
assert.equal(eligible.length, 1);
asks.asked([{ ...eligible[0], answer: 'joined', record: 'r' }], 100);
const inspect = late => {
  const holding = asks.holding(store, 'probe');
  const decided = heldOutcome('settled', holding);
  const decision = decideStatusWait(STATUS_WAITS.named,
    { store: 'read', late, settled: true, daemon: 'alive', decided, hold: null });
  return { holding: holding.length, decided, decision };
};
const idle = inspect(false);
const deadline = inspect(true);
assert.equal(idle.holding, 1);
assert.equal(idle.decided, null);
assert.equal(deadline.decision.outcome, 'timeout');
meta.set('retries', JSON.stringify([{ ...request, outageTriedAt: 100 }]));
const acknowledged = inspect(false);
assert.equal(acknowledged.holding, 0);
assert.equal(acknowledged.decision.outcome, 'settled');
meta.set('retries', JSON.stringify([{ ...request, end: { outcome: 'cancelled', at: 99 } }]));
assert.equal(new WaitAsks(true).toAsk(store, 'probe', [ref], 100).length, 0);
assert.equal(healsOnRecovery(reason), true);
assert.equal(healsOnRecovery({ ...reason, state: 'not connected' }), false);
console.log(JSON.stringify({ idle, deadline, acknowledged, endedRequestAsks: 0,
  unreachableHeals: true, notConnectedHeals: false }, null, 2));
