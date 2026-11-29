// Throwaway source-seam probe, not a production daemon or Vitest reproduction.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { resolve } from "node:path";

const source = readFileSync(resolve("src/cli/proof-green.ts"), "utf8");
// Run the real exported function with explicit boundary fakes. No product file is edited.
const plain = stripTypeScriptTypes(source).replace(/^import[\s\S]*?;\n/gm, "");
const ref = { project: "", path: "existing.test.ts" };
let listingReads = 0;
let setupReads = 0;
let listingAvailable = false;
const stubs = {
  randomUUID: () => "issue-329",
  commonDirOf: () => "synthetic-common-dir",
  withStores: async (_dir, body) => body(null),
  daemonKeyed: () => {
    listingReads++;
    return listingAvailable
      ? [{ ref, at: { notDetermined: { detail: "listed, key pending" } } }]
      : [];
  },
  keptAlive: (promise) => promise,
  needsOf: async () => () => null,
  testFileId: (file) => `${file.project}:${file.path}`,
  idOf: () => "synthetic-tree-id",
  reasonOutage: () => null,
  NOT_RUN_BUDGET: "not run (budget)",
};
// Module scope is deliberately synthetic; only the function's control flow is under test.
globalThis.issue329Stubs = stubs;
const prefix = `const { ${Object.keys(stubs).join(", ")} } = globalThis.issue329Stubs;\n`;
const module = await import(`data:text/javascript;base64,${Buffer.from(prefix + plain).toString("base64")}`);
const deadline = performance.now() + 60_000;
const input = {
  root: "synthetic-root",
  head: "123456789abcdef",
  files: [ref],
  named: new Set([ref.path]),
  commit: {},
  deadline,
  daemons: {
    commit: async () => "synthetic-tree",
    commitRead: async () => {
      setupReads++;
      return { setup: { phase: "ready" } };
    },
  },
};
const result = await module.withGreenDaemon(input, async (open) => {
  assert.equal(open.keyed.length, 0);
  // The row becomes available after the snapshot, while the proof still has budget.
  listingAvailable = true;
});
const reason = result.files.get(stubs.testFileId(ref)).end.reason;
assert.equal(reason, "no runner lists it at 123456789");
assert.equal(listingReads, 1);
assert.equal(setupReads, 1);
assert.equal(result.ran, 0);
assert.ok(deadline - performance.now() > 59_000);
console.log(JSON.stringify({
  source: "src/cli/proof-green.ts",
  setupReads, listingReads, listingAvailableAtReturn: listingAvailable,
  reason, runs: result.ran, moreThan59SecondsBudgetLeft: true,
  scope: "Injected ready setup plus temporarily absent inventory; original incident not reproduced",
}, null, 2));
delete globalThis.issue329Stubs;
