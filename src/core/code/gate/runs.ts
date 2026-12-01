import { compare } from "../../fs/compare.js";
import type { RelativePath } from "../../types/common.js";
import type { ContainerHold } from "./container.js";
import type { RunEstimate } from "./estimate.js";
import type { GatePartRefusal, PartRefusal } from "./parts-refused.js";
import type { PrepareRun } from "./prepare.js";
import type { GateEvidenceSource, GateRunReport, GateTimes } from "./report.js";
import { retriedOf, storedRerunOf } from "./retry.js";
import { type ChildFiles, type Evidence, GATE_RUNNERS, type TestFileEvidence } from "./types.js";

/*
 * Spec 020 D7: the report's `runs`, one per runner that selected a file or
 * ran, from the collector's evidence and the runs' durations.
 */

const sorted = (paths: Iterable<RelativePath>) => [...new Set(paths)].sort(compare);

/** D7's `runs`: each runner that selected a file or ran, in a fixed order. */
export function runsOf(evidence: Evidence, durationsMs: GateTimes["durationsMs"]): GateRunReport[] {
  return GATE_RUNNERS.flatMap((runner) => {
    const files = evidence.testFiles.filter((f) => f.runner === runner);
    const durationMs = durationsMs[runner] ?? null;
    if (files.length === 0 && durationMs === null) return [];
    const failed = files
      .filter((f) => f.failed.length > 0)
      .map((f) => ({ path: f.path, tests: [...f.failed].sort(compare) }))
      .sort((a, b) => compare(a.path, b.path));
    const from = sourcesOf(files);
    const refused = refusedOf(evidence.refused ?? [], runner, files);
    const children = childFilesOf(files);
    const estimate = evidence.estimates?.find((e) => e.runner === runner);
    const log = evidence.logs?.find((l) => l.runner === runner)?.path;
    const notStarted = sorted(
      files.filter((f) => unfinished(f) && f.notStarted === true).map((f) => f.path),
    );
    const overBudget = files.filter((f) => f.overBudget === true).map((f) => f.path);
    const retried = retriedOf(files);
    const storedRerun = storedRerunOf(files);
    return [
      {
        runner,
        selected: sorted(files.map((f) => f.path)),
        completed: sorted(files.filter((f) => f.completed).map((f) => f.path)),
        notFinished: sorted(files.filter(unfinished).map((f) => f.path)),
        ...(notStarted.length === 0 ? {} : { notStarted }),
        failed,
        ...(log === undefined ? {} : { log }),
        ...(from === null ? {} : { from }),
        ...(refused === null ? {} : { refused }),
        ...(children === null ? {} : { children }),
        ...(runner === "node-test" ? entriesOf(evidence) : {}),
        ...(estimate === undefined ? {} : { estimate: withoutRunner(estimate) }),
        ...(overBudget.length === 0 ? {} : { overBudget: sorted(overBudget) }),
        ...(retried === null ? {} : { retried }),
        ...(storedRerun === null ? {} : { storedRerun }),
        durationMs,
      },
    ];
  });
}

const withoutRunner = ({ seconds, files, known, width, load }: RunEstimate) => ({
  seconds,
  files,
  known,
  width,
  // Row 020-57: the host's load scaled `seconds`; `load.unscaled` keeps the stored durations' own.
  ...(load === undefined ? {} : { load }),
});

/**
 * A file that started and did not finish; one its `prepare` kept from
 * running is not (D15.3), nor one the gate stopped early before (row 020-46),
 * nor one held out for a container target (D20).
 */
const unfinished = (f: TestFileEvidence) =>
  !f.completed && f.notPrepared !== true && f.overBudget !== true && f.inContainer === undefined;

/** node:test only: its entries' `prepare` runs (D15.3), then those held out for a container (D20). */
function entriesOf(evidence: Evidence): Pick<GateRunReport, "prepare" | "inContainer"> {
  const prepare = preparesOf(evidence);
  const inContainer = containersOf(evidence);
  return {
    ...(prepare === null ? {} : { prepare }),
    ...(inContainer === null ? {} : { inContainer }),
  };
}

/** D15.3: the `prepare` runs, by entry; `null` when none. */
function preparesOf(evidence: Evidence): PrepareRun[] | null {
  const runs = evidence.prepares ?? [];
  if (runs.length === 0) return null;
  return [...runs]
    .map((run) => ({ ...run, notRun: [...run.notRun].sort(compare) }))
    .sort((a, b) => compare(a.project, b.project));
}

/** D20: the entries held out for a container target, by entry; `null` when none. */
function containersOf(evidence: Evidence): ContainerHold[] | null {
  const holds = evidence.containers ?? [];
  if (holds.length === 0) return null;
  return [...holds]
    .map((hold) => ({ ...hold, notRun: [...hold.notRun].sort(compare) }))
    .sort((a, b) => compare(a.project, b.project));
}

/** Each file's evidence source, by path; `null` when this command ran every one. */
function sourcesOf(
  files: readonly TestFileEvidence[],
): Record<RelativePath, GateEvidenceSource> | null {
  if (files.every((f) => f.from === undefined)) return null;
  const byPath = [...files].sort((a, b) => compare(a.path, b.path));
  return Object.fromEntries(byPath.map((f) => [f.path, f.from ?? "run"]));
}

/**
 * Row 020-49: `runner`'s refusals of its selected `files`, by path, each
 * without its runner and path; `null` when none.
 */
function refusedOf(
  refusals: readonly PartRefusal[],
  runner: TestFileEvidence["runner"],
  files: readonly TestFileEvidence[],
): Record<RelativePath, GatePartRefusal> | null {
  const selected = new Set(files.map((f) => f.path));
  const mine = refusals.filter((r) => r.runner === runner && selected.has(r.path));
  if (mine.length === 0) return null;
  const byPath = [...mine].sort((a, b) => compare(a.path, b.path));
  return Object.fromEntries(byPath.map(({ runner: _r, path, ...refusal }) => [path, refusal]));
}

/** D12.7: the sum of the files' child coverage files; `null` when none counts them. */
function childFilesOf(files: readonly TestFileEvidence[]): ChildFiles | null {
  const counted = files.flatMap((f) => (f.children === undefined ? [] : [f.children]));
  if (counted.length === 0) return null;
  return {
    read: counted.reduce((sum, c) => sum + c.read, 0),
    dropped: counted.reduce((sum, c) => sum + c.dropped, 0),
  };
}
