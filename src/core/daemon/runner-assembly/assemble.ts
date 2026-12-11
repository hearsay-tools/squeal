import { createVitestAdapter, type VitestAdapterOptions } from "../../../runners/vitest/index.js";
import type { CoverageWriter } from "../../code/coverage/writer.js";
import type { DaemonLoop } from "../../daemon-loop/index.js";
import type { DaemonRemote, DaemonRemoteOptions } from "../../runner-host/remote/daemon-lane.js";
import { awaitsInstall } from "../../scheduler/install.js";
import type { RunnerGate } from "../../scheduler/runner-gate.js";
import type { AbsolutePath, EpochMs } from "../../types/common.js";
import type { ExecBeginOutcome, ExecEndOutcome, RemoteSleepOutcome } from "../../types/daemon.js";
import type { DormantListingCall } from "../../types/dormant-listing.js";
import type { Policy } from "../../types/policy.js";
import type { RunnerAdapter } from "../../types/runner.js";
import type { StoppedProcesses } from "../../types/scheduler.js";
import type { CommitStart } from "../commit-start.js";
import { createCompositeRunner } from "../composite-runner.js";
import type { DaemonOptions } from "../daemon.js";
import type { DormantListingWiring } from "../dormant-listing-wiring.js";
import { afterEachRun, type EscapedChildren } from "../escaped.js";
import type { OpenedDaemon } from "../open.js";
import type { RunRecord } from "../run-groups.js";
import { type AtRunRequests, withRunGroups } from "../run-groups-watch.js";
import type { RecoveringRunner } from "../runner.js";
import { containerWiring } from "./containers.js";
import { buildListedSets, processHostOf } from "./listed.js";
import { dormantListing, listingOption } from "./listing.js";
import { openedAtStart } from "./opens.js";
import { createAndAdoptRemote } from "./remote.js";
import { createVitestRunners, resolveHostIdleMs } from "./vitest.js";

/** What the assembly reaches in its daemon: facts read once, functions read at each use. */
export interface AssemblyHost {
  readonly opened: Pick<OpenedDaemon, "root" | "worktreeId" | "store" | "commonDir" | "scratch">;
  readonly options: Pick<DaemonOptions, "runnerHost" | "ownsProcess" | "env" | "hostIdleMs">;
  readonly version: string;
  readonly policy: () => Policy;
  readonly now: () => EpochMs;
  readonly log: (line: string) => void;
  readonly note: (
    text: string,
    stopped?: StoppedProcesses,
    exitOf?: string,
    topic?: string,
  ) => void;
  readonly exiting: () => boolean;
  readonly listingExit: AbortSignal;
  readonly children: EscapedChildren;
  readonly atRun: AtRunRequests;
  readonly runGroups: RunRecord;
  readonly trackRuns: (runner: RunnerAdapter) => RunnerAdapter;
  readonly commit: Pick<CommitStart, "closures"> | null;
  // The two forward references: null until `#run` makes them, read at each call.
  readonly coverage: () => Pick<CoverageWriter, "collected" | "recordMapped"> | null;
  readonly scheduler: () => Pick<
    DaemonLoop["scheduler"],
    "provenObserved" | "requeueUnknown" | "createdByRun" | "declaredInputs"
  > | null;
}

/**
 * Row 026-99 (Q31 Release: B): cap on the failed start's remote release wait.
 * When it runs out, the daemon exits with the original start error and leaves
 * the machine to the unused-machine prune. Clean stops are uncapped.
 */
export const FAILED_START_RELEASE_CAP_MS = 30_000;

const FAILED_START_RELEASE_CAP_LINE =
  "remote release did not finish in 30 s; left to the unused-machine prune";

/** The seams a test replaces; the daemon passes none. */
export interface AssemblyParts {
  readonly vitest?: (options: VitestAdapterOptions) => Promise<RunnerAdapter>;
  readonly remote?: (options: DaemonRemoteOptions) => DaemonRemote | null;
  /** Cap override for the failed-start release wait (`FAILED_START_RELEASE_CAP_MS`). For tests. */
  readonly failedStartReleaseCapMs?: number;
}

