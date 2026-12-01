import { isRecord } from "./fs/json.js";
import type { NotRunReason, OneNotRunReason, Outage } from "./types/not-run.js";
import type { RunReport } from "./types/runner.js";

/*
 * Row 026-72 (spec 026, research/not-run-reasons.md): the one owner of
 * not-run reports, not-run sentences, the error carrier for planning calls
 * that did not happen, and the three questions readers ask about a reason.
 * Callers pass values and learn nothing about wording; readers ask one of
 * the three questions and never parse a sentence.
 */

/** The one place a not-run sentence is written. */
export function notRunText(reason: NotRunReason): string {
  switch (reason.kind) {
    case "remote-unreachable":
      return `remote ${reason.remote} unreachable; not run here (whenLost "not-run")`;
    case "remote-lost": {
      const lost = `remote ${reason.remote} unreachable during the run of ${reason.files} files`;
      return reason.whenLost === "not-run"
        ? `${lost} (${reason.why}); not run here (whenLost "not-run"); waits retry once ${reason.remote} reconnects or run squeal retry`
        : lost;
    }
    case "remote-refused":
      return `remote ${reason.remote} refused (${reason.why}); not run here (whenLost "not-run")`;
    case "pool-full": {
      const counts = reason.counts === undefined ? "" : ` ${reason.counts}`;
      const detail =
        reason.whenFull === "wait"
          ? `pool ${reason.pool} full${counts}, waiting for lease (whenFull "wait")`
          : `pool ${reason.pool} full${counts} (whenFull "${reason.whenFull}")`;
      return `remote ${reason.remote} unreachable: ${detail}; not run here`;
    }
    case "unbound":
      return `remote ${reason.summary}; ${reason.call === "run" ? "not run here" : "not planned here"}`;
    case "not-planned": {
      const state =
        reason.state === "unreachable"
          ? `unreachable since ${reason.since} (${reason.why})`
          : reason.state === "refused"
            ? `refused: ${reason.why}`
            : `not connected (${reason.why})`;
      return `remote ${reason.remote} ${state}; not planned here (whenLost "not-run")`;
    }
    case "lane-closed":
      return `remote ${reason.remote}: its lane closed; not planned here`;
    case "container":
      return reason.note;
    case "cancelled":
      return "cancelled while it waited for permits";
    case "several":
      return reason.reasons.map(notRunText).join("; ");
  }
}

/**
 * The reason of a run whose parts gave `reasons` (a part that ran gives
 * none): none, the one, or `several` in the parts' order. The merged
 * report's sentence stays the report merge's own.
 */
export function mergedNotRun(
  reasons: readonly (NotRunReason | undefined)[],
): NotRunReason | undefined {
  const each = reasons.flatMap((reason): readonly OneNotRunReason[] =>
    reason === undefined ? [] : reason.kind === "several" ? reason.reasons : [reason],
  );
  if (each.length < 2) return each[0];
  return { kind: "several", reasons: each };
}

/** The report of a run that did not start: no file completed, `failure` the reason's sentence, `notRun` the reason. */
export function notRunReport(reason: NotRunReason): RunReport {
  return {
    end: reason.kind === "cancelled" ? "completed" : "crashed",
    durationMs: 0,
    completedFiles: [],
    results: [],
    fileErrors: [],
    failure: notRunText(reason),
    notRun: reason,
  };
}

/** A planning call that did not happen; its message is `notRunText(reason)`. */
export class NotRunError extends Error {
  readonly notRun: NotRunReason;

  constructor(reason: NotRunReason, options?: ErrorOptions) {
    super(notRunText(reason), options);
    this.name = "NotRunError";
    this.notRun = reason;
  }
}

/** The reason an error carries, through any wrapper that keeps it; `null` for any other error. */
export function notRunOf(error: unknown): NotRunReason | null {
  const seen = new Set<unknown>();
  let current: unknown = error;
  while (current !== null && typeof current === "object" && !seen.has(current)) {
    seen.add(current);
    if (current instanceof NotRunError) return current.notRun;
    if ("cause" in current) {
      current = (current as { readonly cause?: unknown }).cause;
      continue;
    }
    break;
  }
  return null;
}

