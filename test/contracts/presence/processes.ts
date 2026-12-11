import { type ChildProcess, spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

/*
 * Row 032-12: the real processes a start mark names. `marks.ts` reads
 * `/proc/<pid>/stat` through `lifeOf` with no injection point, so the
 * generator starts children in each state and the golden records only what
 * the reader classified: a fake pid with that state (`FakeProcess`). Every
 * child is killed and reaped by `stop`.
 */

/** A process state a start mark may name. `dead`: its pid is free. */
export type ProcessKind = "alive" | "stopped" | "zombie" | "dead";

/** What `lifeOf` reads of one process, as the golden records it. */
export interface FakeProcess {
  readonly state: string;
  readonly start: number;
  readonly flags: number;
}

/** The fake pid every golden start mark names, and its start time. */
export const FAKE_PID = 4242;
export const FAKE_START = 1000;

/** The fake process the golden records for `kind`; `null` for a free pid. */
export function fakeProcess(kind: ProcessKind): FakeProcess | null {
  const state = { alive: "S", stopped: "T", zombie: "Z", dead: null }[kind];
  return state === null ? null : { state, start: FAKE_START, flags: 0 };
}

interface Stat {
  readonly state: string;
  readonly start: number;
}

function statOf(pid: number): Stat | null {
  try {
    const text = readFileSync(`/proc/${pid}/stat`, "latin1");
    const fields = text.slice(text.lastIndexOf(")") + 2).split(" ");
    return { state: fields[0] ?? "", start: Number(fields[19]) };
  } catch {
    return null;
  }
}

async function until<T>(read: () => T | null, what: string): Promise<T> {
  for (let i = 0; i < 500; i++) {
    const value = read();
    if (value !== null) return value;
    await sleep(10);
  }
  throw new Error(`presence contract: ${what} never came`);
}

function exited(child: ChildProcess): Promise<void> {
  if (child.exitCode !== null || child.signalCode !== null) return Promise.resolve();
  return new Promise((resolve) => child.once("exit", () => resolve()));
}

/** One real process per kind, and their real pids and start times. */
export interface RealProcesses {
  /** The real pid and start time standing for `kind`. */
  readonly of: (kind: ProcessKind) => { readonly pid: number; readonly start: number };
  /** Kills and reaps every child. */
  readonly stop: () => Promise<void>;
}

/**
 * Starts a sleeping child, a stopped one, a zombie (a child of `sh` that
 * `exec sleep` never waits for) and a reaped one whose pid is then free.
 */
export async function startProcesses(): Promise<RealProcesses> {
  const children: ChildProcess[] = [];
  const child = (command: string, args: string[]) => {
    const c = spawn(command, args, { stdio: ["ignore", "pipe", "ignore"] });
    children.push(c);
    return c;
  };
  try {
    const alive = child("sleep", ["600"]);
    const stopped = child("sleep", ["600"]);
    stopped.kill("SIGSTOP");
    const parent = child("sh", ["-c", "sleep 0 & echo $!; exec sleep 600"]);
    let out = "";
    parent.stdout?.on("data", (chunk: Buffer) => {
      out += chunk.toString();
    });
    const zombie = await until(() => (out.includes("\n") ? Number(out.trim()) : null), "the pid");
    const gone = child("sleep", ["0"]);
    await exited(gone);
    const pids: Record<ProcessKind, number> = {
      alive: alive.pid ?? 0,
      stopped: stopped.pid ?? 0,
      zombie,
      dead: gone.pid ?? 0,
    };
    const want: Record<ProcessKind, string | null> = {
      alive: "S",
      stopped: "T",
      zombie: "Z",
      dead: null,
    };
    const stats = {} as Record<ProcessKind, Stat | null>;
    for (const kind of Object.keys(pids) as ProcessKind[]) {
      const state = want[kind];
      stats[kind] =
        state === null
          ? statOf(pids[kind])
          : await until(() => {
              const stat = statOf(pids[kind]);
              return stat?.state === state ? stat : null;
            }, `${kind} process state ${state}`);
    }
    if (stats.dead !== null) throw new Error("presence contract: the reaped pid is in use again");
    return {
      of: (kind) => ({ pid: pids[kind], start: stats[kind]?.start ?? 0 }),
      stop: () => stopAll(children),
    };
  } catch (error) {
    await stopAll(children);
    throw error;
  }
}

async function stopAll(children: readonly ChildProcess[]): Promise<void> {
  for (const c of children) {
    c.kill("SIGKILL");
    c.stdout?.destroy();
  }
  await Promise.all(children.map(exited));
}
