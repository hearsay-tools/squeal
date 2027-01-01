import type { TestFileRef } from "../types/keys.js";
import type { NodeTestProject, PolicyInputs, PytestProject } from "../types/policy.js";
import type { JestProject } from "../types/policy-jest.js";
import type { RunOptions } from "../types/runner.js";
import { KINDS, type RunnerKind } from "../types/runner-kinds.js";
import type { WireCoverageRun } from "./coverage-wire.js";

/*
 * Spec 021 D6 (row 021-11): the runner host's protocol. One JSON object per
 * line, in both directions, each after `MARKER`, so output a library writes
 * to the host's stdout is never read as a message. A frame may follow such
 * output on its line, when that lacked a newline (review 0.1.434 S1). The daemon
 * sends requests, each with an `id` its one reply names, and notices
 * without one. The host sends replies and events.
 */

/** Compared at `start`: a host of another protocol or Squeal version is refused. */
export const RUNNER_HOST_PROTOCOL = 1;

/** What every protocol line starts with. JSON escapes U+0001 in strings, so no value holds it. */
export const MARKER = "\u0001squeal-runner-host ";

/** The runners a host builds (spec 021 D8: Vitest first; node:test and pytest, row 021-12; Jest, spec 028 D6). */
export const HOST_RUNNERS = KINDS;
export type HostRunner = RunnerKind;

/** The requests a host answers, each once. */
export type HostMethod =
  | "start"
  | "invalidate"
  | "recheck"
  | "affected"
  | "closure"
  | "enumerate"
  | "testFiles"
  | "globalSetups"
  | "environment"
  | "run"
  | "cancel"
  | "close"
  // Spec 021 D10 (row 021-13): a remote host's tree (`remote/tree-wire.ts`), answered before `start`.
  // Spec 026 D16.4 (row 026-47): `tree`'s second argument names its owner (`remote/tree-owner.ts`).
  | "tree"
  | "write"
  | "blobs"
  | "install"
  // Spec 026 D13.1 (row 026-35): the project's `remote.setup` script, before `install` (`remote/remote-setup.ts`).
  | "setup"
  // Spec 021 D11 (row 021-14): the host's own Node, platform, install and allow-listed variables.
  | "coreEnvironment"
  // Spec 021 D18 (row 021-21): a look at the remote machine's permit pool (`remote/admission.ts`).
  | "admit"
  // Spec 030 D3, D4 (row 030-03): a `squeal exec` command's tree, before and after it; its `PATH`.
  | "markDirty"
  | "sweepDirty"
  | "envPath";

export interface HostRequest {
  readonly id: number;
  readonly m: HostMethod;
  readonly a: readonly unknown[];
}

/**
 * A message of the daemon that takes no reply: the policy values the
 * adapter's options read (`policy`), or the end of `beforeForce` for the run
 * of request `a[0]` (`forced`).
 */
export type HostNotice =
  | { readonly m: "policy"; readonly a: readonly [HostPolicy] }
  | { readonly m: "forced"; readonly a: readonly [number] };

/** What the daemon sends. */
export type DaemonMessage = HostRequest | HostNotice;

/** A failed request: the error's message; `ends` when the host can answer no more after it. */
export interface HostError {
  readonly message: string;
  readonly ends?: true;
}

/** An error after which the host answers no request: the daemon counts the host lost. */
export class HostEnds extends Error {}

export type HostReply =
  | { readonly id: number; readonly r: unknown }
  | { readonly id: number; readonly e: HostError };

/** What a host tells the daemon without a request. */
export type HostEvent =
  /** A note; with a `topic`, it replaces that topic's earlier ones in status. */
  | { readonly ev: "note"; readonly text: string; readonly topic?: string }
  | { readonly ev: "optimizer"; readonly projects: readonly string[] }
  | { readonly ev: "values"; readonly values: HostValues }
  | { readonly ev: "fileEnded"; readonly run: number; readonly testFile: TestFileRef }
  /** `RunOptions.beforeForce` of request `run`; the host waits for the daemon's `forced`. */
  | {
      readonly ev: "beforeForce";
      readonly run: number;
      readonly env: Readonly<Record<string, unknown>>;
    }
  | { readonly ev: "coverage"; readonly run: WireCoverageRun }
  /** Spec 021 D13 (row 021-14): run `run` is still in flight; asked for by `RemoteRunOptions.alive`. */
  | { readonly ev: "alive"; readonly run: number };

/** What the host sends. */
export type HostMessage = HostReply | HostEvent;

