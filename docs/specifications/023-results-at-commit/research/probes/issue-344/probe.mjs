// Throwaway source-seam probe. No daemon, database, remote or node:test execution.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";

let serial = 0;
async function sourceModule(path, boundaries = {}) {
  const plain = stripTypeScriptTypes(readFileSync(path, "utf8"))
    .replace(/^import[\s\S]*?;\n/gm, "");
  const slot = `issue344_${serial++}`;
  globalThis[slot] = boundaries;
  const prefix = `const { ${Object.keys(boundaries).join(", ")} } = globalThis.${slot};\n`;
  const module = await import(`data:text/javascript;base64,${Buffer.from(prefix + plain).toString("base64")}`);
  delete globalThis[slot];
  return module;
}

const notes = [];
const adapterModule = await sourceModule("src/runners/node-test/adapter.ts", {
  realpathSync: (p) => p,
  statSync: () => ({ isDirectory: () => true }),
  relative: () => "",
  sep: "/",
  projectCwd: (root) => root,
  openProject: async () => { throw new Error("injected graph-open failure"); },
  nodeTestTraits: () => ({}),
  NODE_TEST_ADAPTER_VERSION: "probe",
});
const adapter = await adapterModule.createNodeTestAdapter(
  { name: "root:test:unit" },
  { root: "synthetic-root", note: (text) => notes.push(text) },
);
assert.deepEqual(await adapter.testFiles(), []);
assert.match(notes[0], /module graph cannot be built: injected graph-open failure/);

let header;
const { listingDone } = await sourceModule("src/core/daemon/at-asks.ts", {
  readHeader: () => header,
});
const ref = { project: "root:test:unit", path: ".github/scripts/vitest-file-duration.test.cjs" };
const sibling = { testFile: { project: "web", path: "other.test.ts" }, key: null };
const store = { testFileKeys: { list: () => [sibling] }, worktrees: { get: () => ({ root: "synthetic-root" }) } };
const testFileId = (r) => `${r.project}:${r.path}`;
const storeModule = await sourceModule("src/core/commit-side/daemon-store.ts", {
  listingDone, testFileId, readRemoteFacts: () => ({}), remoteDormant: () => false,
});
const { daemonOpenFacts } = await sourceModule("src/core/commit-side/daemon-proof.ts", { ...storeModule, testFileId });
const { decide } = await sourceModule("src/core/commit-side/side.ts");
const { proofWords } = await sourceModule("src/cli/proof-side-words.ts", {
  OPEN_FAILED: "could not open its runners",
  PROOF_RETRY: "run the same squeal proof again to wake it",
  outageText: (o) => `remote ${o.state} (injected formatter)`,
});
let wakes = 0;
const { wokenListing } = await sourceModule("src/cli/proof-green-steps.ts", {
  withStores: async (_dir, body) => body(store),
  daemonListing: storeModule.daemonListing,
  compare: (a, b) => a.localeCompare(b),
  wakeCommit: async () => { wakes++; return true; },
});
const cases = [
  { name: "incomplete, no recognized blocker", done: false, expected: "no runner lists it" },
  { name: "incomplete, open failed with database lock", done: false, openFailed: "database is locked", expected: "listing incomplete" },
  { name: "incomplete, refused remote", done: false, outage: true, expected: "listing incomplete" },
  { name: "complete header, missing node project, lock and remote", done: true, openFailed: "database is locked", outage: true, expected: "no runner lists it" },
];
const results = [];
for (const c of cases) {
  header = { testFilesListed: true, runnerPartPending: !c.done };
  wakes = 0;
  let outageReads = 0;
  const listing = await wokenListing({
    input: { named: new Set([ref.path]), daemons: {} },
    commonDir: "synthetic-common-dir", treeId: "synthetic-tree", tree: "synthetic-root", by: Date.now() + 60_000,
  });
  const facts = daemonOpenFacts(store, {
    commit: "123456789abcdef", treeId: "synthetic-tree", listing,
    openFailed: c.openFailed,
    outageOf: () => { outageReads++; return c.outage ? { state: "refused" } : null; },
  });
  const state = decide(facts.side, facts.file(ref));
  assert.equal(state.why.kind, c.expected);
  assert.equal(wakes, c.done ? 0 : 1);
  results.push({ name: c.name, wakes, outageReads, state: state.why.kind, reason: proofWords(state, { commit: "123456789abcdef" }).end.reason });
}
console.log(JSON.stringify({ scope: "Injected source seams only; original incident not reproduced", adapterFiles: [], adapterNotes: notes, cases: results }, null, 2));
