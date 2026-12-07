import type { ReachReport } from "../core/reach/report-types.js";
import type { FileFact, NamedFileFact } from "../core/reach/v3-types.js";
import { plural } from "../core/text.js";
import { proposalLines } from "./reach-proposals.js";
import {
  bucketsPart,
  COVERAGE,
  coverageText,
  cutLine,
  cutsPart,
  day,
  groupsPart,
  MECHANISM,
  mechanismText,
  more,
  pastEnd,
  pct,
  secs,
  simulationPart,
  staleLine,
} from "./reach-text.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-135): the lean, facts-first
 * text of `squeal impact`. The header (suite, window, staleness, coverage
 * source), the groups and route buckets, a simulation with cut flags or
 * else the ranked cuts, the top files, the named files, the proposals, and
 * a pointer to `/squeal:optimize`. No advice. Every number is relative to
 * this repository's own suite, seconds and edits.
 */

export const SKILL_LINE = "For a code-aware audit and refactoring plan, run /squeal:optimize.";

const COVERAGE_OFF =
  "Coverage is off, so called reads unknown: Squeal cannot tell which of these tests call the file; the route mechanisms are a proxy.";

function coverageLines(report: ReachReport): string[] {
  const stale = report.stale?.coverage;
  const older =
    stale === undefined
      ? ""
      : `${plural(stale.testFiles, "test file")} read the newest coverage record stored at older inputs, a proxy: the code may have changed since`;
  if (report.coverage === "off") {
    return stale === undefined
      ? [COVERAGE_OFF]
      : [`Coverage is off; ${older}. Called, loaded only and not loaded come from those records.`];
  }
  const missingRecords = report.proposals.find((p) => p.kind === "records")?.testFiles ?? 0;
  const current =
    missingRecords > 0
      ? `Coverage: on, read from available records at current inputs (${plural(missingRecords, "test file")} without a record).`
      : report.suite.withoutSeconds > 0 || report.suite.testFiles === 0
        ? "Coverage: on, read from available records at current inputs."
        : "Coverage: on, read from each test file's record at its current inputs.";
  const source =
    stale !== undefined
      ? `Coverage: ${older}.`
      : report.coverageSource === "current"
        ? current
        : "Coverage: on, and no test file has a record yet, so its pairs read no record.";
  return [
    source,
    ...report.unmeasured.map(
      (runner) => `${runner} gives no coverage records: its pairs read unknown.`,
    ),
  ];
}

function head(report: ReachReport, command: string): string[] {
  const { suite, window } = report;
  const left =
    suite.leftOut === 0 ? "" : `; ${plural(suite.leftOut, "test file")} of manual groups left out`;
  return [
    `Impact: what edits of each file re-run, of ${plural(suite.testFiles, "test file")} and ${secs(suite.seconds)} recorded${left}.`,
    window === null
      ? "Edits: none recorded of files this worktree has (watch revisions in which HEAD did not move)."
      : `Edits: ${window.edits} from ${day(window.from)} to ${day(window.to)}, every worktree's watch revisions in which HEAD did not move, of files this worktree has; they re-ran ${secs(window.rerunSeconds)} in all, ${secs(window.editMomentSeconds)} of it at the edit.`,
    ...(report.stale === null ? [] : [staleLine(report.stale, command)]),
    ...(report.absent === 0
      ? []
      : [
          `${plural(report.absent, "path")} with no bytes in this worktree ${report.absent === 1 ? "is" : "are"} left out of the lists: files of other worktrees or commits, or paths tests look for at run time.`,
        ]),
    ...(report.edges
      ? []
      : [
          "Import walks are not stored yet, so no import cut applies and setup files are not listed.",
        ]),
    ...(suite.withoutClosure === 0
      ? []
      : [
          suite.withoutClosure === 1
            ? "1 test file has no import closure Squeal trusts at its current inputs, so its reach is not counted; its next run stores one."
            : `${suite.withoutClosure} test files have no import closure Squeal trusts at their current inputs, so their reach is not counted; their next runs store them.`,
        ]),
    ...(report.notRecorded === 0
      ? []
      : [
          `${plural(report.notRecorded, "pair")} read import, path not recorded yet: Squeal stored no complete walk of their test files' imports at the current inputs, so no import cut removes them; the daemon stores one when it reads those imports again.`,
        ]),
    ...coverageLines(report),
  ];
}

