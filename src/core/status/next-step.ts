import { outageOf } from "../not-run.js";
import { loadText } from "../retry/text.js";
import { ASKS_AGAIN, gateText } from "../scheduler/pool-wait.js";
import { YIELD_REMAINDER_MS } from "../scheduler/yields.js";
import { shellWord, timeText } from "../text.js";
import type { CheckMoment } from "../types/check-groups.js";
import type { NotRunReason } from "../types/not-run.js";
import { isSlowLane } from "../types/runner.js";
import { isGroupLane, laneGroup } from "../types/scheduler.js";
import type { BatchPlace, PoolWait, Standing, TierYield } from "../types/standing.js";
import { runnersHave } from "./feed-late.js";
import { onHoldText } from "./holds.js";
import { slotHoldersText } from "./slot-holders.js";
import {
  keptYieldText,
  laneText,
  noKeptYieldText,
  overrunText,
  runText,
  waitedRunText,
} from "./tier-text.js";

/*
 * Row 011-27 (011 C15 as amended 2026-10-20; `tasks/011-24/design.md`
 * section 3): what advances a test file without a verdict. One pure mapping
 * from the file's state, as the store has it, to the reason its group gives
 * and its next step: the command that advances it, or that none does and
 * why. The named class lines and the verdict line's groups read it.
 */

export type { KnownSetup, LoadNow, Standing } from "../types/standing.js";

/** A file `retry` runs once: how many of the worktree's test files are not current, what `run --all --wait` runs. */
interface Retryable {
  readonly notCurrent?: number;
}

/**
 * What advances a group of files: `retry` runs them once (`again`: a
 * one-file rerun of a running slow file after an environment failure);
 * `command` names Squeal's own (`said`: the reason already names it),
 * `shell` another tool's; `none` says why nothing runs them sooner, or
 * nothing when nothing is needed. In `text`, `{command}` stands for the
 * command in backticks, `{squeal}` for the CLI, `{it}` for "it" or "them"
 * and `{its}` for "its" or "their".
 */
export type Step =
  | {
      readonly kind: "retry";
      readonly again?: true;
      readonly note?: string;
      /** The worktree's test files not current, which `run --all --wait` runs. */
      readonly all?: number;
    }
  | { readonly kind: "command"; readonly args: string; readonly text: string; readonly said?: true }
  | { readonly kind: "shell"; readonly command: string; readonly text: string }
  | { readonly kind: "none"; readonly text: string };

export interface NextStep {
  /** The class line's reason; `{it}` for "it" or "them", `{its}` for "its" or "their". */
  readonly reason: string;
  /** The verdict line's, shorter; its command follows it unless it names `{command}`. */
  readonly short: string;
  readonly step: Step;
}

/** Whether a named wait asks: a queued file there is already moved ahead as far as it goes. */
export interface StepContext {
  readonly named: boolean;
}

const NOT_INTERRUPTED = "no command runs {it} sooner (a running tier is not interrupted)";

/** Row 011-399: the step of a file whose tier overruns. */
const SHOWS_RUN = "{command} shows its run and the run log";

/** A tier that does not yield (C4 step 5 as amended 2026-10-21, row 011-51) is waited for. */
const NOT_YIELDING =
  "no command runs {it} sooner (a running tier that does not yield is waited for)";

/**
 * A remainder's whole seconds as its line words them, never below 0: a file
 * run past its last-known duration has a negative one (row 011-103 slice 6).
 * The group id reads it too, so files whose lines read alike share one.
 */
export function remainderSeconds(remainderMs: number): number {
  return Math.max(0, Math.round(remainderMs / 1_000));
}

