import type { VitestAdapterOptions } from "../../../runners/vitest/index.js";
import { vitestTraits } from "../../../runners/vitest/traits.js";
import { VITEST_ADAPTER_VERSION } from "../../../runners/vitest/version.js";
import {
  coverageOn,
  coverageProvider,
  PROVIDER_MISSING_NOTE,
} from "../../code/coverage/runtime.js";
import { readDaemonNotes } from "../../notes.js";
import type {
  DaemonRemote,
  vitestOver,
  vitestRemoteStart,
} from "../../runner-host/remote/daemon-lane.js";
import type { VitestInstances } from "../../runner-host/vitest-host.js";
import { recordOptimizerOff } from "../../state/optimizer-note.js";
import type { AbsolutePath } from "../../types/common.js";
import { BESIDE_LANE_PREFIX, type RunnerAdapter, SLOW_LANE_PREFIX } from "../../types/runner.js";
import { defaultHostIdleMinutes, hostIdleMs } from "../host-idle.js";
import { message } from "../open.js";
import {
  createRecoveringRunner,
  type RecoveringRunner,
  readVitestBelowRoot,
  runsVitest,
  vitestBelowRootNote,
} from "../runner.js";
import { inRootWhileRunning } from "../scratch.js";
import { laneInstanceWorkers, vitestLaneGroup } from "../slow-instance.js";
import { loadUserConfig } from "../user-config.js";
import { daemonVitestOptions } from "../vitest-options.js";
import type { AssemblyHost } from "./assemble.js";

/** The topic of the note on a Vitest below the root (003 D7 as amended 2026-10-22). */
const VITEST_BELOW_ROOT_TOPIC = "vitest:below-root";

export interface VitestRemoteHelpers {
  readonly vitestOver: typeof vitestOver;
  readonly vitestRemoteStart: typeof vitestRemoteStart;
}

interface VitestBuild {
  readonly lane: string;
  readonly workers?: number | undefined;
  readonly failure: (text: string) => string;
  readonly noteRecovery?: boolean;
  readonly closeWhenIdle?: boolean;
}

export interface VitestSetup {
  readonly provider: AbsolutePath | null;
  readonly runner: RecoveringRunner | null;
  readonly belowRoot: Promise<void>;
  readonly listing: (signal: AbortSignal) => Promise<RunnerAdapter>;
  readonly lanes: (
    remote: DaemonRemote | null,
    helpers: VitestRemoteHelpers,
    fast: RecoveringRunner,
  ) => RunnerAdapter;
}

/**
 * Spec 021 D20.4 (row 021-26): `runner.hostIdleMinutes` in milliseconds, the user config's
 * read once here, `squeal.config.json`'s at each use, else from the machine's total memory.
 */
export function resolveHostIdleMs(host: AssemblyHost): () => number {
  const fixed = host.options.hostIdleMs;
  if (fixed !== undefined) return () => fixed;
  const user = loadUserConfig({ env: host.options.env }).config.runner.hostIdleMinutes;
  return hostIdleMs(user, () => host.policy().runner.hostIdleMinutes, defaultHostIdleMinutes());
}

/** An instance's `maxWorkers`, when its lane names a number. */
const workersOption = (workers: number | undefined): { maxWorkers?: number } =>
  workers === undefined ? {} : { maxWorkers: workers };

/** What the newest Vitest instance's config turns the optimizer on in (D4, task 001-181). */
function optimizerOff(host: AssemblyHost, projects: readonly string[]): void {
  try {
    recordOptimizerOff(host.opened.store, host.opened.worktreeId, projects);
  } catch (error) {
    host.log(`could not record the optimizer note: ${String(error)}`);
  }
}

/**
 * Coverage provider, shared Vitest options, fast/lane/beside Vitest runners,
 * the below-root manifests check, and the listing and remote-lane factories.
 */