/** The remote's recovery queues the files again. */
export function healsOnRecovery(reason: NotRunReason): boolean {
  switch (reason.kind) {
    case "remote-unreachable":
    case "remote-lost":
    case "remote-refused":
    case "pool-full":
      return true;
    case "not-planned":
      return reason.state === "unreachable" || reason.state === "refused";
    case "unbound":
    case "lane-closed":
    case "container":
    case "cancelled":
      return false;
    case "several":
      return reason.reasons.some(healsOnRecovery);
  }
}

/** A lease claim queues the files again. */
export function healsOnLease(reason: NotRunReason): boolean {
  switch (reason.kind) {
    case "pool-full":
      return reason.whenFull === "wait";
    case "unbound":
      return reason.waitsForLease;
    case "remote-unreachable":
    case "remote-lost":
    case "remote-refused":
    case "not-planned":
    case "lane-closed":
    case "container":
    case "cancelled":
      return false;
    case "several":
      return reason.reasons.some(healsOnLease);
  }
}

/** The remote outage that holds the files under `whenLost: "not-run"`: remote, state, why, since; `null` for any other reason. */
export function outageOf(reason: NotRunReason): Outage | null {
  switch (reason.kind) {
    case "remote-unreachable":
      return { remote: reason.remote, state: "unreachable", why: null, since: null };
    case "remote-lost":
      return reason.whenLost === "not-run"
        ? { remote: reason.remote, state: "unreachable", why: reason.why, since: null }
        : null;
    case "remote-refused":
      return { remote: reason.remote, state: "refused", why: reason.why, since: null };
    case "not-planned":
      return {
        remote: reason.remote,
        state: reason.state,
        why: reason.why,
        since: reason.state === "unreachable" ? reason.since : null,
      };
    case "pool-full":
    case "unbound":
    case "lane-closed":
    case "container":
    case "cancelled":
      return null;
    case "several":
      return reason.reasons.map(outageOf).find((outage) => outage !== null) ?? null;
  }
}

/**
 * The reason a stored record holds, as its reader may use it: `undefined`
 * when the record explicitly stored `null` (no not-run reason; row 026-79),
 * the value it stored (`stored`) when this reader knows its kind and members,
 * else what the record's `sentence` says when a release before 0.1.684 wrote it.
 * `undefined`: no not-run reason.
 */
export function storedNotRun(stored: unknown, sentence: string): NotRunReason | undefined {
  if (stored === null) return undefined;
  return parseNotRunReason(stored) ?? legacyNotRun(sentence);
}

/** `value` as a reason whose kind and members this reader knows; a newer daemon's kind is left out. */
function parseNotRunReason(value: unknown): NotRunReason | undefined {
  if (!isRecord(value) || typeof value.kind !== "string") return undefined;
  if (value.kind === "several") {
    if (!Array.isArray(value.reasons)) return undefined;
    return mergedNotRun(value.reasons.map(parseOne));
  }
  return parseOne(value);
}

function parseOne(value: unknown): OneNotRunReason | undefined {
  if (!isRecord(value) || typeof value.kind !== "string") return undefined;
  // Review 0.1.684: an own entry only, never `constructor` or `toString`.
  if (!Object.hasOwn(PARSERS, value.kind)) return undefined;
  return PARSERS[value.kind as OneNotRunReason["kind"]](value);
}

/*
 * Records of releases before 0.1.684 (review 0.1.684 B1). Those releases
 * stored the sentence alone, and their records stand while their files stay
 * unknown at the same key, also after an upgrade. This is the one reader of
 * a not-run sentence, for such a record only, and it reads the sentences of
 * those releases, which no longer change: a reason written since carries its
 * value. It answers what the CLI's parser of 0.1.680 answered
 * (`reasonOutage`): the outage a run or a planning call records under
 * `whenLost: "not-run"`, and nothing for any other sentence.
 */
const LEGACY_RUN =
  /remote (\S+) (?:refused \((.*)\)|unreachable(?: during the run of (\d+) files \((.*)\))?); not run here/;
const LEGACY_PLAN =
  /remote (\S+) (?:(refused): (.*)|(unreachable) since (\S+) \((.*)\)|(not connected) \((.*)\)); not planned here/;

