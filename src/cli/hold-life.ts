import { randomUUID } from "node:crypto";
import { setTimeout as sleep } from "node:timers/promises";
import { findWorktreeRoot } from "../core/fs/git-layout.js";
import { COMMAND_HOLD_MAX_MS, processIdentity } from "../core/scheduler/command-hold.js";
import {
  addCommandHold,
  type CommandPlacement,
  removeCommandHold,
  setCommandHoldChild,
  setCommandHoldPlacement,
} from "../core/scheduler/hold-rows.js";
import type { AbsolutePath, WorktreeId } from "../core/types/common.js";
import type { DaemonRequest, DaemonResponse } from "../core/types/daemon.js";
import type { Store } from "../core/types/store.js";
import { askDaemon, daemonSocket } from "./daemon-access.js";
import { durationMs } from "./failures.js";
import { type NotRun, runChild } from "./held-process.js";
import type { PermitDeps } from "./local-permit.js";
import type { CliIo } from "./main.js";
import {
  type NotWritten,
  type WriteWithinOptions,
  type Written,
  writeWithin,
} from "./store-writes.js";

/*
 * Spec 030 D1 (row 030-04): the hold lifecycle `squeal hold` and `squeal
 * exec` share (row 011-74, spec 011 C9): parse `[--max <d>] -- <command>`,
 * add the `commandHold` entry, ask the daemon to hold, run a command here
 * with the inherited stdio and forwarded signals, remove the entry and ask
 * the daemon to resume.
 */

/** How long the wrapper waits for the tiers the hold cancels before it starts the command. */
export const HOLD_WAIT_MS = 3_000;

/**
 * Spec 021 D1: the wrapper's own failure, the code `env`, `nice` and
 * `timeout` exit with when they did not start the command: the store refused
 * its entry, busy past the bound or for any other reason, so the command did
 * not run (review 0.1.434 B1). Spec 030 D1.4: also a remote refusal and a
 * local permit wait past its bound.
 */
export const HOLD_NOT_STARTED = 125;

export type Ask = (root: AbsolutePath, request: DaemonRequest) => Promise<DaemonResponse | null>;

export interface HoldDeps {
  /** One request to the worktree's daemon; `null` when none listens. Default the socket's. */
  readonly ask?: Ask;
  readonly holdWaitMs?: number;
  /** How long each write asks a busy store again. Default `BUSY_BOUND_MS`. */
  readonly busyBoundMs?: number;
  /** Spec 030 D5: the host pool the local command takes its permit from. Default the user's. */
  readonly permits?: PermitDeps;
}

export interface Parsed {
  readonly maxMs: number;
  readonly command: readonly [string, ...string[]];
}

/** The options before `--`, or before the first argument that is not one, then the command. */
export function parseHeld(args: readonly string[]): Parsed | string {
  let maxMs = COMMAND_HOLD_MAX_MS;
  let i = 0;
  for (; i < args.length; i++) {
    const arg = args[i] as string;
    if (arg === "--") {
      i += 1;
      break;
    }
    if (arg === "--max" || arg.startsWith("--max=")) {
      const text = arg === "--max" ? (args[++i] ?? "") : arg.slice("--max=".length);
      const ms = durationMs(text);
      if (ms === null || ms === 0) {
        return `--max takes a duration such as 90s, 30m, 2h or 1d, not "${text}"`;
      }
      maxMs = ms;
    } else if (arg.startsWith("-")) return `unexpected argument "${arg}"`;
    else break;
  }
  const [program, ...rest] = args.slice(i);
  if (program === undefined) return "expected a command to run";
  return { maxMs, command: [program, ...rest] };
}

export interface Begun {
  readonly token: string;
  readonly since: number;
  readonly until: number;
  readonly command: string;
}

