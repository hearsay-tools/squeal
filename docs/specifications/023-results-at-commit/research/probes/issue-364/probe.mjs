// Throwaway source-function probe; no daemon, checkout, runner, or network.
import assert from "node:assert/strict";
import { choose, storedReason } from "../../../../../../src/core/daemon/at-asks.ts";
import { loadsOf } from "../../../../../../src/core/commit-side/daemon-store.ts";
import { decide } from "../../../../../../src/core/commit-side/side.ts";
import { testFileId } from "../../../../../../src/core/keys/reverse-index.ts";

const ref = { project: "", path: "test/a.test.ts" };
const id = testFileId(ref);
const request = { owner: "probe", changed: [], named: [ref.path], allMissing: false, root: "/synthetic" };
const ports = (stored, own) => ({
  rows: () => [{ testFile: ref, key: "key-a", pending: null }],
  changedSelects: async () => [],
  stored: () => stored,
  ownResult: () => own,
  needs: async () => new Map(),
  listings: async () => new Map([[id, "src/runners/"]]),
});

for (const [label, stored, own, expectedRuns, expectedRefusals] of [
  ["foreign stored folder result", true, false, 0, 1],
  ["no stored folder result", false, false, 1, 0],
  ["own stored folder result", true, true, 0, 0],
]) {
  const selected = await choose(request, ports(stored, own));
  assert.equal(selected.named.length + selected.rest.length, expectedRuns);
  assert.equal(selected.refused.length, expectedRefusals);
  if (expectedRefusals) assert.equal(selected.refused[0].reason, storedReason("src/runners/"));
  console.log(JSON.stringify({ label, scheduled: selected.named.length + selected.rest.length, refused: selected.refused }));
}

const row = { testFile: ref, key: "key-a", pending: null };
const missingStore = {
  testFileKeys: { list: () => [row] },
  testFiles: { get: () => null },
  worktrees: { get: () => null },
};
assert.equal(loadsOf(missingStore, ref, "key-a", "commit-tree"), null);
const decision = decide(
  { source: "daemon", commit: "head", selection: false, stored: "any" },
  { inCommit: true, listing: { kind: "keyed", key: "key-a" }, closureNotStored: true, queued: false },
);
assert.equal(decision.why.kind, "closure not stored");
console.log(JSON.stringify({ label: "missing closure", loads: null, decision }));

const changedWriter = {
  testFiles: { get: () => ({ updatedBy: "caller-tree", closure: { paths: [ref.path] } }) },
  testFileKeys: { list: () => [{ ...row, key: "key-b" }] },
};
assert.equal(loadsOf(changedWriter, ref, "key-a", "commit-tree"), null);
console.log(JSON.stringify({ label: "closure writer now has another key", loads: null }));