export interface OpenedRunners {
  /** Spread into `createDaemonLoop`'s options. */
  readonly loop: {
    readonly runner: RunnerAdapter;
    readonly runnerGate: RunnerGate;
    readonly dormantListing?: DormantListingCall;
  };
  /** Squeal's coverage provider, which the coverage writer skips; `null`, none beside the code. */
  readonly provider: AbsolutePath | null;
}

export interface RunnerAssembly {
  /** Settles once every runner that opens at start did; rejects with the build's or an open's error. */
  readonly opened: Promise<OpenedRunners>;
  beginExit(): void;
  retryVitest(): void;
  sleepRemote(): Promise<RemoteSleepOutcome> | undefined;
  /** Row 026-108 S1: an explicit request reaches a lost remote past its backoff (`DaemonRemote.reachNow`). */
  reachRemote(): void;
  /** Spec 030 D3.1 (row 030-03): `DaemonRemote.execBegin`; `undefined` without a remote that takes one. */
  execBegin(token: string): Promise<ExecBeginOutcome> | undefined;
  /** Spec 030 D3.2: `DaemonRemote.execEnd`; `undefined` without one. */
  execEnd(token: string): Promise<ExecEndOutcome> | undefined;
  /** Spec 030 D3.3: `DaemonRemote.execReconcile`; `undefined` without one. */
  execReconcile(live: ReadonlySet<string>): Promise<void> | undefined;
  reconcileContainers(policy: Policy): void;
  closeRunner(): Promise<void> | undefined;
  idleListing(): Promise<void> | undefined;
}

/**
 * Builds every runner a daemon runs with, keeping each statement's order and
 * each `await import(...)` at its place (design `runner-assembly.md`). Returns
 * the live handle before the first `await` settles and never throws; a failure
 * rejects `opened`.
 */
