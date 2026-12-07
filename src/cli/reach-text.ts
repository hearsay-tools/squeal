import type { ReachReport } from "../core/reach/report-types.js";
import type {
  BucketFact,
  CandidateCut,
  CoverageSplit,
  MechanismSplit,
  PairCoverage,
  RouteMechanism,
  SimulationResult,
  StaleFallbackV3,
} from "../core/reach/v3-types.js";
import { plural } from "../core/text.js";
import type { EpochMs } from "../core/types/common.js";

/*
 * Spec 015 D11 as amended 2026-12-07 (row 015-135): how `squeal impact`
 * writes shares, seconds, the stale line, the groups, the routes' buckets,
 * the cuts and a simulation. Facts only; `/squeal:optimize` judges them.
 */

export const pct = (share: number) =>
  share > 0 && share < 0.005 ? "<1%" : `${Math.round(share * 100)}%`;
export const secs = (s: number) => `${s < 10 ? Math.round(s * 10) / 10 : Math.round(s)} s`;
export const day = (at: EpochMs) => new Date(at).toISOString().slice(0, 10);
const share = (part: number, of: number) => (of === 0 ? 0 : part / of);

export const MECHANISM: Record<RouteMechanism, string> = {
  import: "import",
  setup: "setup",
  declared: "declared input",
  runtimeRead: "runtime read",
  childProcess: "child process",
};

export const COVERAGE: Record<PairCoverage, string> = {
  called: "called",
  loadedOnly: "loaded only",
  notLoaded: "not loaded",
  outside: "outside the test's process",
  noRecord: "no record",
  unknown: "unknown",
};

/** `called 24%, loaded only 41%`, as shares of the split's seconds; all unknown reads `called: unknown`. */
export function coverageText(split: CoverageSplit): string {
  const total = Object.values(split).reduce((s, v) => s + v, 0);
  const parts = (Object.entries(split) as [PairCoverage, number][])
    .filter(([, v]) => v > 0)
    .sort((a, b) => b[1] - a[1]);
  if (parts.length === 1 && parts[0]?.[0] === "unknown") return "called: unknown";
  return parts.map(([k, v]) => `${COVERAGE[k]} ${pct(share(v, total))}`).join(", ") || "none";
}

/** `import 6 s (alone 4 s), setup 2 s`. */
export function mechanismText(all: MechanismSplit, alone: MechanismSplit): string {
  return (Object.entries(all) as [RouteMechanism, number][])
    .sort((a, b) => b[1] - a[1])
    .map(([m, s]) => {
      const only = alone[m] ?? 0;
      return `${MECHANISM[m]} ${secs(s)}${only > 0 ? ` (alone ${secs(only)})` : ""}`;
    })
    .join(", ");
}

/** Rows 015-128 and 015-134: the header line that names every test file read at no current key. */
export function staleLine(stale: StaleFallbackV3, command: string): string {
  const uses = (n: number) => (n === 1 ? "uses" : "use");
  const what = (n: number, thing: string) =>
    n === 0 ? [] : [`${plural(n, "test file")} ${uses(n)} the newest stored ${thing}`];
  const read = [
    ...what(stale.closures, "closure"),
    ...what(stale.walks, "import walk"),
    ...what(stale.coverage?.testFiles ?? 0, "coverage record"),
  ].join(" and ");
  const missing =
    stale.coverage === undefined ? "closure or walk" : "closure, walk or coverage record";
  const span =
    day(stale.oldestAt) === day(stale.newestAt)
      ? `stored on ${day(stale.oldestAt)}`
      : `stored from ${day(stale.oldestAt)} to ${day(stale.newestAt)}`;
  return `Stale: this worktree has no ${missing} at its current inputs for some test files, so ${read}, ${span}; ${command} start or ${command} warmup refreshes them.`;
}

/**
 * Row 015-129: `… and 3 more; --offset 12 lists the next page, or --limit
 * lists more.` under a page whose last entry is `next`; of a named thing,
 * `… and 1 more test file`.
 */
export function more(n: number, next: number, noun?: string): string[] {
  if (n === 0) return [];
  const what = noun === undefined ? "" : ` ${noun}${n === 1 ? "" : "s"}`;
  return [`  … and ${n} more${what}; --offset ${next} lists the next page, or --limit lists more.`];
}

/** Row 015-129: a list `--offset` ran past; `total` reads `5` or `5 test files`. */
export const pastEnd = (offset: number, total: string) =>
  `  none at offset ${offset} (${total} in all).`;

/** Each resolved test group: its moment, size and what the window's edits re-ran of it. */
export function groupsPart(report: ReachReport): string[] {
  if (report.groups.length === 0) return [];
  return [
    "Groups:",
    ...report.groups
      .filter((g) => g.testFiles > 0)
      .map((g) => {
        const moment = g.inSuite ? g.at : `${g.at}, not in the suite`;
        const edits =
          report.window === null
            ? ""
            : g.inSuite
              ? `; the window's edits re-ran ${secs(g.editSeconds)}, ${pct(g.editShare)}`
              : `; the window's edits would re-run ${secs(g.editSeconds)}`;
        return `  ${g.name} (${moment}): ${plural(g.testFiles, "test file")}, ${secs(g.seconds)}${edits}`;
      }),
  ];
}

