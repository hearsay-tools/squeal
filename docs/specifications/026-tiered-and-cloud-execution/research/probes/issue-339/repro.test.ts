// Throwaway research probe. No network or real provider; all registry state is temporary.
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { expect, it, onTestFinished, vi } from 'vitest';
import { createDaemonRemote } from '../../../../../../src/core/runner-host/remote/daemon-lane.js';
import { changeMachinesSoon, readMachines } from '../../../../../../src/core/runner-host/remote/machines-store.js';
import { remoteSettingsPath } from '../../../../../../src/core/runner-host/remote/settings.js';
import { DEFAULT_POLICY } from '../../../../../../src/core/types/policy.js';
import { POLICY, REPORT } from '../../../../../../test/runner-host/fake-channel.js';
import { until } from '../../../../../../test/runner-host/remote/lane-fixture.js';
import { cloud, fake, refOf, resetCloud, servedHosts, VERSION } from '../../../../../../test/runner-host/remote/share-fixture.js';

vi.mock('../../../../../../src/core/runner-host/remote/providers/index.js', async () => {
  const { fakeProviderOf } = await import('../../../../../../test/runner-host/remote/share-fixture.js');
  return { providerOf: fakeProviderOf, PROVIDER_KINDS: ['command', 'ssh'] };
});

it.each([false, true])('lease taken while busy=%s; observe subsequent dispatch', async (busy) => {
  const dir = mkdtempSync(join(tmpdir(), 'squeal-issue339-'));
  const root = join(dir, 'a');
  const remoteRoot = join(dir, 'remote/root');
  const env = { XDG_STATE_HOME: join(dir, 'state'), XDG_CONFIG_HOME: join(dir, 'config'), HOME: join(dir, 'home'), PATH: process.env.PATH };
  for (const p of [join(root, 'src'), join(root, 'test'), remoteRoot, join(env.XDG_CONFIG_HOME, 'squeal')]) mkdirSync(p, { recursive: true });
  writeFileSync(join(root, 'src/a.ts'), 'export const a = 1;\n');
  writeFileSync(join(root, 'test/a.test.ts'), "import '../src/a';\n");
  execFileSync('git', ['init', '-q', root]);
  writeFileSync(remoteSettingsPath(env), JSON.stringify({ repositories: { [root]: {
    provider: 'command', providerConfig: {}, runners: 'all', start: 'eager',
    idleSleepMinutes: 0, environmentMode: 'match-local', diskCheck: { enabled: false }, whenLost: 'not-run',
  } } }));
  const records = () => readMachines(env).machines;
  resetCloud(id => records().find(m => m.id === id)?.lease?.worktreeId ?? null);
  const logs: string[] = [];
  const notes: string[] = [];
  const runs: { machine: string; owner: string | null }[] = [];
  const closes: [string, number][] = [];
  let unblock = () => {};
  let held: Promise<void> | null = null;
  const serve = servedHosts(root, remoteRoot, options => async files => {
    runs.push({ machine: options.target.destination, owner: records().find(m => m.id === options.target.destination)?.lease?.worktreeId ?? null });
    if (held !== null) await held;
    return { ...REPORT, completedFiles: [...files] };
  }, closes);
  const remote = createDaemonRemote({
    root, commonDir: join(root, '.git'), version: VERSION,
    launch: { execPath: process.execPath, execArgv: [], cli: join(dir, 'unused.mjs') },
    policy: () => DEFAULT_POLICY, lastNote: () => undefined, note: text => notes.push(text), log: text => logs.push(text),
    env, heartbeatMs: 40, daemonLive: () => 'unknown', startHost: serve,
  });
  expect(remote).not.toBeNull();
  const lane = remote!.wrap({ runner: 'vitest', local: fake('vitest', async () => { throw new Error('unexpected local run'); }), start: { options: { childEnv: {} }, policy: () => POLICY } });
  onTestFinished(async () => { unblock(); await lane.close(); await remote!.release(); rmSync(dir, { recursive: true, force: true }); });
  await until(() => notes.some(s => /go there/.test(s)), 5000);
  const first = records()[0]!;
  const run = (id: string) => lane.run([refOf('vitest')], { runId: id, logDir: join(dir, id), timeoutMs: 5000, background: true });
  let active: ReturnType<typeof run> | null = null;
  if (busy) {
    held = new Promise(resolve => { unblock = () => { held = null; resolve(); }; });
    active = run('held');
    await until(() => runs.length === 1, 5000);
  }
  // Inject the reported ownership mismatch, not a claim that a real handover produces it.
  await changeMachinesSoon(env, machines => machines.map(m => m.id === first.id ? {
    ...m, worktreeId: 'B', worktreeRoot: join(dir, 'b'), lastWorktreeId: 'B',
    lease: { worktreeId: 'B', worktreeRoot: join(dir, 'b'), scope: '', leaseSeenAt: Date.now() },
  } : m));
  await until(() => logs.some(s => /its lease was taken/.test(s)), 5000);
  unblock();
  await active;
  await new Promise(resolve => setTimeout(resolve, 120));
  const closedAfterLoss = closes.length;
  await run('after-loss-1');
  await run('after-loss-2');
  const result = { busy, oldMachine: first.id, oldMachineOwner: records().find(m => m.id === first.id)?.lease?.worktreeId, closedAfterLoss, runs, calls: [...cloud.calls], lossNotices: logs.filter(s => /its lease was taken/.test(s)).length };
  process.stdout.write(JSON.stringify(result) + "\n");
  // These assertions document the observed defect and the idle control.
  expect(result.oldMachineOwner).toBe('B');
  if (busy) {
    expect(closedAfterLoss).toBe(0);
    expect(runs.slice(-2)).toEqual([{ machine: first.id, owner: 'B' }, { machine: first.id, owner: 'B' }]);
  } else {
    expect(closedAfterLoss).toBe(1);
    expect(runs.every(r => r.machine !== first.id)).toBe(true);
  }
});