/** `; the tier yields`, or why it does not (C15 as amended 2026-10-21, row 011-51). */
function yieldText(tier: TierYield, what: "tier" | "run"): string {
  switch (tier.kind) {
    case "yields":
      return `; the ${what} yields`;
    case "remainder":
      return `; the ${what} does not yield: its estimated remainder was ${remainderSeconds(tier.remainderMs)} s, not over ${YIELD_REMAINDER_MS / 1_000} s`;
    case "overrun":
      return `; the ${what} has run past its estimate and yields at ${timeText(tier.yieldsAt)}, ${YIELD_REMAINDER_MS / 1_000} s past it`;
    case "cut":
      return `; the ${what} does not yield: it holds a file a yield already cut at its key`;
    case "turn":
      return `; the ${what} does not yield: it is the backlog's turn`;
    case "runner":
      return `; the ${what} does not yield: its runner runs each tier to its end`;
    case "named":
      return `; the ${what} does not yield: it runs a file this wait or an earlier one selected`;
  }
}

/**
 * A named wait's step behind a tier whose yield is known: nothing while it
 * yields, or when the reason names the bound it yields at (row 011-107).
 */
function yieldStep(tier: TierYield): Step {
  const bounded = tier.kind === "yields" || tier.kind === "overrun";
  return { kind: "none", text: bounded ? "" : NOT_YIELDING };
}

/** `retry` runs it once; above `PATHS_IN_COMMAND` files the step names the full-suite run too. */
function retry(s: Retryable, note = ""): Step {
  return {
    kind: "retry",
    ...(note === "" ? {} : { note }),
    ...(s.notCurrent === undefined ? {} : { all: s.notCurrent }),
  };
}

/** Design 011-24 section 3's table, one row a state. */
export function nextStep(s: Standing, context: StepContext = { named: true }): NextStep {
  switch (s.kind) {
    case "no-daemon": {
      const since = s.since === null ? "" : ` since ${new Date(s.since).toISOString()}`;
      const reason = `no daemon has validated${since}; results are as of revision ${s.revision}`;
      return same(reason, { kind: "command", args: "start", text: "{command} starts one" });
    }
    case "unlisted":
      // None needed: the reason gives the bound; a named wait already waits, status names the wait.
      return same(
        unlistedText(s),
        context.named
          ? { kind: "none", text: "" }
          : { kind: "command", args: "status --wait 60000", text: "{command} waits for it" },
      );
    case "stale": {
      const last = s.verdict === null ? "ran" : LAST[s.verdict];
      return {
        reason: `last ${last} at other inputs, nothing queued {it}${lookupOnly(s.lookupOnly)}`,
        short: "stale, nothing queued {it}",
        step: retry(s),
      };
    }
    case "never-run":
      return {
        reason: `never run at {its} inputs, nothing queued {it}${lookupOnly(s.lookupOnly)}`,
        short: "never run, nothing queued {it}",
        step: retry(s),
      };
    case "timed-out": {
      const busy = s.load !== null && s.load.oneMinute !== null && s.load.oneMinute >= s.load.cpus;
      const note =
        busy && s.load !== null
          ? ` (${loadText(s.load)} now: under that load {it} may time out again)`
          : "";
      return {
        reason: `${s.reason}; Squeal does not run {it} again at these inputs by itself`,
        short: s.reason,
        step: retry(s, note),
      };
    }
    case "no-result":
      return { reason: s.reason, short: "no result at its inputs", step: retry(s) };
    case "setup-failed":
      return {
        reason: "its project's global setup failed",
        short: "its project's global setup failed",
        step: {
          kind: "command",
          args: "run --all --wait",
          text: "the next edit or {command} starts the runner again",
        },
      };
    case "runner":
      return runnerStep(s.reason, s.notRun);
    case "no-install":
      return same(
        "no dependencies are installed in this worktree",
        s.command === null
          ? { kind: "none", text: "a daemon runs {it} once the dependencies are installed" }
          : { kind: "shell", command: s.command, text: "{command} installs them" },
      );
    case "running":
      return runningStep(s, context);
    case "queued":
      return keptOnQueued(s, queuedStep(s, context));
    case "asked":
      // Row 011-207 (C15): the wait's own request, which the daemon takes at its next pass.
      return same("run asked by this wait; the daemon has not queued {it} yet", {
        kind: "none",
        text: "",
      });
    case "claim": {
      const until = s.until === null ? "" : `, at most until ${timeText(s.until)}`;
      return same(`waiting for ${s.worktree}'s run of its key${until}`, {
        kind: "none",
        text: "its result is shared here when that run stores it",
      });
    }
    case "slow":
      return s.group === undefined ? slowStep(s) : groupStep(s.group);
    case "on-hold":
      // Row 011-73 (C9, C15): only git ends a merge hold; `squeal start` ends a command's.
      return same(
        `queued, ${onHoldText(s.hold)}`,
        s.hold.cause === "merge"
          ? { kind: "none", text: "none of Squeal's commands advances {it}" }
          : { kind: "command", args: "start", text: "{command} ends the hold" },
      );
    case "remote-unbound":
      // Spec 026 D21.4, D29.2 (row 026-70): the stack's lease wait or no-pool state holds it.
      return same(`queued, not started: ${s.reason}`, { kind: "none", text: "" });
    case "checkpoint":
      return same("a checkpoint in progress", {
        kind: "command",
        args: "run --all --wait",
        text: "{command} waits for it",
      });
  }
}

