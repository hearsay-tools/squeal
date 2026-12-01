// Throwaway source-level probe. No daemon, test runner, network, or provider.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtemp, mkdir, writeFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { createTreeHost } from '../../../../../../src/core/runner-host/remote/tree-host.ts';
import { treeEntries, treePaths, writesFor } from '../../../../../../src/core/runner-host/remote/tree.ts';
import { classify, remoteOnlyReason } from '../../../../../../src/core/runner-host/remote/lane-proof.ts';

const scratch = await mkdtemp(join(tmpdir(), 'squeal-issue-342-'));
const git = (root, ...args) => execFileSync('git', ['-C', root, ...args], { encoding: 'utf8' }).trim();
const source = join(scratch, 'source');
const old = 'src/delegation/input.ts';
const moved = 'src/core/agent-input-queue.ts';
const results = [];
try {
  await mkdir(join(source, 'src/delegation'), { recursive: true });
  git(source, 'init', '-q');
  git(source, 'config', 'user.name', 'Synthetic probe');
  git(source, 'config', 'user.email', 'probe@example.invalid');
  await writeFile(join(source, old), 'export const value = 42;\n');
  git(source, 'add', '.');
  git(source, 'commit', '-qm', 'baseline');
  const baseline = git(source, 'rev-parse', 'HEAD');
  const before = await treeEntries(source);

  const cases = [
    { name: 'baseline-checkout-without-sync-record', checkout: true, own: false },
    { name: 'baseline-checkout-with-sync-record', checkout: true, own: true },
    { name: 'metadata-only-bootstrap', checkout: false, own: false },
  ];
  for (const c of cases) {
    const root = join(scratch, c.name, 'root');
    await mkdir(resolve(root, '..'), { recursive: true });
    execFileSync('git', ['clone', '-q', ...(c.checkout ? [] : ['--no-checkout']), source, root]);
    if (!c.checkout) git(root, 'read-tree', '--reset', 'HEAD');
    c.root = root;
    c.host = createTreeHost(root, () => {});
    if (c.own) await c.host.tree(before);
  }
  await mkdir(join(source, 'src/core'), { recursive: true });
  git(source, 'mv', old, moved);
  git(source, 'commit', '-qm', 'rename');
  const head = git(source, 'rev-parse', 'HEAD');
  const entries = await treeEntries(source);
  const paths = new Set(await treePaths(source));
  assert.equal(git(source, 'status', '--porcelain'), '');
  for (const c of cases) {
    // Same relevant metadata-only effect as syncGit; no working-tree checkout.
    git(c.root, 'fetch', '-q', 'origin');
    git(c.root, 'update-ref', 'HEAD', head);
    git(c.root, 'read-tree', '--reset', 'HEAD');
    await c.host.tree(entries, { worktreeId: 'synthetic-owner' });
    const explicit = await writesFor(source, [old, moved], paths);
    for (const write of explicit) await c.host.write(write);
    const local = { [old]: null };
    const differing = await c.host.differing(local);
    const unsynced = c.host.unsynced(differing);
    const classified = classify(differing, paths, local, new Set(unsynced));
    const survived = (await c.host.blobs([old]))[old] !== null;
    assert.equal(survived, c.checkout && !c.own);
    assert.equal(classified.unsyncable.length, survived ? 1 : 0);
    results.push({
      case: c.name,
      baselineTrackedOldPath: git(source, 'ls-tree', '--name-only', baseline, '--', old) === old,
      cleanCommittedRename: true,
      remoteHeadEqualsLocal: git(c.root, 'rev-parse', 'HEAD') === head,
      oldPathInRemoteIndex: git(c.root, 'ls-files', '--', old) !== '',
      explicitDeletionSent: explicit.some((w) => w.removed.includes(old)),
      oldFileSurvived: survived,
      classified,
      ...(survived ? { reason: remoteOnlyReason(classified.remoteOnly) } : {}),
    });
  }
  console.log(JSON.stringify({ node: process.version, results }, null, 2));
} finally {
  await rm(scratch, { recursive: true, force: true });
}
