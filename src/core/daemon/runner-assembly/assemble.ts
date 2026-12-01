import { createVitestAdapter, type VitestAdapterOptions } from "../../../runners/vitest/index.js";
import type { CoverageWriter } from "../../code/coverage/writer.js";
import type { DaemonLoop } from "../../daemon-loop/index.js";
import type { DaemonRemote, DaemonRemoteOptions } from "../../runner-host/remote/daemon-lane.js";
import { awaitsInstall } from "../../scheduler/install.js";
import type { RunnerGate } from "../../scheduler/runner-gate.js";
import type { AbsolutePath, EpochMs } from "../../types/common.js";
import type { RemoteSleepOutcome } from "../../types/daemon.js";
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
    "provenObserved" | "requeueUnknown"
  > | null;
}

/** The two seams a test replaces; the daemon passes none. */
export interface AssemblyParts {
  readonly vitest?: (options: VitestAdapterOptions) => Promise<RunnerAdapter>;
  readonly remote?: (options: DaemonRemoteOptions) => DaemonRemote | null;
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
  let reconcileSlot: (policy: Policy) => void = () => {};
  let listingSlot: DormantListingWiring | null = null;
  let vitestSlot: RecoveringRunner | null = null;
  let runnerSlot: RunnerAdapter | null = null;

  const build = async (): Promise<OpenedRunners> => {
    const { root, commonDir } = host.opened;
    const { storePaths } = await import("../../store/paths.js");
    // Spec 026 D1 (review 0.1.616 B1): each runner deferred on its own, read from the live policy.
    const { RunnerGate } = await import("../../scheduler/runner-gate.js");
    const runnerGate = new RunnerGate(() => host.policy());
    // Spec 021 D8 (row 021-11): each Vitest instance in a local runner host when `squeal
    // daemon` gives one, whose working directory is the root, so the daemon stays out of it;
    // a host gone is replaced (D7).
    const vitest = (await import("../../runner-host/vitest-host.js")).vitestInstances(
      host.options.runnerHost,
      host.version,
      parts.vitest ?? createVitestAdapter,
    );
    // Spec 021 D20 (row 021-26): a local runner host with no call for this long closes. The
    // user config's minutes win over the project's; the default is the machine's, read once.
    const idleMs = resolveHostIdleMs(host);
    const vitestSetup = createVitestRunners(host, vitest, idleMs);
    const remoteAssembly = await createAndAdoptRemote(
      host,
      runnerGate,
      (adopted) => {
        remoteSlot = adopted;
      },
      parts.remote,
    );
    const { remote } = remoteAssembly;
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
    const listedSets = await buildListedSets(
      host,
      remote,
      processHost,
      inContainers,
      idleMs,
      storePaths,
    );
    // Row 011-69: each run, of any lane, is a tier the idle GC waits for and,
    // row 021-29, after whose end the busy GC looks at the heap.
    const runner = host.trackRuns(
      afterEachRun(
        withRunGroups(
          remoteAssembly.withRemoteRelease(
            createCompositeRunner(
              vitestSetup.runner === null
                ? []
                : [vitestSetup.lanes(remote, remoteAssembly, vitestSetup.runner)],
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
    reconcileContainers: (policy) => {
      reconcileSlot(policy);
    },
    closeRunner: () => runnerSlot?.close(),
    idleListing: () => listingSlot?.idle(),
  };
}