/**
 * The policy values the adapter's options read as functions in the daemon
 * (`observe`, `exclude`, `excludeProjects`, coverage's `enabled` and
 * `children`). The daemon sends them again before a request once they change.
 */
export interface HostPolicy {
  /** Policy `observe.runtimeInputs`: Vitest's and Jest's (spec 028 D3) runs carry the recorder. */
  readonly observe: boolean;
  readonly exclude: readonly string[];
  readonly excludeProjects: readonly string[];
  readonly coverage: boolean;
  readonly coverageChildren: boolean;
  /** node:test, pytest and Jest (row 021-12): policy `runner.tierSize`, processes at once per run. */
  readonly tierSize?: number;
  /** node:test (row 021-12): policy `inputs`. */
  readonly inputs?: PolicyInputs;
}

/** Row 032-1360: files that the configuration read and then changed itself, in loads one after another. */
export interface HostLoads {
  /** A digest of the configuration's own files. */
  readonly config: string;
  /** By path: what the last load left there for each kind of call, and how many did so in a row. */
  readonly files: Readonly<
    Record<string, { readonly left: Readonly<Record<string, string>>; readonly times: number }>
  >;
  /** Files that change soon after each load. Only from a process that replaced one. */
  readonly late?: HostLate;
}

/** One load, for the next one to tell what has changed since. */
export interface HostLate {
  /** When it began and ended, by this machine's clock. */
  readonly from: number;
  readonly end: number;
  /** A digest of what it found where there was no file. */
  readonly rest: string;
  /** By path: the blob id that it read, and how many loads in a row found the file changed soon after the one before. */
  readonly files: Readonly<Record<string, { readonly read: string; readonly times: number }>>;
}

/** Row 032-1360: what the daemon kept of the Vitest host that this one replaces. */
export interface HostBefore {
  /** It asked for a new one from its start (`HostValues.restartHost`). */
  readonly moved?: true;
  /** Its `HostValues.loads`. */
  readonly loads?: HostLoads;
}

/** The adapter's options that are data, given once at `start`. */
export interface HostAdapterOptions {
  /** The daemon's mark of the instance's lane for its workers (001 D12). */
  readonly childEnv: Readonly<Record<string, string>>;
  readonly maxWorkers?: number;
  /** Vitest: this host replaces one, as a file had moved that its configuration read. */
  readonly before?: HostBefore;
  /** Squeal's coverage provider and the temp directory its payloads go to; absent, no coverage. */
  readonly coverage?: { readonly provider: string; readonly tempDir: string };
  /** node:test's, pytest's and Jest's options that are data (row 021-12); absent for Vitest. */
  readonly process?: ProcessHostOptions;
}

/** A node:test, pytest or Jest adapter's options that are data, given once at `start` (row 021-12). */
export interface ProcessHostOptions {
  /** The `nodeTest`, `pytest` or `jest` entry the adapter runs. */
  readonly project: NodeTestProject | PytestProject | JestProject;
  /** Spec 001 D10: the daemon's temp directory, every child's `TMPDIR`; absent, the host's. */
  readonly tempDir?: string;
  /** pytest: its cache and bytecode directory; Jest: its wrapper config and transform cache (spec 028 D4.1). Both under Squeal's state directory. */
  readonly cacheDir?: string;
  /** node:test: its runs take coverage while the policy's `coverage` says so; absent, never. */
  readonly coverage?: true;
  /** pytest: the latest stored note of each topic its `latestNote` reads, at the start. */
  readonly latestNotes?: Readonly<Record<string, string>>;
}

/** `start`'s argument. */
export interface HostStart {
  readonly protocol: number;
  readonly version: string;
  readonly runner: HostRunner;
  readonly options: HostAdapterOptions;
  readonly policy: HostPolicy;
}

/** The test files a listing left out on purpose, by reason (row 032-583). */
export interface LeftOutFiles {
  /** By the policy, `vitest.exclude`. */
  readonly excluded: number;
  /** Vitest's typecheck files, which Squeal does not run. */
  readonly typecheck: number;
}

/**
 * The values the synchronous members answer from (spec 021 D6): sent in
 * `start`'s reply, and in a `values` event before any reply after which
 * they differ, such as after an instance restart.
 */