/**
 * A file whose runner call failed: the next edit or `run --all` calls the
 * runner again. Row 026-58 (#333): a lost remote refused its planning; the
 * file keeps its key, and `retry` asks the remote again (the scheduler's
 * outage recovery), never running it here.
 */
function runnerStep(reason: string, notRun?: NotRunReason): NextStep {
  const outage = notRun === undefined ? null : outageOf(notRun);
  // Row 026-74 (decision 5; proposed row 026-76): `not connected` stays out of `retry`.
  const lostRemote = outage !== null && outage.state !== "not connected";
  if (lostRemote) {
    return {
      reason,
      short: 'left unknown by a lost remote (whenLost "not-run")',
      step: { kind: "retry", note: ", asking the remote again: while it is lost nothing runs" },
    };
  }
  return {
    reason,
    short: "no key, a runner call failed",
    step: {
      kind: "command",
      args: "run --all --wait",
      text: "the next edit or {command} calls the runner again",
    },
  };
}

/** A slow file queued for the slow tier (004 D2, D8). */
function slowStep(s: Extract<Standing, { kind: "slow" }>): NextStep {
  const when = s.pausesOnly === true ? "when the agent pauses" : "after the fast tests";
  // Row 011-58 (gh-58): while the daemon waits for the slow slot, who holds it.
  const slot = s.slot === undefined ? "" : `; slow slot: ${slotHoldersText(s.slot)}`;
  const reason = `slow, run ${when} or on {command}${slot}`;
  return {
    reason,
    // Under `slow.trigger: "idle"` the verdict line keeps when it runs (004-80).
    short: s.pausesOnly === true ? reason : "slow",
    step: { kind: "command", args: "run --slow", text: "", said: true },
  };
}

/**
 * When a configured group's queued files run, by its moment, as its status
 * line says (D1, D6): a `manual` group's only on `squeal run <group>` (row 019-47).
 */
const GROUP_RUNS: Readonly<Record<CheckMoment, string>> = {
  edit: "run after each edit or on {command}",
  pause: "run when the agent pauses or on {command}",
  stop: "run when the agent pauses or on {command}",
  commit: "run at each commit or on {command}",
  manual: "waits for {command}",
};

/**
 * Row 019-25 (spec 019 D6): a configured group's queued file, by its group,
 * when its moment runs it and `squeal run <group>`, never as a slow file.
 * The verdict line keeps the moment when it is not `edit`, as a slow file's
 * keeps "when the agent pauses" under `slow.trigger: "idle"` (004-80).
 */
function groupStep(group: { readonly name: string; readonly at: CheckMoment }): NextStep {
  const reason = `in the ${group.name} group, ${GROUP_RUNS[group.at]}`;
  return {
    reason,
    short: group.at === "edit" ? `in the ${group.name} group` : reason,
    step: { kind: "command", args: `run ${group.name}`, text: "", said: true },
  };
}