function fileLines(file: FileFact, at: number, edits: boolean): string[] {
  const reach = `${plural(file.testFiles, "test file")}, ${secs(file.seconds)}, ${pct(file.share)} of the suite`;
  const first = edits
    ? `  ${at}. ${file.path}: ${plural(file.edits, "edit")} re-ran ${secs(file.editSeconds)}, ${pct(file.editShare)} of the window's re-run seconds; one edit re-runs ${reach}`
    : `  ${at}. ${file.path}: one edit re-runs ${reach}`;
  return [
    first,
    `     routes: ${mechanismText(file.mechanisms, file.exclusive)}; coverage: ${coverageText(file.coverage)}`,
  ];
}

/** The files by the window's edits, else, with none, by what one edit re-runs. */
function filesPart(report: ReachReport): string[] {
  const edits = report.window !== null && report.totalByEdits > 0;
  const [list, total, rest] = edits
    ? [report.byEdits, report.totalByEdits, report.moreByEdits]
    : [report.files, report.totalFiles, report.moreFiles];
  const title = edits
    ? "Files, by seconds re-run over the window's edits:"
    : `Files, by seconds one edit re-runs${report.window === null ? "" : " (no edit in the window changed a file a test re-runs on)"}:`;
  const { offset } = report;
  if (total === 0) return [`${title.slice(0, -1)}: none.`];
  if (list.length === 0) return [title, pastEnd(offset, `${total}`)];
  return [
    title,
    ...list.flatMap((f, i) => fileLines(f, offset + i + 1, edits)),
    ...more(rest, offset + list.length),
  ];
}

function namedLines(file: NamedFileFact, report: ReachReport): string[] {
  if (file.testFiles === 0) {
    return [`${file.path}: no test file of the suite re-runs on an edit of it.`];
  }
  const { offset } = report;
  const edits =
    file.editSeconds === 0
      ? `${plural(file.edits, "edit")} in the window`
      : `${plural(file.edits, "edit")} in the window re-ran ${secs(file.editSeconds)}, ${pct(file.editShare)} of the window's re-run seconds`;
  const tests = file.tests.map((t) => {
    const name = t.project === "" ? t.path : `${t.project}: ${t.path}`;
    const s = t.seconds === null ? "no recorded seconds" : secs(t.seconds);
    const routes = t.mechanisms.map((m) => MECHANISM[m]).join(", ");
    return `    ${name}  ${s}  ${routes}  ${COVERAGE[t.coverage]}`;
  });
  return [
    `${file.path}: re-runs ${pct(file.share)} of the suite: ${plural(file.testFiles, "test file")}, ${secs(file.seconds)}; ${edits}`,
    `  routes: ${mechanismText(file.mechanisms, file.exclusive)}`,
    `  coverage: ${coverageText(file.coverage)}`,
    ...(file.cuts.length === 0
      ? []
      : ["  cuts:", ...file.cuts.map((c) => `    ${cutLine(c, file.editSeconds > 0)}`)]),
    "  test files:",
    ...tests,
    ...(file.tests.length === 0 && offset > 0
      ? [`  ${pastEnd(offset, plural(file.testFiles, "test file"))}`]
      : []),
    ...more(file.moreTests, offset + file.tests.length, "test file").map((line) => `  ${line}`),
  ];
}

/** The text of `squeal impact`; `command` is how it names the CLI (`statusCommand`). */
export function formatImpact(report: ReachReport, command = "squeal"): string {
  const proposals = report.proposals.flatMap((p) => proposalLines(p, report.coverage));
  // No history: the proposal is the whole answer (D11 "No history").
  if (!report.history) return `${proposals.join("\n")}\n`;
  const sections = [
    groupsPart(report),
    bucketsPart(report),
    report.simulation !== undefined
      ? simulationPart(report.simulation)
      : report.named !== undefined
        ? []
        : cutsPart(report),
    report.named === undefined
      ? filesPart(report)
      : report.named.flatMap((file) => namedLines(file, report)),
    proposals,
  ].filter((lines) => lines.length > 0);
  const body = sections.flatMap((lines) => ["", ...lines]);
  return `${[...head(report, command), ...body, "", SKILL_LINE].join("\n")}\n`;
}
