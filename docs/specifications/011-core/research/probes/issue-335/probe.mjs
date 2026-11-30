// Throwaway source-seam probe. No browser, daemon, store or test runner starts.
import assert from "node:assert/strict";
import { availableParallelism, loadavg } from "node:os";
import { RunCollector } from "../../../../../../src/runners/vitest/reporter.ts";
import { buildReport } from "../../../../../../src/runners/vitest/run.ts";

const load = loadavg()[0];
const cpus = availableParallelism();
console.log(JSON.stringify({ node: process.version, load, cpus }));
if (load > cpus) {
  console.log("SKIPPED: one-minute load exceeds available CPUs");
  process.exit(2);
}
const ref = { project: "browser", path: "example.e2e.ts" };
const paths = {
  toRelative: (path) => path === "/probe/example.e2e.ts" ? ref.path : null,
  relativizeText: (text) => text,
  isProjectFile: () => false,
};
let ended = 0;
const collector = new RunCollector([ref], paths, () => { ended++; });
const tests = [];
const module = {
  project: { name: ref.project },
  moduleId: "/probe/example.e2e.ts",
  children: { allTests: () => tests, allSuites: () => [] },
  state: () => "failed",
  errors: () => [],
  diagnostic: () => ({ environmentSetupDuration: 0, prepareDuration: 0,
    collectDuration: 0, setupDuration: 0, duration: 700_000 }),
};
for (let i = 0; i < 28; i++) tests.push({
  id: `case-${i}`, fullName: `case ${i}`, module, project: module.project,
  options: { mode: "run" },
  result: () => ({ state: "failed", errors: [{ name: "Error", message: "fixture link missing" }] }),
  diagnostic: () => ({ duration: 25_000 }),
});
const completed = { end: "completed", failure: null, hung: false };
function snapshot(phase, execution = completed) {
  // Calling this mid-run is diagnostic only: production waits for execute().
  const report = buildReport(collector, execution, 0);
  const value = { phase, collectedFailures: collector.results.length,
    fileEndedCallbacks: ended, reportFailures: report.results.length,
    completedFiles: report.completedFiles.length };
  console.log(JSON.stringify(value));
  return value;
}
collector.moduleQueued(module);
for (let i = 0; i < 17; i++) collector.testCase(tests[i]);
assert.equal(snapshot("17 tests ended; file running").reportFailures, 0);
for (let i = 17; i < 28; i++) collector.testCase(tests[i]);
assert.equal(snapshot("28 tests ended; module-end hook absent").reportFailures, 0);
assert.equal(ended, 0);
collector.moduleEnd(module);
assert.equal(snapshot("module ended normally").reportFailures, 28);
assert.equal(ended, 1);
assert.equal(snapshot("later run crash", { end: "crashed", failure: "synthetic crash", hung: false }).reportFailures, 0);
console.log("CONFIRMED: collected test failures do not enter a report before module end; a later crash invalidates them.");
