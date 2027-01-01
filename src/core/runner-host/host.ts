import { createInterface } from "node:readline";
import type { Readable } from "node:stream";
import type { PoolLease } from "../capacity/pool.js";
import { coverageProvider } from "../code/coverage/runtime.js";
import type { CoverageRun } from "../code/coverage/types.js";
import type { RunnerAdapter, RunOptions, RunReport } from "../types/runner.js";
import { encodeCoverageRun } from "./coverage-wire.js";
import {
  type DaemonMessage,
  encodeLine,
  errorOf,
  frameOf,
  type HostMessage,
  type HostPolicy,
  type HostStart,
  type HostStarted,
  type HostValues,
  type LeftOutFiles,
  type RootStat,
  RUNNER_HOST_PROTOCOL,
  type WireRunOptions,
} from "./protocol.js";
import type { AdmitAsk, HostAdmission } from "./remote/admission.js";
import { remoteCoverage } from "./remote/coverage.js";
import { type TreeHost, treeTakenError } from "./remote/tree-host.js";
import type { TreeOwner } from "./remote/tree-owner.js";
import type { RemoteRunOptions, RemoteRunReply, TreeEntry, TreeWrite } from "./remote/tree-wire.js";
import type { RunAround } from "./workers.js";

/*
 * Spec 021 D6 (row 021-11): the host's side. It builds the adapter `start`
 * names, answers each request once, and turns the adapter's callbacks into
 * events. It never opens the store. When its input ends it stops its runs,
 * closes the adapter and returns, so the process exits (`runner-split.md`
 * Q6).
 *
 * Spec 026 D9 (row 026-13): a remote host's runs keep their coverage
 * payloads instead of sending their paths, which are of its own machine;
 * a run asked for its records (`coverageFormat`) gets them on its reply,
 * mapped here, and every payload of a run is deleted once it ends.
 *
 * Row 026-38 (#304): a remote run's reply also names the paths it proves,
 * or refuses before the run, that exist on the remote though no sync wrote
 * them (`unsynced`). The proof itself stays raw: the daemon drops what its
 * keys drop (`lane-proof.ts`).
 */

/** An adapter a host serves: a Vitest adapter also tells its widths, and why it left files out. */
export interface HostedAdapter extends RunnerAdapter {
  readonly restartHost?: boolean;
  readonly readAs?: HostValues["readAs"] | undefined;
  readonly settled?: HostValues["settled"] | undefined;
  readonly loads?: HostValues["loads"] | undefined;
  widthValues?(): unknown;
  leftOutFiles?(): LeftOutFiles;
}

/** What the adapter's options call, which the host turns into events and policy reads. */
export interface AdapterHooks {
  readonly policy: () => HostPolicy;
  readonly note: (text: string, topic?: string) => void;
  readonly optimizer: (projects: readonly string[]) => void;
  readonly coverage: (run: CoverageRun) => void;
}

export interface ServeOptions {
  /** The daemon's messages: the process's stdin. */
  readonly input: Readable;
  /** Writes one protocol line: the process's own stdout, never a library's. */
  readonly write: (line: string) => void;
  readonly build: (start: HostStart, hooks: AdapterHooks) => Promise<HostedAdapter>;
  /** This Squeal's version, compared at `start`. */
  readonly version: string;
  /** Around each run (`hostWorkers`); absent, the run alone. */
  readonly around?: RunAround;
  /**
   * Around every call that reaches the adapter, its start and close included:
   * the root as the working directory while one is in flight (`inRootWhileAnswering`).
   */
  readonly within?: <T>(call: () => Promise<T>) => Promise<T>;
  /** How long `close` and the input's end wait for the adapter to close. */
  readonly closeMs?: number;
  /**
   * Spec 021 D10 (row 021-13): the tree a remote host keeps, written by the
   * daemon's `tree`, `write` and `invalidate` messages; its runs log in its
   * own directories and send the files back. Absent, a local host: it writes
   * nothing into the root and refuses those messages.
   */
  readonly tree?: TreeHost;
  /**
   * Spec 021 D18 (row 021-21): the admission of the machine a remote host
   * runs on, which the daemon asks with `admit` before a background run.
   * Absent, a local host: the daemon's own pool admits its runs.
   */
  readonly admission?: HostAdmission;
  /**
   * Spec 027 D6 (row 027-05): the root's device and inode, read at `start`
   * for its reply's `rootStat`; `undefined` when it cannot be read. Absent,
   * the reply carries none.
   */
  readonly rootStat?: () => RootStat | undefined;
}