export function createVitestRunners(
  host: AssemblyHost,
  vitest: VitestInstances,
  idleMs: () => number,
): VitestSetup {
  const { root, worktreeId, store } = host.opened;
  const around =
    host.options.ownsProcess && !vitest.hosted
      ? inRootWhileRunning(root, host.opened.scratch)
      : undefined;
  // Spec 015 D8 (row 015-11, agreed with the coordinator): the runs Vitest makes with
  // coverage on hand their payloads to the records' writer, made below once the runners
  // opened. With no provider beside the running code, coverage stays off, with one note.
  const provider = coverageProvider();
  if (provider === null && coverageOn(host.policy())) {
    host.note(PROVIDER_MISSING_NOTE);
  }
  // One object for every instance, so they share its coverage (row 015-70).
  const vitestOptions = daemonVitestOptions({
    root,
    policy: () => host.policy(),
    provider,
    tempDir: host.opened.scratch.tempDir,
    collected: (run) => host.coverage()?.collected(run),
  });
  // Each Vitest instance's workers carry the mark of its lane (001 D12, task 004-18). The
  // mark is read before `workers` is called (review 0.1.718 B1): a remote start reads the
  // policy for its workers, and that read follows the mark's, as it did in `Daemon.#run`.
  const instanceOptions = (
    lane: string,
    workers: () => number | undefined,
  ): VitestAdapterOptions => ({
    ...vitestOptions,
    note: (text) => host.note(text),
    childEnv: host.children.envFor(lane),
    ...workersOption(workers()),
  });
  const recoveringVitest = ({
    lane,
    workers,
    failure,
    noteRecovery = false,
    closeWhenIdle = false,
  }: VitestBuild): RecoveringRunner =>
    createRecoveringRunner({
      name: "vitest",
      adapterVersion: VITEST_ADAPTER_VERSION,
      create: () =>
        vitest.create({
          ...instanceOptions(lane, () => workers),
          optimizer: (projects) => optimizerOff(host, projects),
        }),
      // Spec 011 C14 (rows 011-145, 011-329): the fast instance runs focused tiers.
      traits: vitestTraits(),
      onFailure: (text) => host.note(failure(text)),
      ...(noteRecovery
        ? { onRecovered: () => host.note("Vitest started after the config changed") }
        : {}),
      around,
      ...vitest.recovery,
      // Lane instances keep their own close (D20.5): only the fast one closes when idle.
      ...(closeWhenIdle && vitest.hosted ? { idleMs } : {}),
    });
  // Spec 003 D7: one runner per configured or detected runner (`runsVitest`), so a
  // project with neither keeps the "project without Vitest" failure note (001 D11).
  // Decided here only: a reload reconciles the projects, not the runners (011 C10).
  const vitestRunner = runsVitest(root, host.policy())
    ? recoveringVitest({
        lane: "vitest",
        failure: (text) =>
          `${text}; every check of this worktree is unknown until the config loads`,
        noteRecovery: true,
        closeWhenIdle: true,
      })
    : null;
  // Spec 003 D7 as amended 2026-10-22 (row 005-79): a Vitest below the root that
  // detection skips gets one note, read once here, off the hook path; a restart
  // that finds the same directories writes none.
  const vitestBelowRoot = readVitestBelowRoot(root)
    .then((dirs) => {
      if (dirs.length === 0) return;
      const text = vitestBelowRootNote(dirs);
      const notes = readDaemonNotes(store, worktreeId);
      if (notes.findLast((n) => n.topic === VITEST_BELOW_ROOT_TOPIC)?.text === text) return;
      host.note(text, undefined, undefined, VITEST_BELOW_ROOT_TOPIC);
    })
    .catch((error: unknown) =>
      host.log(`could not read the manifests below the root: ${message(error)}`),
    );
  // Spec 004 D2, 019 D3 (row 019-12): a group lane's own Vitest instance, made per pass of
  // the lane with the group's `maxWorkers`, or `maxParallel` when more, so an idle tier's
  // files run at once (task 004-34); the slow tier's takes `slow.maxWorkers` and
  // `slow.maxParallel` so.
  const laneVitest = (lane: string) => {
    const group = vitestLaneGroup(host.policy(), lane);
    const workers = laneInstanceWorkers(group);
    const whose =
      lane === `${SLOW_LANE_PREFIX}vitest` ? "the slow tier's" : `group ${group?.name ?? lane}:`;
    return recoveringVitest({
      lane,
      workers,
      failure: (text) => `${whose} ${text}`,
    });
  };
  // Spec 011 C4 step 5 (row 011-269): a second fast instance for a tier beside a named wait's
  // batch, `runner.tierSize` wide, made on its first run and closed once no batch is left.
  const besideVitest = () =>
    recoveringVitest({
      lane: `${BESIDE_LANE_PREFIX}vitest`,
      workers: host.policy().runner.tierSize,
      failure: (text) => `the tier beside a named wait's batch: ${text}`,
    });
  const instanceWorkers = (lane: string): number | undefined =>
    lane.startsWith(BESIDE_LANE_PREFIX)
      ? host.policy().runner.tierSize
      : laneInstanceWorkers(vitestLaneGroup(host.policy(), lane));
  return {
    provider,
    runner: vitestRunner,
    belowRoot: vitestBelowRoot,
    listing: (signal) =>
      vitest.create(
        {
          ...vitestOptions,
          // D27.5: what the listing's adapter tells goes to the log, no note.
          note: host.log,
          optimizer: (projects) => optimizerOff(host, projects),
          childEnv: host.children.envFor("vitest"),
        },
        // D27.4 (review 0.1.680): the listing's deadline or abort ends a host still starting.
        signal,
      ),
    // Spec 026 D8.1: the runner's own lane sends its edit and background tiers; each slow or
    // group lane, and a tier beside a named wait's batch, gets a remote host of its own per
    // pass, started as a local instance of its lane would be.
    lanes: (remote, helpers, fast) =>
      helpers.vitestOver(remote, {
        fast,
        lane: laneVitest,
        beside: besideVitest,
        start: (lane) =>
          helpers.vitestRemoteStart(instanceOptions(lane, () => instanceWorkers(lane))),
      }),
  };
}