function bucketLines(bucket: BucketFact): string[] {
  const alone =
    bucket.exclusiveEditSeconds === 0
      ? ""
      : `; alone ${secs(bucket.exclusiveEditSeconds)}, ${pct(bucket.exclusiveEditShare)}`;
  return [
    `  ${MECHANISM[bucket.mechanism]}: ${secs(bucket.editSeconds)}, ${pct(bucket.editShare)}${alone}`,
    ...(bucket.observers ?? []).map(
      (o) =>
        `    ${o.mode} ${o.group}: ${plural(o.testFiles, "test file")}, ${secs(o.editSeconds)}, ${pct(o.editShare)}`,
    ),
  ];
}

/** The window's re-run seconds by route mechanism; one re-run may count under several. */
export function bucketsPart(report: ReachReport): string[] {
  if (report.window === null) return [];
  const shown = report.buckets.filter((b) => b.editSeconds > 0);
  if (shown.length === 0) return [];
  return [
    "Routes, by the window's re-run seconds through each (a re-run with several routes counts under each; alone: through no other):",
    ...shown.flatMap(bucketLines),
  ];
}

/** `import edge src/a.ts -> src/b.ts`, `import node src/index.ts (barrel)`, `declared input "fixtures/**"`. */
export function cutName(cut: CandidateCut): string {
  if (cut.kind === "import-edge") return `import edge ${cut.from} -> ${cut.to}`;
  if (cut.kind === "import-node") return `import node ${cut.from}${cut.barrel ? " (barrel)" : ""}`;
  return `declared input "${cut.from}"`;
}

export function cutLine(cut: CandidateCut, edits: boolean): string {
  const saves = edits
    ? `saves ${secs(cut.savedEditSeconds)}, ${pct(cut.savedEditShare)} of the window's re-run seconds, ${secs(cut.savedPerEditSeconds)} per edit`
    : `saves ${secs(cut.savedPerEditSeconds)} per edit`;
  return `${cutName(cut)}: ${saves}; ${plural(cut.testFiles, "test file")}; ${coverageText(cut.byCoverage)}`;
}

/** The ranked exact cuts, each scored alone. */
export function cutsPart(report: ReachReport): string[] {
  const edits = report.window !== null;
  const title = edits
    ? "Cuts, by the seconds each alone saves over the window's edits (together they do not add up; --cut, --without-input and --group measure a combination):"
    : "Cuts, by the seconds each alone saves per edit of the files with the most reach (no edits are recorded):";
  if (report.totalCuts === 0) {
    if (report.suite.testFiles === 0) {
      return ["Cuts: none evaluated (no automatic test file in the suite)."];
    }
    return [
      "Cuts: none of the evaluated import edge, import node or declared input candidates drops a test file alone.",
    ];
  }
  const { offset, cuts } = report;
  if (cuts.length === 0) return [title, pastEnd(offset, `${report.totalCuts}`)];
  return [
    title,
    ...cuts.map((c, i) => `  ${offset + i + 1}. ${cutLine(c, edits)}`),
    ...more(report.moreCuts, offset + cuts.length),
  ];
}

function flags(sim: SimulationResult): string {
  return [
    ...sim.spec.cuts.map((c) => `--cut ${c.from}${c.to === null ? "" : `:${c.to}`}`),
    ...sim.spec.withoutInputs.map((g) => `--without-input ${g}`),
    ...sim.spec.groups.map((g) => `--group ${g.name}=${g.at}`),
  ].join(" ");
}

/** One combined simulation of every cut flag. */
export function simulationPart(sim: SimulationResult): string[] {
  const { before, after, saved } = sim;
  // `--group` moving a manual group to a moment that runs adds seconds instead.
  const line = (what: string, b: number, a: number, s: number) =>
    `  ${what}: ${secs(b)} -> ${secs(a)}, ${s < 0 ? "adds" : "saves"} ${secs(Math.abs(s))}${b === 0 ? "" : ` (${pct(share(Math.abs(s), b))})`}`;
  return [
    `Simulation of ${flags(sim)}, applied together:`,
    line(
      "the window's re-run seconds",
      before.windowSeconds,
      after.windowSeconds,
      saved.windowSeconds,
    ),
    line(
      "of them at the edit",
      before.editMomentSeconds,
      after.editMomentSeconds,
      saved.editMomentSeconds,
    ),
    `  ${plural(sim.testFiles, "test file")} no longer re-run on some edit; saved seconds by coverage: ${coverageText(sim.byCoverage.windowSeconds)}`,
    ...(sim.topFiles.length === 0
      ? []
      : [
          `  most saved on edits of: ${sim.topFiles
            .slice(0, 5)
            .map(
              (f) => `${f.path} ${secs(f.savedEditSeconds)} (${plural(f.testFiles, "test file")})`,
            )
            .join(", ")}`,
        ]),
  ];
}