export function assembleRunners(host: AssemblyHost, parts: AssemblyParts = {}): RunnerAssembly {
  let remoteSlot: DaemonRemote | null = null;
  let remoteRelease: Promise<void> | undefined;
  let remoteSilenced = false;
  let reconcileSlot: (policy: Policy) => void = () => {};
  let listingSlot: DormantListingWiring | null = null;
  let vitestSlot: RecoveringRunner | null = null;
  let runnerSlot: RunnerAdapter | null = null;
  const releaseCapMs = parts.failedStartReleaseCapMs ?? FAILED_START_RELEASE_CAP_MS;

  const capFailedStartRelease = (release: Promise<void>): Promise<void> =>
    new Promise<void>((resolve, reject) => {
      let timer: ReturnType<typeof setTimeout> | null = setTimeout(() => {
        timer = null;
        remoteSilenced = true;
        host.log(FAILED_START_RELEASE_CAP_LINE);
        resolve();
      }, releaseCapMs);
      const clear = () => {
        if (timer !== null) {
          clearTimeout(timer);
          timer = null;
        }
      };
      release.then(
        () => {
          clear();
          if (!remoteSilenced) resolve();
        },
        (error: unknown) => {
          clear();
          if (!remoteSilenced) reject(error);
        },
      );
    });

  const build = async (): Promise<OpenedRunners> => {
    const { root, commonDir } = host.opened;
    const { storePaths } = await import("../../store/paths.js");
    // Spec 026 D1 (review 0.1.616 B1): each runner deferred on its own, read from the live policy.
    const { RunnerGate } = await import("../../scheduler/runner-gate.js");
    const runnerGate = new RunnerGate(() => host.policy());
    // Spec 021 D8 (row 021-11): each Vitest instance in a local runner host when `squeal
    // daemon` gives one, whose working directory is the root, so the daemon stays out of it;
    // a host gone is replaced (D7). Without `runnerHost` (internal and tests only), Vitest
    // runs in-process and keeps the daemon's niceness (row 025-46).
    const vitest = (await import("../../runner-host/vitest-host.js")).vitestInstances(
      host.options.runnerHost,
      host.version,
      parts.vitest ?? createVitestAdapter,
    );
    // Spec 021 D20 (row 021-26): a local runner host with no call for this long closes. The
    // user config's minutes win over the project's; the default is the machine's, read once.
    const idleMs = resolveHostIdleMs(host);
    const vitestSetup = createVitestRunners(host, vitest, idleMs);
    // Spec 021 D9, D12 (rows 021-13, 021-14): the remote lane the user names for this
    // repository in remote.json, when its squeal.config.json allows one. Spec 026 D8 (row
    // 026-11): every runner it names, and each tier, over one machine.
    const { createDaemonRemote, vitestOver, vitestRemoteStart, withRemoteRelease } = await import(
      "../../runner-host/remote/daemon-lane.js"
    );
    const { healsOnRecovery, storedNotRun } = await import("../../not-run.js");
    const { recordVerifiedMachine } = await import("../../runner-host/remote/machine-record.js");
    const remote = createAndAdoptRemote(
      host,
      runnerGate,
      (adopted) => {
        remoteSlot = adopted;
      },
      { createDaemonRemote, healsOnRecovery, recordVerifiedMachine, storedNotRun },
      parts.remote,
      () => remoteSilenced,
    );
    // Spec 021 D8 (row 021-12): node:test and pytest in local runner hosts, as Vitest.
    const processHost = processHostOf(host);
    // Spec 027 D5 (row 027-06): consented container projects in their managed containers.
    const inContainers = containerWiring(
      host,
      storePaths(commonDir).dir,
      storePaths(commonDir).runsDir,
      idleMs,
      (reconcile) => {
        reconcileSlot = reconcile;
      },
    );
    // Spec 026 D27, D28.1 (row 026-68): a dormant worktree lists on this machine with hosts
    // of its own, never the shared runners, gates or lanes below.
    listingSlot = await dormantListing(host, remote, processHost, vitestSetup.listing);
    // Row 011-78 (011 C10, *Projects at a reload*), row 011-451: one loop over the listed kinds.
    const { createListedRunnerSets } = await import("../process-runners.js");
    const listedSets = buildListedSets(
      host,
      remote,
      processHost,
      inContainers,
      idleMs,
      storePaths,
      createListedRunnerSets,
    );
    // Row 011-69: each run, of any lane, is a tier the idle GC waits for and,
    // row 021-29, after whose end the busy GC looks at the heap.
    const runner = host.trackRuns(
      afterEachRun(
        withRunGroups(
          withRemoteRelease(
            createCompositeRunner(
              vitestSetup.runner === null
                ? []
                : [
                    vitestSetup.lanes(
                      remote,
                      { vitestOver, vitestRemoteStart },
                      vitestSetup.runner,
                    ),
                  ],
              listedSets,
              runnerGate,
            ),
            remote,
          ),
          {
            requests: host.atRun,
            record: host.runGroups,
            note: ({ text, stopped }) => host.note(text, stopped),
          },
        ),
        host.children,
        ({ text, stopped }) => host.note(text, stopped),
      ),
    );
    vitestSlot = vitestSetup.runner;
    runnerSlot = runner;
    await Promise.all([
      ...(await openedAtStart(
        () => awaitsInstall(root),
        vitest.hosted ? null : vitestSetup.runner,
        processHost,
        listedSets,
        runnerGate.shut("vitest"),
      )),
      vitestSetup.belowRoot,
    ]);
    return {
      loop: {
        runner,
        runnerGate,
        ...listingOption(listingSlot),
      },
      provider: vitestSetup.provider,
    };
  };

  const opened = build();
  return {
    opened,
    beginExit: () => {
      remoteSlot?.beginExit();
    },
    retryVitest: () => {
      vitestSlot?.retry();
    },
    sleepRemote: () => remoteSlot?.sleepRemote(),
    reachRemote: () => {
      remoteSlot?.reachNow?.();
    },
    execBegin: (token) => remoteSlot?.execBegin?.(token),
    execEnd: (token) => remoteSlot?.execEnd?.(token),
    execReconcile: (live) => remoteSlot?.execReconcile?.(live),
    reconcileContainers: (policy) => {
      reconcileSlot(policy);
    },
    closeRunner: () => {
      if (runnerSlot !== null) return runnerSlot.close();
      if (remoteSlot === null) return undefined;
      // Row 026-99 (Q31 Release: B): a build that failed after the remote existed still releases
      // its machine once, capped at 30 s so a hung release never blocks the daemon's exit.
      remoteRelease ??= capFailedStartRelease(remoteSlot.release());
      return remoteRelease;
    },
    idleListing: () => listingSlot?.idle(),
  };
}