/** One wrapper's hold: where it runs, its entry when it has one, and how it reaches the store and daemon. */
export interface Session {
  /** `hold` or `exec`: the word its lines start with. */
  readonly name: string;
  readonly io: CliIo;
  readonly cwd: string;
  readonly root: AbsolutePath | null;
  /** The entry; `null` when nothing is on hold (no worktree, no store). */
  readonly held: Begun | null;
  readonly ask: Ask;
  readonly bound: WriteWithinOptions;
  readonly command: Parsed["command"];
}

export type Opened =
  | { readonly session: Session }
  /** No entry: the command runs, and `why` says why nothing is on hold. */
  | { readonly session: Session; readonly none: string }
  | { readonly refused: number };

/**
 * Adds the entry, its placement `local` when given. Without a store, which a
 * hold never creates, the session holds nothing and says why; a store that
 * refused the entry, busy past the bound or for another reason, refuses the
 * command (`HOLD_NOT_STARTED`).
 */
export async function openHold(
  name: string,
  parsed: Parsed,
  io: CliIo,
  deps: HoldDeps,
  placement?: CommandPlacement,
): Promise<Opened> {
  const cwd = io.cwd ?? process.cwd();
  const ask: Ask =
    deps.ask ?? ((root, request) => daemonSocket(root).then((s) => askDaemon(s, request)));
  const now = io.now ?? Date.now;
  const bound = { boundMs: deps.busyBoundMs };
  const root = findWorktreeRoot(cwd);
  const begun =
    root === null
      ? ({ not: "none", why: `${cwd} is not inside a git worktree` } as const)
      : await begin(root, parsed, now(), bound, placement);
  const base = { name, io, cwd, root, ask, bound, command: parsed.command };
  if (!("not" in begun)) return { session: { ...base, held: begun } };
  if (begun.not !== "none") {
    const command = parsed.command.join(" ");
    const again = begun.not === "busy" ? "; run it again" : "";
    io.stderr(
      `squeal ${name}: nothing is on hold and \`${command}\` did not start: ${begun.why}${again}\n`,
    );
    return { refused: HOLD_NOT_STARTED };
  }
  return { session: { ...base, held: null }, none: begun.why };
}

async function begin(
  root: AbsolutePath,
  parsed: Parsed,
  since: number,
  bound: WriteWithinOptions,
  placement: CommandPlacement | undefined,
): Promise<Begun | NotWritten> {
  const held = {
    token: randomUUID(),
    since,
    until: since + parsed.maxMs,
    command: parsed.command.join(" "),
  };
  const wrapper = processIdentity(process.pid);
  const entry = {
    ...held,
    wrapper,
    child: null,
    ...(placement === undefined ? {} : { placement }),
  };
  const added = await withStore(root, (store, id) => addCommandHold(store, id, entry), bound);
  return "not" in added ? added : held;
}

/** What the daemon made of `hold`. */
export type DaemonHold =
  /** No daemon listens: the next one starts on hold. */
  | { readonly state: "none" }
  | { readonly state: "held" }
  /** It did not answer in time, or refused: `why`. */
  | { readonly state: "failed"; readonly why: string };

/**
 * Asks the daemon to hold, then for the tiers it cancelled, at most `waitMs`
 * in all.
 */
export async function holdDaemon(session: Session, waitMs: number): Promise<DaemonHold> {
  const { root, ask } = session;
  if (root === null) return { state: "none" };
  const deadline = performance.now() + waitMs;
  const answer = await ask(root, { type: "hold" }).catch((error: unknown) => String(error));
  if (answer === null) return { state: "none" };
  if (typeof answer === "string" || !answer.ok) {
    return { state: "failed", why: typeof answer === "string" ? answer : answer.error };
  }
  if (answer.type !== "hold") return { state: "held" };
  for (let state = answer; !state.settled && performance.now() < deadline; ) {
    await sleep(50);
    const next = await ask(root, { type: "hold-status", requestId: answer.requestId }).catch(
      () => null,
    );
    if (next === null || !next.ok || next.type !== "hold") break;
    state = next;
  }
  return { state: "held" };
}

