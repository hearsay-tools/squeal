import { isRecord } from "./fs/json.js";
import type { NotRunReason, Outage } from "./types/not-run.js";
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
  }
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
  }
}

/**
 * A stored `NotRunReason` whose `kind` and members this reader knows;
 * `undefined` for an unknown kind (a newer daemon's) or malformed shape,
 * so the caller drops it while keeping the record's sentence (row 026-74).
 */
export function parseNotRunReason(value: unknown): NotRunReason | undefined {
  if (!isRecord(value) || typeof value.kind !== "string") return undefined;
  const parse = PARSERS[value.kind as NotRunReason["kind"]];
  return typeof parse === "function" ? parse(value) : undefined;
}

const PARSERS: Readonly<
  Record<NotRunReason["kind"], (v: Record<string, unknown>) => NotRunReason | undefined>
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

function parseRemoteLost(v: Record<string, unknown>): NotRunReason | undefined {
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

function parsePoolFull(v: Record<string, unknown>): NotRunReason | undefined {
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

function parseUnbound(v: Record<string, unknown>): NotRunReason | undefined {
  if (typeof v.summary !== "string" || typeof v.waitsForLease !== "boolean") return undefined;
  if (v.call !== "run" && v.call !== "plan") return undefined;
  return { kind: "unbound", summary: v.summary, waitsForLease: v.waitsForLease, call: v.call };
}

function parseNotPlanned(v: Record<string, unknown>): NotRunReason | undefined {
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