const CLOSE_MS = 5_000;

/** Serves the protocol until `close` or the input's end; resolves once the adapter closed. */
export async function serveRunnerHost(options: ServeOptions): Promise<void> {
  const send = (message: HostMessage) => options.write(encodeLine(message));
  const around: RunAround = options.around ?? ((_, run) => run());
  const within = options.within ?? ((call) => call());
  let adapter: HostedAdapter | null = null;
  /** The adapter `start` is building; the input's end closes it once built (review 0.1.434 B4). */
  let building: Promise<HostedAdapter> | null = null;
  let policy: HostPolicy | null = null;
  let sent = "";
  const runs = new Map<number, { signal: AbortController; stop: AbortController }>();
  const forced = new Map<number, () => void>();
  let finish: () => void = () => {};
  const finished = new Promise<void>((resolve) => {
    finish = resolve;
  });
  let ending = false;
  /** Spec 026 D9: a remote host's coverage, kept per run for its reply; its own provider no record holds. */
  const kept =
    options.tree === undefined ? null : remoteCoverage(ownPath(coverageProvider()), hostLog);

  const valuesOf = (current: HostedAdapter): HostValues => ({
    omittedTestFiles: current.traits.omittedTestFiles(),
    ...(current.leftOutFiles === undefined ? {} : { leftOut: current.leftOutFiles() }),
    widths: current.widthValues?.() ?? null,
    ...(current.restartHost ? { restartHost: true } : {}),
    ...(current.readAs === undefined ? {} : { readAs: current.readAs }),
    ...(current.settled === undefined ? {} : { settled: current.settled }),
    ...(current.loads === undefined ? {} : { loads: current.loads }),
  });
  /** A `values` event when they differ from the last sent. */
  const tellValues = () => {
    if (adapter === null) return;
    const values = valuesOf(adapter);
    const text = JSON.stringify(values);
    if (text === sent) return;
    sent = text;
    send({ ev: "values", values });
  };

  /** The adapter, or the one being built once it is: never served once the input ended. */
  const closeAdapter = async (): Promise<void> => {
    const current = adapter ?? (await building?.catch(() => null)) ?? null;
    if (current !== null) await within(() => current.close()).catch(() => {});
  };

  /**
   * Stops every run and closes the adapter, one still being built included,
   * waiting at most `closeMs`; a close past it still runs.
   */
  let stopping: Promise<void> | null = null;
  const stopAll = (): Promise<void> => {
    ending = true;
    stopping ??= (async () => {
      for (const run of runs.values()) {
        run.signal.abort("stop");
        run.stop.abort("stop");
      }
      for (const done of forced.values()) done();
      options.admission?.close();
      const closing = closeAdapter();
      let timer: NodeJS.Timeout | undefined;
      const bound = new Promise((resolve) => {
        timer = setTimeout(resolve, options.closeMs ?? CLOSE_MS);
      });
      await Promise.race([closing, bound]);
      clearTimeout(timer);
    })();
    return stopping;
  };

  const hooks: AdapterHooks = {
    policy: () => {
      if (policy === null) throw new Error("runner host: no policy before start");
      return policy;
    },
    note: (text, topic) => send({ ev: "note", text, ...(topic === undefined ? {} : { topic }) }),
    optimizer: (projects) => send({ ev: "optimizer", projects }),
    coverage: (run) =>
      kept === null ? send({ ev: "coverage", run: encodeCoverageRun(run) }) : kept.collected(run),
  };

  const start = async (args: HostStart): Promise<HostStarted> => {
    if (args.protocol !== RUNNER_HOST_PROTOCOL || args.version !== options.version) {
      throw new Error(
        `runner host of Squeal ${options.version} (protocol ${RUNNER_HOST_PROTOCOL}) refuses a daemon of Squeal ${args.version} (protocol ${args.protocol})`,
      );
    }
    if (adapter !== null || building !== null) throw new Error("runner host: started already");
    if (ending) throw new Error("runner host: its input ended before the start");
    policy = args.policy;
    building = options.build(args, hooks);
    let built: HostedAdapter;
    try {
      built = await building;
    } catch (error) {
      building = null;
      throw error;
    }
    // The input ended meanwhile: `stopAll` closes it, and it is never served.
    if (ending) throw new Error("runner host: its input ended during the start");
    adapter = built;
    building = null;
    const values = valuesOf(built);
    sent = JSON.stringify(values);
    const rootStat = options.rootStat?.();
    return {
      protocol: RUNNER_HOST_PROTOCOL,
      version: options.version,
      host: {
        pid: process.pid,
        nodeVersion: process.version,
        platform: process.platform,
        arch: process.arch,
      },
      adapter: {
        name: built.name,
        adapterVersion: built.adapterVersion,
        // Sent and no longer read (row 011-329): a kind's focus holds for each file of it or none.
        focuses: built.traits.focuses({ project: "", path: "" }),
        members: [
          ...(built.recheck === undefined ? [] : ["recheck" as const]),
          ...(built.globalSetups === undefined ? [] : ["globalSetups" as const]),
        ],
      },
      values,
      ...(rootStat === undefined ? {} : { rootStat }),
    };
  };

  /**
   * Spec 021 D18 (row 021-21): an admitted run holds its machine's permits
   * until it ends. One that comes with no grant held, its hold passed,
   * never starts (review 0.1.445 R1): it is refused, and the daemon asks
   * again. Only a look whose pool failed lets it go without a grant.
   */
  const run = async (id: number, args: readonly unknown[]): Promise<RunReport> => {
    const [files, wire] = args as [RunReportFiles, WireRunOptions & RemoteRunOptions];
    const admission = wire.admitted === true ? options.admission : undefined;
    const claimed = admission === undefined ? "ungranted" : admission.claim(wire.admitToken);
    if (claimed === null) return { unadmitted: true } as RemoteRunReply as RunReport;
    const lease = claimed === "ungranted" ? null : claimed;
    try {
      return await runOf(
        id,
        files,
        lease === null ? wire : { ...wire, workers: lease.grant },
        lease,
      );
    } finally {
      lease?.release();
    }
  };

  const runOf = async (
    id: number,
    files: RunReportFiles,
    wire: WireRunOptions & RemoteRunOptions,
    lease: PoolLease | null,
  ): Promise<RunReport> => {
    const current = started();
    // Row 026-96 (M3): refuse before differing() and runDir() once another worktree took the tree.
    checkTreeHeld();
    // `permits` are the daemon's (`RunOptions.permits`): never this host's to use.
    const {
      beforeForce,
      expected,
      alive,
      coverageFormat,
      createdByRun,
      admitted: _admitted,
      admitToken: _admitToken,
      permits: _permits,
      ...data
    } = wire;
    let left = files.length;
    // Spec 021 D11: a remote host runs only over the tree the daemon expects.
    const refused = expected === undefined ? [] : await treeOf().differing(expected);
    if (refused.length > 0) {
      return { refused, ...unsyncedOf(refused) } as RemoteRunReply as RunReport;
    }
    // A remote host logs in a directory of its own: the daemon's `logDir` is on another machine.
    const logDir = await options.tree?.runDir(data.runId);
    const signal = new AbortController();
    const stop = new AbortController();
    runs.set(id, { signal, stop });
    const runOptions: RunOptions = {
      ...data,
      ...(logDir === undefined ? {} : { logDir }),
      signal: signal.signal,
      stop: stop.signal,
      fileEnded: (testFile) => {
        // The run's tail returns the permits of the workers it no longer runs (row 011-97).
        if (--left > 0) lease?.shrinkTo(left);
        send({ ev: "fileEnded", run: id, testFile });
      },
      ...(beforeForce === true
        ? {
            beforeForce: (env) =>
              new Promise<void>((resolve) => {
                if (ending) return resolve();
                forced.set(id, resolve);
                send({ ev: "beforeForce", run: id, env });
              }),
          }
        : {}),
    };
    // Spec 021 D13: signs of life, so a daemon tells a hung remote from a long run.
    const beat =
      alive === undefined ? undefined : setInterval(() => send({ ev: "alive", run: id }), alive);
    try {
      const report = await around(runOptions, () => current.run(files, runOptions));
      clearInterval(beat);
      if (options.tree === undefined || logDir === undefined) return report;
      const observed = (report.observed ?? []).flatMap((o) => o.paths);
      const proven = [...new Set([...Object.keys(expected ?? {}), ...observed])];
      const coverage =
        kept === null || coverageFormat === undefined ? [] : kept.take(data.runId, coverageFormat);
      // The logs first, as soon as the run ends: hosts of one process id sweep each other's runs.
      const logs = await options.tree.logs(logDir);
      const proof = expected === undefined ? undefined : await options.tree.blobs(proven);
      // Row 026-113: the run's createdByRun runtime files, checked on this tree at its end.
      const unmade = await unmadeOf(createdByRun);
      // Row 026-96 (M4): after the proof's last read of the tree, verify this host still holds it.
      checkTreeHeld();
      const present = Object.keys(proof ?? {}).filter((path) => proof?.[path] !== null);
      const reply: RemoteRunReply = {
        logs,
        ...(proof === undefined ? {} : { proof, ...unsyncedOf(present) }),
        ...(coverage.length === 0 ? {} : { coverage }),
        ...unmade,
      };
      return { ...report, ...reply } as RunReport;
    } finally {
      clearInterval(beat);
      // D9: a payload no reply took, of a run that failed or asked for none, goes now.
      kept?.drop(data.runId);
      runs.delete(id);
      forced.get(id)?.();
      forced.delete(id);
    }
  };

  const started = (): HostedAdapter => {
    if (adapter === null) throw new Error("runner host: not started");
    return adapter;
  };

  const answer = async (id: number, method: string, args: readonly unknown[]) => {
    switch (method) {
      case "start":
        return start(args[0] as HostStart);
      case "run":
        return run(id, args);
      case "cancel": {
        const [target, which, reason] = args as [number, "signal" | "stop", unknown];
        const found = runs.get(target);
        found?.[which].abort(reason);
        return found !== undefined;
      }
      case "close":
        await stopAll();
        return true;
      case "tree":
        return treeOf().tree(args[0] as readonly TreeEntry[], args[1] as TreeOwner | undefined);
      case "write":
        return treeOf().write(args[0] as TreeWrite);
      case "blobs":
        return treeOf().blobs(args[0] as readonly string[]);
      case "install":
        return treeOf().install();
      case "setup":
        return treeOf().setup(args[0] as string);
      // Spec 030 D4.1, D4.3, D3.4 (row 030-03): answered before any `start`, as `tree` is.
      case "markDirty":
        return treeOf().markDirty();
      case "sweepDirty":
        return treeOf().sweepDirty();
      case "envPath":
        return treeOf().envPath();
      case "coreEnvironment":
        return treeOf().coreEnvironment(args[0] as readonly string[]);
      case "admit": {
        // A host without admission, a local one, leaves its runs to the daemon's pool.
        const ask = args[0] as AdmitAsk;
        return options.admission?.admit(ask) ?? { grant: Math.max(0, ask.want) };
      }
      case "invalidate":
        // A remote's changed files ride on the revision's invalidate (spec 021 D10).
        if (args[1] !== undefined) await treeOf().write(args[1] as TreeWrite);
        return call(started(), method, args);
      default:
        return call(started(), method, args);
    }
  };

  const treeOf = (): TreeHost => {
    if (options.tree === undefined) throw new Error("runner host: this host keeps no tree");
    return options.tree;
  };

  /** Row 026-96: throws `HostEnds` once another worktree took this host's tree. */
  const checkTreeHeld = (): void => {
    if (options.tree !== undefined && !options.tree.held()) throw treeTakenError(options.tree.root);
  };

  /**
   * Row 026-113 (spec 026 D28.3): `RemoteRunReply.unmadeRuntime`, the run's
   * `createdByRun` runtime files checked on this tree at its end; present,
   * even empty, whenever the run asked for any.
   */
  const unmadeOf = async (
    paths: readonly string[] | undefined,
  ): Promise<Pick<RemoteRunReply, "unmadeRuntime">> =>
    paths === undefined || paths.length === 0
      ? {}
      : { unmadeRuntime: await treeOf().unmade(paths) };

  /** Row 026-38 (#304): `RemoteRunReply.unsynced` of `paths`, when any. */
  const unsyncedOf = (paths: readonly string[]): Pick<RemoteRunReply, "unsynced"> => {
    const unsynced = treeOf().unsynced(paths);
    return unsynced.length === 0 ? {} : { unsynced };
  };

  const handle = (message: DaemonMessage) => {
    if (!("id" in message)) {
      if (message.m === "policy") policy = message.a[0];
      else {
        forced.get(message.a[0])?.();
        forced.delete(message.a[0]);
      }
      return;
    }
    const { id, m, a } = message;
    (m === "cancel" || m === "close" ? answer(id, m, a) : within(() => answer(id, m, a))).then(
      (r) => {
        tellValues();
        send({ id, r: r === undefined ? null : r });
        // The reply is written: the process may exit now.
        if (m === "close") finish();
      },
      (cause: unknown) => {
        tellValues();
        send({ id, e: errorOf(cause) });
      },
    );
  };

  const lines = createInterface({ input: options.input, crlfDelay: Number.POSITIVE_INFINITY });
  lines.on("line", (line) => {
    const frame = frameOf(line);
    if (frame === null) return;
    let message: DaemonMessage;
    try {
      message = JSON.parse(frame) as DaemonMessage;
    } catch {
      process.stderr.write(`runner host: a line that does not parse: ${line.slice(0, 200)}\n`);
      return;
    }
    handle(message);
  });
  lines.on("close", () => void stopAll().then(finish));
  await finished;
  lines.close();
}