const LAST = { pass: "passed", fail: "failed", skip: "skipped" } as const;

function same(reason: string, step: Step): NextStep {
  return { reason, short: reason, step };
}

function lookupOnly(on: boolean): string {
  return on ? " (the baseline is lookup-only)" : "";
}

/**
 * `Vitest has not listed revision 5's test files yet; it waits for the run in flight (…), …`.
 * Row 011-311: the runner is named, "the test runner" when the standing names none, never
 * "the runner part". Row 011-398 (gh-181): the run in flight and the bound on each call,
 * which a call waits out only behind that run, are said only while one is open in the
 * file's lane or yields; with none, that no tier starts until the listing ends (C4).
 */
function unlistedText(s: Extract<Standing, { kind: "unlisted" }>): string {
  const listed = `${runnersHave(s.runners, false)} not listed revision ${s.revision}'s test files yet`;
  // A yield is a run's: one published with no open run read is still in flight.
  if (s.run === undefined && s.yields === undefined) {
    return `${listed}; no tier starts until the listing ends`;
  }
  // Row 011-209: the run it waits for, its lane, start and ended count, when one is read.
  const run = s.run === undefined ? "" : ` (${waitedRunText(s.run)})`;
  const bound = `each of its calls bounded at ${Math.ceil(s.callBoundMs / 1_000)} s`;
  const yielded = s.yields === undefined ? "" : yieldText(s.yields, "run");
  return `${listed}; it waits for the run in flight${run}, ${bound}${yielded}`;
}

/** Row 011-209 (F2, F3): a queued line names the last yield in its lane; the verdict line does not. */
function keptOnQueued(s: Extract<Standing, { kind: "queued" }>, step: NextStep): NextStep {
  if (s.lastYield === undefined) return step;
  return { ...step, reason: `${step.reason}${keptYieldText(s.lastYield)}` };
}

/** `waiting for CPU since …: the host is busy (…); the daemon asks again every 2 s` (rows 011-309, 026-94). */
function poolWaitText(pool: PoolWait): string {
  return `waiting for CPU since ${timeText(pool.since)}: the host is busy (${gateText(pool)}); ${ASKS_AGAIN}`;
}

function runningStep(s: Extract<Standing, { kind: "running" }>, context: StepContext): NextStep {
  const several = s.files !== undefined && s.files > 1;
  // Row 026-94: a returning run waiting for CPU carries the wait clause after its tier words.
  const pool = s.pool === undefined ? "" : `; back from the remote, ${poolWaitText(s.pool)}`;
  const where = `${runText(s.lane, s.since, s.files, s.ended)}${batchText(s.batch)}${pool}`;
  // Row 011-209 (F2, rule C): the last yield in its lane, or that none from before the daemon is kept.
  const kept =
    s.lastYield !== undefined
      ? keptYieldText(s.lastYield)
      : context.named && s.yieldsSince !== undefined
        ? noKeptYieldText(s.yieldsSince)
        : "";
  // Row 011-399 (gh-233): its tier overruns; it may be hung, and the command shows its run.
  if (s.overrun !== undefined) {
    const over = `${where}${overrunText(s.overrun)}`;
    const args = `why ${shellWord(s.overrun.path)}`;
    return {
      reason: `${over}${kept}`,
      short: over,
      step: { kind: "command", args, text: SHOWS_RUN },
    };
  }
  // Row 019-16: a group lane's tier is waited for as a slow one, unless its daemon published a
  // yield standing for it (a `normal` group's tier is an edit's kind, 019-10 decision 5).
  if (isSlowLane(s.lane) || (isGroupLane(s.lane) && s.yields === undefined)) {
    // gh-46: what a slow pass's global setup started is not held; one file reruns on its own.
    const pass = isSlowLane(s.lane) ? "slow" : laneGroup(s.lane);
    const setup =
      s.setup === undefined
        ? ""
        : `; its project's global setup${s.setup.file === "" ? "" : ` (${s.setup.file})`} ran once when this ${pass} pass started, and Squeal does not hold what it started, so another run of that project meanwhile may replace it`;
    return {
      reason: `${where}${setup}${kept}`,
      short: where,
      step: { kind: "retry", again: true },
    };
  }
  // Row 011-209 (issue-91 F1): the tier's yield standing, as the queued line behind it reads it.
  if (s.yields !== undefined) {
    const yielded = `${where}${yieldText(s.yields, several ? "tier" : "run")}`;
    return { reason: `${yielded}${kept}`, short: yielded, step: yieldStep(s.yields) };
  }
  return {
    reason: `${where}${kept}`,
    short: where,
    step: { kind: "none", text: several ? NOT_INTERRUPTED : "" },
  };
}

