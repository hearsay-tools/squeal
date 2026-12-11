// Row 018-95: windows, proven runs and the test-job minutes they would save.
// usage: node analyze.mjs <sim.json> <jobs dir>
import { existsSync, readFileSync } from "node:fs";

const [simFile, jobsDir] = process.argv.slice(2);
const sim = JSON.parse(readFileSync(simFile, "utf8"));
const REWRITE = "2026-11-17T13:00:00Z";
// Row 018-103: the last 7 days end at the newest run (row 018-95 used 2026-12-04T08:21Z).
const LAST7 = process.env.LAST7 ?? "2026-12-04T08:21:00Z";
const FROM = process.env.FROM ?? "";
const TEST = /^Node (22|24|26) \((?!nightly)/;
const minutes = (j) => (Date.parse(j.completed_at) - Date.parse(j.started_at)) / 60000;

function jobsOf(id) {
  const file = `${jobsDir}/${id}.json`;
  return existsSync(file) ? JSON.parse(readFileSync(file, "utf8")) : null;
}

function cost(id) {
  const jobs = jobsOf(id);
  if (jobs === null) return null;
  const tests = jobs.filter((j) => TEST.test(j.name) && j.started_at && j.completed_at);
  if (tests.length === 0) return { runner: 0, billed: 0, wall: 0 };
  const runner = tests.reduce((sum, j) => sum + Math.max(0, minutes(j)), 0);
  const billed = tests.reduce((sum, j) => sum + Math.ceil(Math.max(0, minutes(j))), 0);
  const start = Math.min(...tests.map((j) => Date.parse(j.started_at)));
  const end = Math.max(...tests.map((j) => Date.parse(j.completed_at)));
  return { runner, billed, wall: (end - start) / 60000 };
}

function summary(name, rows) {
  const proven = rows.filter((r) => r.proven);
  const costs = rows.map((r) => cost(r.id));
  const known = costs.filter((c) => c !== null);
  const provenCosts = proven.map((r) => cost(r.id)).filter((c) => c !== null);
  const sum = (list, key) => list.reduce((s, c) => s + c[key], 0);
  return {
    window: name,
    from: rows[0]?.createdAt,
    to: rows.at(-1)?.createdAt,
    mainPushRuns: rows.length,
    proven: proven.length,
    provenSameCommit: proven.filter((r) => r.kind === "same-commit").length,
    provenOtherCandidate: proven.filter((r) => r.kind === "candidate").length,
    provenMainAncestor: proven.filter((r) => r.kind === "main").length,
    provenButRealRunFailed: proven.filter((r) => r.conclusion !== "success").length,
    notProvenOnlyDocsLeft: rows.filter((r) => r.boardOnly).length,
    notProvenOnlyBoardLeft: rows.filter(
      (r) =>
        r.boardOnly &&
        r.closestPaths.every((p) => p === "docs/board.md" || p.startsWith("docs/board/")),
    ).length,
    noCandidate: rows.filter((r) => r.against === 0).length,
    jobsKnown: `${known.length}/${rows.length}`,
    testRunnerMinutesAll: Math.round(sum(known, "runner")),
    testRunnerMinutesSaved: Math.round(sum(provenCosts, "runner")),
    testBilledMinutesSaved: sum(provenCosts, "billed"),
    medianWallOfProvenRuns:
      provenCosts.length === 0
        ? null
        : Math.round(provenCosts.map((c) => c.wall).sort((a, b) => a - b)[provenCosts.length >> 1] * 10) / 10,
  };
}

const all = sim
  .filter((r) => r.createdAt >= FROM)
  .sort((a, b) => a.createdAt.localeCompare(b.createdAt));
const out = [
  summary("30 days", all),
  summary("before the 2026-11-17 history rewrite (candidates partly unavailable)", all.filter((r) => r.createdAt < REWRITE)),
  summary("after the rewrite", all.filter((r) => r.createdAt >= REWRITE)),
  summary("last 7 days", all.filter((r) => r.createdAt >= LAST7)),
];
process.stdout.write(`${JSON.stringify(out, null, 1)}\n`);