type RunReportFiles = Parameters<RunnerAdapter["run"]>[0];

/** Whether a path is `own`, the host's coverage provider, which no record holds. */
function ownPath(own: string | null): (path: string) => boolean {
  return (path) => path === own;
}

/** A remote host's own line: its stderr, which the daemon's ssh logs. */
function hostLog(text: string): void {
  process.stderr.write(`${text}\n`);
}

/** The adapter's member `method` with `args`; one it lacks is an error. */
function call(adapter: HostedAdapter, method: string, args: readonly unknown[]): Promise<unknown> {
  switch (method) {
    case "invalidate":
      return adapter.invalidate(args[0] as Parameters<RunnerAdapter["invalidate"]>[0]);
    case "recheck":
      return adapter.recheck?.() ?? Promise.resolve({ recreatedProjects: [] });
    case "affected":
      return adapter.affected(args[0] as Parameters<RunnerAdapter["affected"]>[0]);
    case "closure":
      return adapter.closure(args[0] as Parameters<RunnerAdapter["closure"]>[0]);
    case "enumerate":
      return adapter.enumerate(args[0] as Parameters<RunnerAdapter["enumerate"]>[0]);
    case "testFiles":
      return adapter.testFiles();
    case "globalSetups":
      return adapter.globalSetups?.() ?? Promise.resolve([]);
    case "environment":
      return adapter.environment();
    default:
      return Promise.reject(new Error(`runner host: unknown request ${method}`));
  }
}
