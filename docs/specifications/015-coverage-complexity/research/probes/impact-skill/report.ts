/*
 * Throwaway probe (row 015-133): the product's `squeal impact --json` report
 * on a copied store, with each phase timed. Usage:
 *   tsx report.ts <copy common dir> <worktree root> <out.json> [named path]
 * Prints one JSON line of timings to stdout and writes the v2 report.
 */
import { writeFileSync } from "node:fs";
import { loadavg } from "node:os";
import { lexerReady } from "../../../../../../src/core/reach/modules.js";
import { readSnapshot } from "../../../../../../src/core/reach/read.js";
import { buildReport } from "../../../../../../src/core/reach/report.js";
import { analyze } from "../../../../../../src/core/reach/analyze.js";
import { formatImpact } from "../../../../../../src/cli/reach-format.js";
import { withCopy } from "./open-copy.js";

const [common, root, out, namedPath] = process.argv.slice(2) as [string, string, string, string?];
await lexerReady;
const load = loadavg()[0];
const t0 = performance.now();
const timings = withCopy(common, root, (store, code) => {
  const opened = performance.now();
  const { snapshot, listed } = readSnapshot({ store, root, code });
  const read = performance.now();
  analyze(snapshot);
  const analysed = performance.now();
  const report = buildReport(snapshot, {
    paths: namedPath === undefined ? null : [namedPath],
    limit: null,
    offset: 0,
    command: "squeal",
    listed,
  });
  const built = performance.now();
  const text = formatImpact(
    buildReport(snapshot, { paths: namedPath === undefined ? null : [namedPath], limit: 10, offset: 0, command: "squeal", listed }),
    "squeal",
  );
  writeFileSync(out, `${JSON.stringify(report, null, 1)}\n`);
  writeFileSync(out.replace(/\.json$/, ".txt"), text);
  return {
    openMs: Math.round(opened - t0),
    readSnapshotMs: Math.round(read - opened),
    analyzeMs: Math.round(analysed - read),
    buildReportMs: Math.round(built - analysed),
    suite: snapshot.testFiles.filter((t) => t.inSuite).length,
  };
});
console.log(JSON.stringify({ load1: load, named: namedPath ?? null, totalMs: Math.round(performance.now() - t0), ...timings }));