export interface HostValues {
  /** Row 032-1360: for `HostBefore.loads`. */
  readonly loads?: HostLoads;
  /** A config input moved during startup. This process cannot safely read it again. */
  readonly restartHost?: true;
  /** Row 032-1360: files that a configuration read as it was loaded, with the blob id that it did. */
  readonly readAs?: Readonly<Record<string, string | null>>;
  /** Of `readAs`, files that are no input: the configuration's own doing changed them. A change now is an edit. */
  readonly settled?: readonly string[];
  /** `omittedTestFiles()`. */
  readonly omittedTestFiles: number;
  /** Row 032-583: how many of them are left out for a reason. The Rust daemon reads the rest as gaps. */
  readonly leftOut?: LeftOutFiles;
  /** Vitest's widths (`WidthTable`); `null` for a runner without, or before a start. */
  readonly widths: unknown;
}

/** `start`'s reply. */
export interface HostStarted {
  readonly protocol: number;
  readonly version: string;
  /** The host's process: what the environment descriptor holds of it (spec 018 D1). */
  readonly host: {
    readonly pid: number;
    readonly nodeVersion: string;
    readonly platform: string;
    readonly arch: string;
  };
  readonly adapter: {
    readonly name: string;
    readonly adapterVersion: string;
    readonly focuses: boolean;
    /** The optional asynchronous members the adapter has, such as `recheck`. */
    readonly members: readonly ("recheck" | "globalSetups")[];
  };
  readonly values: HostValues;
  /**
   * Spec 027 D6 (row 027-05): the device and inode of the host's root, as the
   * host sees it. A container host's must equal the daemon's own `statSync`
   * of the worktree, which proves a live bind mount and never baked code.
   * Absent from a host that could not read it, or one older than 027-05.
   */
  readonly rootStat?: RootStat;
}

/** A directory's identity on its machine: `statSync`'s `dev` and `ino`. */
export interface RootStat {
  readonly dev: number;
  readonly ino: number;
}

/**
 * `run`'s options as data. `signal` and `stop` become `cancel` requests,
 * `fileEnded` an event; `beforeForce` is `true` when the daemon has one,
 * which the host calls through a `beforeForce` event and the `forced` notice.
 */
export interface WireRunOptions
  extends Omit<RunOptions, "signal" | "stop" | "fileEnded" | "beforeForce"> {
  readonly beforeForce?: true;
}

/** One protocol line for `message`. */
export function encodeLine(message: DaemonMessage | HostMessage): string {
  return `${MARKER}${JSON.stringify(message)}\n`;
}

/**
 * The frame's JSON text in `line`: what follows the marker. What precedes it
 * is someone else's output that lacked a newline. `null`: no frame.
 */
export function frameOf(line: string): string | null {
  const at = line.indexOf(MARKER);
  return at < 0 ? null : line.slice(at + MARKER.length);
}

/**
 * Splits a stream's text into lines and yields the payload of each frame
 * (`frameOf`); a line without the marker is someone else's output and is
 * skipped. A line costs time linear in its length (row 011-314): only the
 * new chunk is searched for a newline, and the unfinished line's chunks are
 * joined once, when its newline arrives.
 */
export class LineReader {
  /** The unfinished line, in the chunks it arrived in. */
  #pending: string[] = [];

  /** The protocol lines `chunk` completes, each parsed. A line that does not parse throws. */
  push(chunk: string): unknown[] {
    const messages: unknown[] = [];
    let from = 0;
    for (let end = chunk.indexOf("\n"); end >= 0; end = chunk.indexOf("\n", from)) {
      this.#pending.push(chunk.slice(from, end));
      const line = this.#pending.join("");
      this.#pending = [];
      from = end + 1;
      const frame = frameOf(line);
      if (frame !== null) messages.push(JSON.parse(frame));
    }
    if (from < chunk.length) this.#pending.push(chunk.slice(from));
    return messages;
  }
}

/**
 * The text of a thrown value, for a reply's `e`. Row 025-23: then each
 * message of its `cause` chain, after `: `, so a wrapper such as Vitest's
 * "Failed to load ..." keeps the reason under it. At most three causes, each
 * its first line cut to 300 characters, and none the text already holds.
 */
export function errorOf(cause: unknown): HostError {
  let message = cause instanceof Error ? cause.message : String(cause);
  const seen = new Set<unknown>([cause]);
  let next = cause instanceof Error ? cause.cause : undefined;
  for (let depth = 0; depth < 3 && next !== undefined && !seen.has(next); depth++) {
    seen.add(next);
    const raw = next instanceof Error ? next.message : typeof next === "string" ? next : "";
    const line = raw.trim().split("\n", 1)[0]?.trim() ?? "";
    const text = line.length > 300 ? `${line.slice(0, 299)}…` : line;
    if (text !== "" && !message.includes(text)) message += `: ${text}`;
    next = next instanceof Error ? next.cause : undefined;
  }
  return cause instanceof HostEnds ? { message, ends: true } : { message };
}