/** What a start line adds for a daemon that did not hold. */
export function daemonHoldText(told: DaemonHold): string {
  return told.state === "failed"
    ? `; the running daemon did not take the hold (${told.why}), so its tiers run on`
    : "";
}

/** The hold's end as a start line states it: `until 14:02:11 (3 h)`. */
export function untilText(held: Begun, bound: (ms: number) => string): string {
  const until = new Date(held.until).toTimeString().slice(0, 8);
  return `until ${until} (${bound(held.until - held.since)})`;
}

/** Records where the command runs (spec 030 D6.2); a failure is said, the command runs on. */
export async function recordPlacement(
  session: Session,
  placement: CommandPlacement,
): Promise<void> {
  const { root, held } = session;
  if (root === null || held === null) return;
  const set = await withStore(
    root,
    (store, id) => setCommandHoldPlacement(store, id, held.token, placement),
    session.bound,
  );
  if ("not" in set) {
    session.io.stderr(
      `squeal ${session.name}: could not record where the command runs: ${set.why}\n`,
    );
  }
}

/**
 * Removes the entry, then asks the daemon to resume when this removal was
 * the one that ended it. An entry it cannot remove is said: the daemon's
 * heartbeat removes it once the command is gone.
 */
export async function closeHold(session: Session): Promise<void> {
  const { root, held, io } = session;
  if (root === null || held === null) return;
  const left = await withStore(
    root,
    (store, id) => removeCommandHold(store, id, held.token),
    session.bound,
  );
  if ("not" in left) {
    io.stderr(
      `squeal ${session.name}: could not remove the hold: ${left.why}; the daemon removes it once \`${held.command}\` is gone\n`,
    );
  }
  // Gone already: `squeal start` or its bound ended it, and the daemon resumed then.
  else if (left.wrote !== null) await session.ask(root, { type: "resume" }).catch(() => null);
}

/**
 * Records a spawned command or SSH child's identity in its hold entry (spec
 * 021 D15, review 0.1.777 B1). Resolves once the bounded store write lands.
 */
export function recordChild(
  session: Session,
  child: { readonly pid?: number | undefined },
): Promise<void> {
  const { root, held, io } = session;
  if (root === null || held === null) return Promise.resolve();
  const identity = child.pid === undefined ? null : processIdentity(child.pid);
  return withStore(
    root,
    (store, id) => setCommandHoldChild(store, id, held.token, identity),
    session.bound,
  ).then((set) => {
    if (!("not" in set)) return;
    const why = `could not record \`${held.command}\`'s process in its hold: ${set.why}`;
    io.stderr(`squeal ${session.name}: ${why}; the hold ends with this wrapper\n`);
  });
}

/**
 * Runs the session's command here with the inherited stdio, recording its
 * process in the entry once spawned; resolves once that record landed (spec
 * 021 D15: it is async) with its code or why it could not start.
 */
export async function runHere(session: Session): Promise<number | NotRun> {
  let childSet: Promise<void> = Promise.resolve();
  const [program, ...args] = session.command;
  const ended = await runChild(program, args, { cwd: session.cwd, stdio: "inherit" }, (child) => {
    childSet = recordChild(session, child);
  });
  await childSet;
  return ended;
}

/**
 * `writeWithin` (spec 021 D1, D15): `fn` over the worktree's store, closed
 * after, through the serving daemon or asked again while it is busy. A hold
 * never creates a store; a write that threw says so in the words of
 * `nothing is on hold`.
 */
export async function withStore<T>(
  root: AbsolutePath,
  fn: (store: Store, id: WorktreeId) => T,
  options: WriteWithinOptions,
): Promise<Written<T>> {
  const written = await writeWithin(root, fn, options);
  if (!("not" in written) || written.not !== "failed") return written;
  return { not: "failed", why: `its Squeal store could not be written (${written.why})` };
}
