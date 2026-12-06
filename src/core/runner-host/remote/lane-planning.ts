import { laneClosedError, notPlannedError } from "../../scheduler/placement/not-placed.js";
import type { TestFileRef } from "../../types/keys.js";
import type { NotPlannedCause } from "../../types/not-run.js";
import type { RunnerAdapter } from "../../types/runner.js";
import { runnerHostGone } from "../proxy.js";
import type { RemoteHost } from "./connect.js";
import type { WhenLost } from "./settings.js";

/*
 * Spec 026 D8.3 (row 026-12): a lane's planning on its remote host
 * (`planning: "remote"`). While the remote is ready, `testFiles`,
 * `environment`, `affected`, `closure`, `enumerate` (and `globalSetups`)
 * are the remote host's, after the paths invalidated since the last message
 * reached it: no runner host starts here. A call waits for a connect in
 * flight, or starts one when the remote sleeps or its retry is due. When the
 * remote is down, `whenLost: "local"` plans here (the runner here starts
 * then, lazily); `whenLost: "not-run"` rejects the call, naming the remote,
 * so its files stay unknown. A call in flight counts as remote work: a sleep
 * is refused meanwhile. After the lane closes or the daemon's exit begins,
 * no call starts a runner host here.
 */

/** Spec 026 D8.3: where a lane plans; absent, `local`. */
export type Planning = "local" | "remote";

/** What the planning needs of its lane (`lane.ts`). */
export interface PlanningContext {
  readonly target: string;
  readonly whenLost: WhenLost;
  /** The runner here, which plans when the remote is down under `whenLost: "local"`. */
  readonly local: RunnerAdapter;
  /** The host ready for a call, after a connect or sleep in flight ended; `null`: the remote is down. */
  host(): Promise<RemoteHost | null>;
  /** Sends `host` the paths invalidated since the last message. */
  send(host: RemoteHost): Promise<unknown>;
  /**
   * Row 011-493 (026 D8.3): `host` answered a listing, so a host a connect started has
   * listed. Absent: nothing is told.
   */
  listed?(host: RemoteHost): void;
  /** Row 011-493: the daemon's log, which hears each remote listing. Absent: none. */
  log?(line: string): void;
  /** `host` ended during a call: the remote is down. */
  lost(host: RemoteHost): void;
  /** A call on the remote begins: busy until the returned call. */
  begin(): () => void;
  /** Why the remote is down (`not-planned` cause: `not connected`, `refused`, or `unreachable` with ISO `since`). */
  why(): NotPlannedCause;
  /** The lane closed or the daemon's exit began: nothing starts here. */
  ending(): boolean;
  /** The runner here was asked: invalidations go there from now on. */
  opened(): void;
  /**
   * Row 026-58 (#333): a call was refused under `whenLost: "not-run"`, so
   * files stay unknown; the lane's next ready says it recovered
   * (`RemoteLaneOptions.onRecovered`). Absent: nothing is told.
   */
  notPlanned?(): void;
}

/** The planning members of a lane that plans on its remote. */
export type RemotePlanning = Pick<
  RunnerAdapter,
  "testFiles" | "environment" | "affected" | "closure" | "enumerate" | "globalSetups"
>;

/** `context.local`'s planning on the remote while it is ready, else as `whenLost` says. */
export function remotePlanning(context: PlanningContext): RemotePlanning {
  const { local, target } = context;
  const plan = async <T>(
    there: (adapter: RunnerAdapter, host: RemoteHost) => Promise<T>,
    here: () => Promise<T>,
  ): Promise<T> => {
    if (context.ending()) throw laneClosedError(target);
    const end = context.begin();
    try {
      const host = await context.host();
      if (host !== null) {
        try {
          await context.send(host);
          return await there(host.adapter, host);
        } catch (error) {
          // The remote's own answer stands; only a host that ended falls back.
          if (!runnerHostGone(host.adapter)) throw error;
          context.lost(host);
        }
      }
    } finally {
      end();
    }
    if (context.ending()) throw laneClosedError(target);
    if (context.whenLost === "not-run") {
      context.notPlanned?.();
      throw notPlannedError(target, context.why());
    }
    context.opened();
    return here();
  };
  const planning: RemotePlanning = {
    testFiles: () =>
      plan(
        async (a, host) => {
          const files = await a.testFiles();
          context.listed?.(host);
          context.log?.(`remote ${target}: ${listingLine(files)}`);
          return files;
        },
        () => local.testFiles(),
      ),
    environment: () =>
      plan(
        (a) => a.environment(),
        () => local.environment(),
      ),
    affected: (paths) =>
      plan(
        (a) => a.affected(paths),
        () => local.affected(paths),
      ),
    closure: (file) =>
      plan(
        (a) => a.closure(file),
        () => local.closure(file),
      ),
    enumerate: (file) =>
      plan(
        (a) => a.enumerate(file),
        () => local.enumerate(file),
      ),
  };
  const setups = local.globalSetups?.bind(local);
  if (setups === undefined) return planning;
  return {
    ...planning,
    globalSetups: () => plan((a) => a.globalSetups?.() ?? Promise.resolve([]), setups),
  };
}

/**
 * Row 011-493 (026 D8.3, amended 2026-12-06): the daemon log's line for a
 * remote listing, `listed 2295 test files (web 2173, e2e 122)`, projects in
 * the order the listing names them; the root project is `(root)`.
 */
export function listingLine(files: readonly TestFileRef[]): string {
  const counts = new Map<string, number>();
  for (const file of files) counts.set(file.project, (counts.get(file.project) ?? 0) + 1);
  const parts = [...counts].map(([project, n]) => `${project === "" ? "(root)" : project} ${n}`);
  const by = parts.length === 0 ? "" : ` (${parts.join(", ")})`;
  return `listed ${files.length} test file${files.length === 1 ? "" : "s"}${by}`;
}