function queuedStep(s: Extract<Standing, { kind: "queued" }>, context: StepContext): NextStep {
  const promoted = s.promoted === true;
  const batch = batchText(s.batch);
  if (s.behind === null) {
    if (promoted) return same(`queued, promoted${batch}`, { kind: "none", text: "" });
    if (s.quietUntil !== undefined) {
      // Row 011-82: C4 step 5's wait for quiet after an edit or a revision cancelled the backlog;
      // row 011-153: its wait before an edit's catch-up, restarted only by catch-up (row 011-495).
      const why =
        s.quietCatchUp === true
          ? "120 s after the last edit that queued catch-up of it"
          : "20 s after the last edit that queued a file of it, since an edit cancelled its backlog tier";
      return same(
        `queued: the ${laneText(s.lane)} lane waits for quiet until ${timeText(s.quietUntil)}, ${why}`,
        { kind: "command", args: "run --all", text: "{command} ends the wait" },
      );
    }
    // Row 011-309 (C15 as amended 2026-11-07): the pool refused its lane's tier.
    if (s.pool !== undefined) {
      return same(`queued, ${poolWaitText(s.pool)}`, { kind: "none", text: "" });
    }
    return {
      reason: "queued; no run is open and nothing recorded holds {it}",
      short: "queued, nothing recorded holds {it}",
      step: {
        kind: "none",
        text: "the store records no reason the daemon has not taken {it} (`{squeal} status --json` lists each file's state)",
      },
    };
  }
  const of =
    s.files === undefined ? "" : ` of ${s.files === 1 ? "1 test file" : `${s.files} test files`}`;
  const tier = `behind the ${laneText(s.lane)} tier${of} running since ${timeText(s.behind)}`;
  const reason = promoted ? `queued, promoted${batch}, ${tier}` : `queued ${tier}`;
  if (s.yields !== undefined) {
    const yielded = yieldText(s.yields, "tier");
    return same(`${reason}${yielded}`, context.named ? yieldStep(s.yields) : retryLater());
  }
  return same(reason, context.named ? { kind: "none", text: NOT_INTERRUPTED } : retryLater());
}

/**
 * Row 011-268 (C15 as amended 2026-10-29): `, in batch 2 of 3 (4 files),
 * after batch 1`, or while its tier runs `, in batch 1 of 3 (55 files),
 * its tier estimated to end at 10:02:17`. Empty outside a batch, and for
 * the only batch while its tier has not started: the line says no more
 * than `promoted` then.
 */
export function batchText(batch: BatchPlace | undefined): string {
  if (batch === undefined || (batch.of === 1 && batch.estimatedEnd === null)) return "";
  const files = batch.files === 1 ? "1 file" : `${batch.files} files`;
  const end =
    batch.estimatedEnd !== null
      ? `, its tier estimated to end at ${timeText(batch.estimatedEnd)}`
      : batch.position > 1
        ? `, after batch ${batch.position - 1}`
        : ", its tier not started yet";
  return `, in batch ${batch.position} of ${batch.of} (${files})${end}`;
}

/** Outside a named wait, `status --wait` names a file to move it ahead. */
function retryLater(): Step {
  return {
    kind: "command",
    args: "status --wait 60000 <test file>",
    text: "{command} moves a named one ahead when that tier ends",
  };
}
