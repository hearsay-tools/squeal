import {
  isBaselineEntry,
  planDelta,
  restrictPlan,
  viewThroughMark,
} from "../../../src/core/delivery/delta.js";
import { formatDelta } from "../../../src/core/delivery/format.js";
import { headerLines } from "../../../src/core/delivery/header.js";
import { movedPaths } from "../../../src/core/delivery/own-edit.js";
import { sameFingerprint } from "../../../src/core/state/fingerprint.js";
import type { Delta, DeltaEntry } from "../../../src/core/types/delivery.js";
import { cases, type Input, type Row } from "./cases.js";

function vector(input: Input) {
  const { states, view = [], changed = [], peek, mark, command = "squeal", max = 10000 } = input;
  const revision = 9;
  const find = (check: Row["check"]) => states.find((s) => s.check === check);
  const all = planDelta({
    view:
      mark === undefined
        ? view
        : viewThroughMark(view, states, (s) => (find(s.check)?.born ?? Infinity) <= mark, 3),
    states,
    revision,
    toldAt: 11,
    history: (c) => find(c)?.history ?? [],
    isBaselineFinding: (c, f) =>
      sameFingerprint(find(c)?.baselineFingerprint ?? null, f) &&
      find(c)?.baselineFingerprint !== undefined,
    ownEdit: (s) =>
      s.validity === "pending" &&
      movedPaths(s.summary ?? "")?.every((p) => changed.includes(p)) === true,
    rootOf: (id) => (id === "peer" ? "/repo/peer" : null),
    sourceOf: (id) => (id === "ci" ? "CI run 42" : null),
  });
  const plan = peek ? restrictPlan(all, (e) => e.kind === "pass-to-fail") : all;
  const entries: DeltaEntry[] = plan.entries.map((e) =>
    e.kind === "fail-retired" ? e : { ...e, ...find(e.check)?.facts },
  );
  const delta: Delta = {
    schemaVersion: 1,
    consumer: { worktreeId: "wt", sessionId: "s", agentId: "main" },
    header: {
      revision,
      counts: { current: 1, pending: 0, unknown: 0, stale: 0 },
      testFilesWithoutChecks: { pending: 0, unknown: 0 },
      fullSuite: { atCurrentRevision: false, lastCompletedRevision: null },
    },
    entries,
    stillFailing: states.filter((s) => s.outcome === "fail").map((s) => s.check),
    label: entries.length > 0 && entries.every(isBaselineEntry) ? "baseline" : "transitions",
  };
  const form = input.full ? "full" : "news";
  return {
    input: {
      ...input,
      command,
      max,
      revision,
      at: 11,
      header: headerLines(delta.header, command, form, delta),
    },
    entries: entries.map((e) => [
      e.check,
      e.kind,
      e.from,
      e.to,
      e.observedAt,
      isBaselineEntry(e),
      e.kind === "fail-retired" ? e.fingerprint : e.validity,
    ]),
    writes: plan.writes,
    removals: plan.removals,
    text: entries.length ? formatDelta(delta, command, max, form) : null,
  };
}
export const vectors = () => `${cases.map((c) => JSON.stringify(vector(c))).join("\n")}\n`;