function legacyNotRun(sentence: string): NotRunReason | undefined {
  if (!sentence.includes('whenLost "not-run"')) return undefined;
  const run = LEGACY_RUN.exec(sentence);
  if (run !== null) {
    const [, remote, refusal, files, lost] = run as unknown as [
      string,
      string,
      ...(string | undefined)[],
    ];
    if (refusal !== undefined) return { kind: "remote-refused", remote, why: refusal };
    if (lost === undefined) return { kind: "remote-unreachable", remote };
    return { kind: "remote-lost", remote, files: Number(files), why: lost, whenLost: "not-run" };
  }
  const plan = LEGACY_PLAN.exec(sentence);
  if (plan === null) return undefined;
  const [, remote, refused, refusal, unreachable, since, why, waiting, cause] = plan as unknown as [
    string,
    string,
    ...(string | undefined)[],
  ];
  if (refused !== undefined)
    return { kind: "not-planned", remote, state: "refused", why: refusal ?? "" };
  if (unreachable !== undefined)
    return {
      kind: "not-planned",
      remote,
      state: "unreachable",
      why: why ?? "",
      since: since ?? "",
    };
  if (waiting !== undefined)
    return { kind: "not-planned", remote, state: "not connected", why: cause ?? "" };
  return undefined;
}

const PARSERS: Readonly<
  Record<OneNotRunReason["kind"], (v: Record<string, unknown>) => OneNotRunReason | undefined>
> = {
  "remote-unreachable": (v) =>
    typeof v.remote === "string" ? { kind: "remote-unreachable", remote: v.remote } : undefined,
  "remote-lost": parseRemoteLost,
  "remote-refused": (v) =>
    typeof v.remote === "string" && typeof v.why === "string"
      ? { kind: "remote-refused", remote: v.remote, why: v.why }
      : undefined,
  "pool-full": parsePoolFull,
  unbound: parseUnbound,
  "not-planned": parseNotPlanned,
  "lane-closed": (v) =>
    typeof v.remote === "string" ? { kind: "lane-closed", remote: v.remote } : undefined,
  container: (v) => (typeof v.note === "string" ? { kind: "container", note: v.note } : undefined),
  cancelled: () => ({ kind: "cancelled" }),
};

function parseRemoteLost(v: Record<string, unknown>): OneNotRunReason | undefined {
  if (typeof v.remote !== "string" || typeof v.files !== "number" || typeof v.why !== "string") {
    return undefined;
  }
  if (v.whenLost !== "not-run" && v.whenLost !== "local") return undefined;
  return {
    kind: "remote-lost",
    remote: v.remote,
    files: v.files,
    why: v.why,
    whenLost: v.whenLost,
  };
}

function parsePoolFull(v: Record<string, unknown>): OneNotRunReason | undefined {
  if (typeof v.remote !== "string" || typeof v.pool !== "string") return undefined;
  if (v.counts !== undefined && typeof v.counts !== "string") return undefined;
  if (v.whenFull !== "wait" && v.whenFull !== "local" && v.whenFull !== "not-run") return undefined;
  return {
    kind: "pool-full",
    remote: v.remote,
    pool: v.pool,
    ...(v.counts === undefined ? {} : { counts: v.counts }),
    whenFull: v.whenFull,
  };
}

function parseUnbound(v: Record<string, unknown>): OneNotRunReason | undefined {
  if (typeof v.summary !== "string" || typeof v.waitsForLease !== "boolean") return undefined;
  if (v.call !== "run" && v.call !== "plan") return undefined;
  return { kind: "unbound", summary: v.summary, waitsForLease: v.waitsForLease, call: v.call };
}

function parseNotPlanned(v: Record<string, unknown>): OneNotRunReason | undefined {
  if (typeof v.remote !== "string" || typeof v.why !== "string") return undefined;
  if (v.state === "not connected" || v.state === "refused") {
    return { kind: "not-planned", remote: v.remote, state: v.state, why: v.why };
  }
  if (v.state === "unreachable" && typeof v.since === "string") {
    return {
      kind: "not-planned",
      remote: v.remote,
      state: "unreachable",
      why: v.why,
      since: v.since,
    };
  }
  return undefined;
}

/**
 * `report` with `reason`'s sentence joined to its `failure` by `"; "` (the
 * sentence alone when `failure` is `null`) and `reason` merged with any
 * `notRun` already on `report` by `mergedNotRun`.
 */
export function withNotRun(report: RunReport, reason: NotRunReason): RunReport {
  const text = notRunText(reason);
  return {
    ...report,
    failure: report.failure === null ? text : `${report.failure}; ${text}`,
    notRun: mergedNotRun([report.notRun, reason]) ?? reason,
  };
}
