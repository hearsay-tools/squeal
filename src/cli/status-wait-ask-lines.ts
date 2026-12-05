import type { RetryOutcome } from "../core/retry/records.js";
import { fromBase } from "../core/status/next-step-text.js";
import { plural, shellWord } from "../core/text.js";
import type { AskedEnd, HeldRun } from "./status-wait-ask.js";

/*
 * Row 011-207's texts for the runs a named wait asked (011 C15): its lines
 * and its JSON entries. Row 011-241 moved them from `status-wait-ask.ts`.
 */

/**
 * One asked run in `selection.asked` (row 011-207, additive): whether its
 * request was pending at the last read, else how it ended.
 */
export interface AskedPayload {
  readonly project: string;
  readonly path: string;
  readonly pending: boolean;
  readonly outcome?: RetryOutcome;
}

/**
 * `selection.asked` and `wait.asked`: one entry per file whose request this
 * wait stored, absent when it stored none (C15). A busy store's refusal is
 * no asked run (review 0.1.322 B3); only the `Run not asked:` line names it.
 */
export function askedPayload(
  ends: readonly AskedEnd[] | undefined,
): readonly AskedPayload[] | undefined {
  const stored = (ends ?? []).filter((e) => e.answer === "queued");
  if (stored.length === 0) return undefined;
  return stored.map((e) => ({
    project: e.testFile.project,
    path: e.testFile.path,
    pending: e.pending,
    ...(e.outcome === undefined ? {} : { outcome: e.outcome }),
  }));
}

/**
 * The runs a wait's lines name (`askedLines`), none when it stored no
 * request and found the store busy for none: its own requests, the ones it
 * joined, and the busy refusals.
 */
export function waitAsked(ends: readonly AskedEnd[]): readonly AskedEnd[] | undefined {
  // Row 026-58: a join a remote outage holds is named too (`heldLine`).
  const named = (e: AskedEnd) =>
    e.answer === "queued" || e.answer === "busy" || (e.answer === "joined" && e.held !== undefined);
  if (!ends.some(named)) return undefined;
  return ends.filter((e) => e.answer === "queued" || e.answer === "joined" || e.answer === "busy");
}

/**
 * The `Run asked:` line (row 011-207), none when this wait stored no
 * request: each file it asked for, as `retry` would name it from `base`;
 * when a run had not ended at the last read, that it is pending. A busy
 * store's files get a line apart, with the command that asks them.
 */
export function askedLines(
  ends: readonly AskedEnd[] | undefined,
  command: string,
  base?: string,
): string[] {
  const queued = (ends ?? []).filter((e) => e.answer === "queued");
  const busy = (ends ?? []).filter((e) => e.answer === "busy");
  const shown = (of: readonly AskedEnd[]) => of.map((e) => fromBase(base, e.testFile.path));
  const lines: string[] = [];
  if (queued.length > 0) lines.push(`Run asked: ${queuedText(queued, shown(queued), command)}`);
  const joined = (ends ?? []).filter((e) => e.answer === "joined" && e.held !== undefined);
  if (joined.length > 0) lines.push(heldLine(joined, shown(joined)));
  if (busy.length > 0) {
    const paths = shown(busy);
    const them = busy.length === 1 ? "it" : "them";
    lines.push(
      `Run not asked: ${paths.join(", ")}: the store stayed busy; \`${command} retry ${paths.map(shellWord).join(" ")}\` asks ${them}.`,
    );
  }
  return lines;
}

function queuedText(queued: readonly AskedEnd[], paths: readonly string[], command: string) {
  // Row 026-58 (#333): a request a remote outage holds is stored, never a pending run.
  const pending = queued.filter((e) => e.pending && e.held === undefined);
  const held = queued.filter((e) => e.held !== undefined);
  if (queued.length === 1) {
    const [only] = queued as [AskedEnd];
    const [path] = paths as [string];
    const tail =
      only.held !== undefined
        ? `; ${HELD}${triedText(only.held)}`
        : !only.pending
          ? ""
          : only.untaken
            ? "; the run is pending: the daemon has not taken the request yet"
            : "; the run is pending";
    return `${path} was ${only.state} with nothing queued, so this wait asked its one run at these inputs, as \`${command} retry ${shellWord(path)}\` does${tail}.`;
  }
  const states = new Set(queued.map((e) => e.state));
  const were = states.size === 2 ? "stale or unknown" : [...states][0];
  const at = (of: readonly AskedEnd[]) => of.map((e) => paths[queued.indexOf(e)]).join(", ");
  const tail =
    pending.length === 0
      ? ""
      : pending.length === 1
        ? `; 1 run is pending: ${at(pending)}`
        : `; ${pending.length} runs are pending: ${at(pending)}`;
  const kept = held.length === 0 ? "" : `; ${heldCount(held)}: ${at(held)}`;
  return `${plural(queued.length, "test file")} were ${were} with nothing queued, so this wait asked one run of each at these inputs, as \`${command} retry\` does: ${paths.join(", ")}${tail}${kept}.`;
}

/** Row 026-58: what a request a recorded remote outage holds is; the Remote line names the outage. */
const HELD =
  "the request is stored, not started: the recorded remote outage holds it and no runner has queued it, so the file stays unknown";

/** Whether the daemon asked the remote again for it during this wait. */
function triedText(held: HeldRun): string {
  if (held.tried)
    return "; the daemon asked the remote once more for this wait, and it is still lost";
  return held.idle === true ? IDLE : "; the daemon has not asked the remote again yet";
}

/** Row 026-108 S3: an outage-held run nothing acts on: the wait ends without waiting out its deadline. */
const IDLE =
  "; the daemon has not acted on this wait's request and nothing is reaching the remote now, so this wait ends here instead of at its deadline";

/** `2 requests are stored, not started, held by the recorded remote outage`. */
function heldCount(held: readonly AskedEnd[]): string {
  return held.length === 1
    ? "1 request is stored, not started, held by the recorded remote outage"
    : `${held.length} requests are stored, not started, held by the recorded remote outage`;
}

/**
 * Row 026-58 (#333): the runs asked before this wait that a recorded remote
 * outage holds; the wait joined them and asked the remote once more.
 */
function heldLine(joined: readonly AskedEnd[], paths: readonly string[]): string {
  if (joined.length === 1) {
    const [only] = joined as [AskedEnd];
    return `Run held: ${paths[0]} has a run asked at its inputs before this wait; ${HELD}${triedText(only.held as HeldRun)}.`;
  }
  const tried = joined.every((e) => e.held?.tried === true);
  const ended = joined.every((e) => e.held?.tried === true || e.held?.idle === true);
  const tail = tried
    ? "; the daemon asked the remote once more for this wait, and it is still lost"
    : ended
      ? IDLE
      : "; the daemon has not asked the remote again for every one yet";
  return `Run held: ${paths.join(", ")}: ${heldCount(joined)} before this wait, so their files stay unknown${tail}.`;
}
