import { join } from "node:path";
import { withheld } from "../../daemon/composite-flights.js";
import { merge } from "../../daemon/composite-runner.js";
import { coreEnvironmentInputs } from "../../keys/environment.js";
import { testFileId } from "../../keys/reverse-index.js";
import { cancelledRun, remoteLostRun } from "../../scheduler/placement/not-placed.js";
import { createRunPlacement } from "../../scheduler/placement/placement.js";
import { again, RETRY } from "../../scheduler/placement/retry.js";
import type { AbsolutePath, RelativePath } from "../../types/common.js";
import type { CoreEnvironmentInputs, TestFileRef } from "../../types/keys.js";
import type { PoolFull } from "../../types/not-run.js";
import type { RemoteOutcome } from "../../types/placement.js";
import type { RemoteIgnoredInputs, RequiredCommands } from "../../types/policy.js";
import type {
  InvalidatedPath,
  InvalidateResult,
  ObservedInputs,
  RunnerAdapter,
  RunOptions,
  RunReport,
} from "../../types/runner.js";
import { runnerHostGone } from "../proxy.js";
import { ADMIT_EVERY_MS, admitRun, cancelledFirst, cancelOf } from "./admission.js";
import { createBlobCache, createInstalledFingerprintCache } from "./blob-cache.js";
import type { CommandsThere } from "./commands-there.js";
import { type RemoteHost, RemoteRefusal } from "./connect.js";
import { recordsWithout } from "./coverage.js";
import { DiskRefusal } from "./disk-recheck.js";
import { memoCommandRoute } from "./lane-commands.js";
import { compareRemoteEnvironment } from "./lane-compare.js";
import { type Planning, remotePlanning } from "./lane-planning.js";
import {
  type Blobs,
  classify,
  editedHere,
  ignoredHereStatus,
  ignoredRefusedStatus,
  inputsFor,
  joinParts,
  keptObservations,
  type ProofSplit,
  type ProvenObserved,
  type ProvenPart,
  provenPart,
  type RunInputs,
  runInputsOf,
  shown,
  splitProof,
  stayedReason,
  stayedStatus,
  taintedBy,
  unsyncableReason,
} from "./lane-proof.js";
import { deferredTo, repositoryRoute, withoutFiles } from "./lane-repository.js";
import { DEFAULT_TIERS, goesRemote, tiersText } from "./lane-tiers.js";
import {
  attachRemoteCore,
  type EnvironmentMode,
  type MachineCore,
  machineText,
  remoteKeyStatusLine,
  tagReportCore,
} from "./remote-key.js";
import type { RemoteTier, WhenLost } from "./settings.js";
import type { LaneReport } from "./summary.js";
import { treePathsFor } from "./tree.js";
import type { RemoteRecord, RemoteRunReply } from "./tree-wire.js";

/*
 * Spec 021 D11 to D13 (row 021-14): one runner's background runs on a
 * remote host, every other call here. A remote result is kept only when the
 * remote's tree is proven (the blob ids of the run's closure before the run,
 * and of the closure and observed inputs after it, equal this worktree's)
 * and its environment equals this worktree's. A tree difference sends the
 * files again and retries once. A lost or hung remote ends its run
 * incomplete; then the policy runs the lane's files here (`local`) or leaves
 * them not run (`not-run`), and the lane reconnects with backoff at a later
 * background run.
 *
 * Spec 021 D18, last bullet (row 021-21): a remote run counts against the
 * remote machine. Once the remote can take it, the run gives its local
 * permits back (`RunOptions.permits`) and waits for the remote machine's
 * admission, under that machine's ceiling and floor; a run that comes back
 * to run here waits for local permits again.
 *
 * Spec 021 D19 (row 021-23): a background tier's files that read the
 * repository (`remote.needsRepository`) run here first, under the tier's
 * local permits, and the rest go remote. A remote run's file that failed
 * as not a Git repository keeps no result and runs here again. A report
 * holds one setup failure (review 0.1.457 B3): a part after one whose run
 * failed to start does not run, and its files join that failure's.
 *
 * Review 0.1.616 B7 (spec 026 D12.4): `sleep` closes the idle channel
 * first, then asks the machine to sleep; a remote run in flight refuses it.
 * The next background run connects again, which wakes the machine. S2: a
 * lane that is not `eager` connects at its first background run.
 *
 * Spec 026 D8.1 (row 026-11): the lane sends the runs of each tier in
 * `lanes` (`lane-tiers.ts`), not only background ones. A lane made for one
 * pass of a slow or group lane plans with the runner's own instance
 * (`local`), runs here in its own (`here`), and waits for its connect
 * (`awaitConnect`) instead of running its first tier here. `busy` says
 * whether a sleep would be refused, so a machine shared by several lanes
 * sleeps only when none is busy; `activity` marks each remote run, connect
 * and invalidation for the machine's idle sleep (D7.3).
 *
 * Review 0.1.617 B1: `close` aborts the connect's signal and waits for the
 * connect to end; a host it reached meanwhile is closed before `close` ends.
 *
 * Spec 026 D8.3 (row 026-12): under `planning: "remote"` the lane plans on
 * its remote host (`lane-planning.ts`), warms the host's first `affected`
 * before it reports ready, proves a run over the host's own closures, sends
 * each invalidation there at once, and asks the runner here nothing until a
 * planning call or a run falls back to it. D8.4: on a machine whose tree is
 * a Git repository, `needsRepository` files go there too; D19.2's guard stays.
 * Row 021-40 (#294): `alwaysLocal` files never go there; they read this machine.
 * Spec 026 D13.2 (row 026-36): nor do the files of a `requires.commands`
 * glob whose command the connected remote lacks or has at another version
 * (`lane-commands.ts`); status names them. A tier that waits for a connect
 * waits before its split, so the connect's answer routes it.
 * Review 0.1.619 B3: before a tier that may go remote is split, the lane
 * asks `refreshRepository`, so `hasGitRepository` answers for the
 * worktree's Git state now; the call is busy for a sleep, like a planning call.
 * Review 0.1.619-r2 N1: each remote run holds `gitLease` while it is there.
 *
 * Spec 026 D9 (row 026-13): the coverage records a remote run's reply
 * carries go to `remoteCoverage` only once its blob proof holds, less
 * those of files D19.2's guard sends here; a refused, lost, cancelled or
 * unadmitted run's are dropped with it.
 *
 * Row 026-23: each admission attempt holds its grant under its own token,
 * which its run claims, so concurrent tiers never take each other's. A host
 * goes down once: sibling runs that end on it later count no second failure
 * and keep the first reason, and a host the lane moved on from takes no
 * newer one down. A run the host's end cut short is lost, never completed.
 * Under `whenLost: "not-run"` a run waits for a connect or wake in flight,
 * as under `awaitConnect`, and ends not started when cancelled meanwhile.
 *
 * Row 026-24 (gh-280): the proof holds file by file (`lane-proof.ts`). A
 * differing path taints the files whose closure or observed inputs hold
 * it, or every file when it is a config or no file holds it; the others'
 * results are kept. A differing path that exists here but Git ignores is
 * never sent (021 D10), so its files are refused at once, not retried; the
 * policy runs only them here, or leaves only them not run.
 *
 * Row 026-107 (#308; spec 026 D8.5): a file refused only for git-ignored
 * inputs that exist here runs here, on the local bytes, under either
 * `whenLost`, in the remote tier's run (`settled`), under the local budget;
 * its siblings keep the remote's results. Placement, not loss fallback: a
 * file a remote-only path taints, or whose tree stayed different, is still
 * refused. `ignoredInputs: "refuse"` keeps row 026-24's refusal, its status
 * naming the paths and the ways out.
 *
 * Row 026-38 (#304): the proof weighs an observed path only when its
 * file's key keeps it (`provenObserved`: what the key holds, less fresh
 * scratch below a written directory and applied runtime files),
 * and refuses at once a path deleted here that exists on the remote though
 * no sync wrote it, naming `runtimeFiles` and `remote.alwaysLocal`.
 *
 * Review 0.1.634 B1: a report holds one setup failure (review 0.1.457 B3),
 * so an attempt whose proven part failed to start ends the tier's remote
 * run. No retry and no run here starts after it; its syncable differences
 * go with the next message, and each file it did not prove joins that
 * failure's files (`deferredTo`), never refused.
 *
 * Row 026-30: a run holds `gitLease` only once its machine granted it
 * permits, so a refresh never waits on a run that waits for permits, and
 * the daemon's exit (`exitSignal`) ends that wait. Under `whenLost:
 * "not-run"` a tier whose channel dropped, not timed out nor cancelled,
 * connects once more at once and runs there again once; when that fails
 * too its files end not run, and the backoff holds for later tiers. Its
 * failure names the reason and the policy. Once the lane is ready again
 * after files were left not run, `onRecovered` says so; row 026-58 (#333):
 * also after a planning call was refused, which blocked every file.
 */

export interface RemoteLaneOptions {
  /**
   * Spec 026 D20.8 (row 026-52): asked before a run the remote cannot take
   * falls back here or is left not run: why the bound pool takes no
   * run now because it is full (its slot claimed now, bounded by the
   * registry lock, never waiting for a lease), else `null`. When it names
   * one, the run goes by `whenLost` as read after it (the stack's
   * `whenFull`): here under `"local"`, else not run with that reason. A
   * pool that is not full (an outage) goes by its `whenLost`. Absent: never full.
   */
  readonly poolFull?: () => Promise<PoolFull | null>;
  readonly target: string;
  /**
   * Row 026-28 (spec 026 D12): the name a proven remote report carries in
   * `RunReport.remote`, such as the shared machine's id, read at each run.
   * Absent: `target`.
   */
  readonly remoteLabel?: () => string;
  readonly whenLost: WhenLost;
  readonly root: AbsolutePath;
  readonly version: string;
  /** The runner here: its planning (closures, environment) and every run that stays here. */
  readonly local: RunnerAdapter;
  /**
   * Spec 026 D8.1: the runner of the runs that stay here, whose `invalidate`
   * and `close` the lane's are, such as a slow lane's own instance; its
   * planning stays `local`'s. Absent: `local`.
   */
  readonly here?: RunnerAdapter;
  /** Spec 026 D8.1: the tiers whose runs go remote (`lane-tiers.ts`). Absent: `background`. */
  readonly lanes?: readonly RemoteTier[];
  /** A run that goes remote while the lane connects waits for the connect. Absent: it runs here. */
  readonly awaitConnect?: boolean;
  /** Spec 026 D7.3: called at each remote run's start and end, each connect and each queued invalidation. */
  readonly activity?: () => void;
  /** Spec 026 D8: called when the remote is lost (not refused): its machine may have slept by itself. */
  readonly lost?: () => void;
  /** Reaches the remote host; `signal` aborts when the lane closes, and a queued connect then starts none. */
  readonly connect: (signal: AbortSignal) => Promise<RemoteHost>;
  readonly allowlist: () => readonly string[];
  /** Spec 026 D8.3: where the lane plans; absent, `local`. */
  readonly planning?: Planning;
  /** Spec 026 D10: `remote-key` keys results to the remote's machine; absent, `match-local`. */
  readonly environmentMode?: EnvironmentMode;
  /** Spec 026 D8.4: whether the machine's tree is a Git repository; then `needsRepository` files go there. */
  readonly hasGitRepository?: () => boolean;
  /**
   * Review 0.1.619 B3: brings the machine's `.git` to the worktree's Git
   * state when it moved, before `hasGitRepository` is read for a tier;
   * `signal` aborts when the lane closes. Absent: nothing to refresh.
   */
  readonly refreshRepository?: (signal: AbortSignal) => Promise<void>;
  /**
   * Review 0.1.619-r2 N1: a lease on the machine's `.git` for the time a
   * run is there, which no refresh of another lane breaks; the returned
   * call ends it. Absent: none.
   */
  readonly gitLease?: () => Promise<() => void>;
  /** Spec 026 D9: a proven run's coverage records, of the files whose results it keeps. Absent: dropped. */
  readonly remoteCoverage?: (runId: string, records: readonly RemoteRecord[]) => void;
  /** The daemon's exit began: no planning call falls back to the runner here. Absent: never. */
  readonly ending?: () => boolean;
  /** Spec 021 D19.2: test-file globs that always run here. Absent: none. */
  readonly needsRepository?: () => readonly string[];
  /** Row 021-40 (#294): test-file globs that always run here, also with `.git` there. Absent: none. */
  readonly alwaysLocal?: () => readonly string[];
  /**
   * Row 026-107 (spec 026 D8.5): `remote.ignoredInputs`, read at each run:
   * a file refused only for git-ignored inputs that exist here runs here
   * (`"here"`) or stays refused (`"refuse"`). Absent: `"here"`.
   */
  readonly ignoredInputs?: () => RemoteIgnoredInputs;
  /**
   * Row 026-38 (#304; review 0.1.662 B1): the paths of a remote run's
   * observation that its reader's key keeps (`provenObserved`), which the
   * proof weighs. Absent: every observed path, as before.
   */
  readonly provenObserved?: ProvenObserved;
  /**
   * Row 026-113 (spec 026 D28.3): each file's `createdByRun` runtime files,
   * which a remote run checks on the remote tree at its end and carries in
   * `RunReport.remoteRuntimeUnmade`. Absent: none.
   */
  readonly createdByRun?: (testFile: TestFileRef) => readonly RelativePath[];
  /**
   * Row 018-106 (spec 021 D11): each file's declared inputs, the files policy
   * `inputs` selects for it, as the key of the run `runId` (`RunOptions.runId`)
   * holds them. Review 0.1.800 B1: the scheduler captured them with that key
   * when it selected the run, so a policy or glob change while the run is
   * planned never moves them; the lane reads them once per run, before it
   * plans. They join the file's closure in the run's proof, so one missing
   * or different on the remote is sent before the run, or leaves it unproven
   * when it cannot be sent. Under D8.3 they still come from here: the
   * remote's planner does not know the policy. `null`: the scheduler holds
   * no such run, which keys no result; none then. Absent: none. No message
   * to the host carries them beyond its `expected` paths.
   */
  readonly declaredInputs?: (
    testFile: TestFileRef,
    runId: string,
  ) => readonly RelativePath[] | null;
  /** Spec 026 D13.2: `requires.commands`, whose per-file globs the connect's answer routes. Absent: none. */
  readonly requiredCommands?: () => RequiredCommands;
  /** Spec 026 D13.2: the line that names the files kept here for a command the remote lacks. Absent: `status`. */
  readonly commands?: (text: string) => void;
  /** The line that names the files a remote failed as not a Git repository. Absent: `status`. */
  readonly repository?: (text: string) => void;
  /** The lane's one status line, which replaces the last (D17); `report` changed with it. */
  readonly status: (text: string) => void;
  readonly log: (text: string) => void;
  readonly now?: () => number;
  /** Waits before each reconnect after a loss; the last repeats. */
  readonly backoffMs?: readonly number[];
  /** How often a run the remote machine refuses asks again. Default `ADMIT_EVERY_MS`. */
  readonly admitEveryMs?: number;
  /** Connect now (default), or at the first background run (S2: a deferred runner). */
  readonly eager?: boolean;
  /**
   * Row 026-30: aborted when the daemon's exit begins (`MachineShare.exitSignal`):
   * a wait for remote permits ends, and no reconnect starts. Absent: never.
   */
  readonly exitSignal?: AbortSignal;
  /**
   * Row 026-30: the lane is ready again after an outage that left files not
   * run; called once per such recovery, never at a first connect. Absent: none.
   */
  readonly onRecovered?: () => void;
  /**
   * Row 026-108 S2 (#352): read at the lane's first ready connect: whether
   * files an earlier daemon's outage left not run wait in the store. Then
   * that connect calls `onRecovered` too, as after an outage the lane saw
   * itself. Absent: never.
   */
  readonly outageBefore?: () => boolean;
  /**
   * Spec 026 D26.1 (row 026-65): a connect's environment check passed under
   * `"remote-key"`; the remote's Node, platform and arch, to be recorded.
   * Never under `"match-local"` or after a failed check. Absent: none.
   */
  readonly onVerified?: (machine: MachineCore) => void;
}

/** What `RemoteLaneRunner.sleep` did: slept, or not because a run or a connect is on the remote. */
export type LaneSleep = "slept" | { readonly busy: string };

/** The lane's runner, which can also put its remote to sleep (B7). */
export interface RemoteLaneRunner extends RunnerAdapter {
  /** Why `sleep` would be refused now: a remote run or a connect in flight; `null`: it would not. */
  busy(): string | null;
  /**
   * Closes the remote's channel, then calls `machineSleep`; refused while a
   * remote run or a connect is in flight. Until `machineSleep` ends, no run
   * goes remote; after it, the next background run connects again.
   */
  sleep(machineSleep: () => Promise<void>): Promise<LaneSleep>;
  /** Row 026-20 (spec 026 D12.1): where the lane stands now, for status's `Remote:` line. */
  report(): LaneReport;
  /**
   * Spec 026 D14.5: a lane made not `eager` connects now, as an eager one
   * does at its start, unless it connected before or closed.
   */
  connectNow(): void;
  /**
   * Spec 026 D20.3, D20.4 (row 026-52): connects now as `connectNow` does
   * and answers the state once that connect ended: `ready`, `refused` (a
   * `RemoteRefusal` or an environment that differs) or `unreachable`. A
   * lane that connected before answers how its last connect ended.
   */
  firstConnect(): Promise<LaneReport>;
  /**
   * Row 026-108 S1 (#343): an explicit request (`squeal retry`, `squeal
   * run`, a proof's ask). A lane down after a loss or a refusal connects
   * now, past its backoff, so the request's runs and planning wait for that
   * connect instead of answering with the outage last seen. A lane that
   * never connected, one closed, one ready, connecting or asleep, and one
   * whose slow disk waits for its recheck are left as they are.
   */
  reachNow(): void;
}

const BACKOFF_MS = [30_000, 60_000, 120_000, 300_000, 600_000];

const NOTHING: InvalidateResult = { recreatedProjects: [] };

/** Row 011-486: how much each kind tells the host; a later kind replaces an earlier one it tells no less than. */
const WEIGHT: Readonly<Record<InvalidatedPath["kind"], number>> = {
  touch: 0,
  change: 1,
  add: 2,
  delete: 2,
};

/**
 * Row 011-486 (gh-348): what `before` and then `after` of one path leave
 * queued. A change or touch never hides an add or delete, whose structural
 * invalidation drops the runner's test-file listing there; a touch never
 * hides a change, whose contents the tree must receive. Review 0.1.767 B2:
 * a named touch never hides one from the disk, which the host must hear.
 */
function coalesced(before: InvalidatedPath | undefined, after: InvalidatedPath): InvalidatedPath {
  return before === undefined || weight(after) >= weight(before) ? after : before;
}

function weight(path: InvalidatedPath): number {
  return path.named === true ? -1 : WEIGHT[path.kind];
}

/** No lease to hold: a machine that keeps no `.git` current. */
const NO_LEASE: Promise<() => void> = Promise.resolve(() => {});

/** `ready`'s answer when the run's cancel aborted while it waited for a connect. */
const CANCELLED = Symbol("cancelled");

type State =
  | { readonly kind: "connecting" }
  /** B7: closed for sleep (`going`: the machine is being asked); the next run connects. */
  | { readonly kind: "asleep"; readonly going: boolean }
  | { readonly kind: "ready"; readonly host: RemoteHost; proven: boolean }
  | {
      readonly kind: "down";
      readonly since: number;
      readonly retryAt: number;
      readonly refused: boolean;
      /** Row 026-59: a slow disk refused it; the next connect, from `retryAt`, measures it again. */
      readonly diskCheck: boolean;
    };

/** An outcome that ends a tier's remote run before its proof (`attempt`). */
type Ended =
  | { readonly refused: string }
  | { readonly lost: RunReport }
  | { readonly cancelled: RunReport };

/** One attempt's proof: its proven part, and what taints the rest (`null`: nothing). */
interface Attempt {
  readonly ran: boolean;
  readonly split: ProofSplit | null;
  readonly syncable: readonly string[];
  /** Row 026-38: the unsyncable paths that exist only on the remote. */
  readonly remoteOnly: readonly string[];
  readonly part: ProvenPart | null;
  /** Row 026-111: the observations the split read, so the retry limit finds what each path taints. */
  readonly observed?: readonly ObservedInputs[] | undefined;
}

/** What a tier's attempts kept and refused so far. */
interface Tally {
  readonly parts: ProvenPart[];
  readonly ignoredFiles: TestFileRef[];
  readonly ignored: Set<string>;
  /** Row 026-38: the paths of `ignored` that exist only on the remote. */
  readonly remoteOnly: Set<string>;
  /** Row 026-107: the `testFileId`s of `ignoredFiles` a remote-only path taints. */
  readonly remoteOnlyFiles: Set<string>;
  /**
   * Row 026-111: the syncable paths that differed again on the last
   * attempt after an earlier one sent them again (`resent`).
   */
  stayed: readonly string[];
  /**
   * Review 0.1.760 B2: files a syncable path still tainted at the retry
   * limit though a git-ignored one tainted them too; refused as stayed.
   */
  readonly stayedFiles: TestFileRef[];
  /** Row 026-111: the syncable paths an attempt of the tier sent again. */
  readonly resent: Set<string>;
  /**
   * Row 026-111: files only paths new on the last attempt tainted. Never
   * blamed on the remote: withheld, so the scheduler queues them again.
   */
  readonly deferredFiles: TestFileRef[];
}

/** `local` with its background runs on the remote `connect` reaches. */
export function withRemoteLane(options: RemoteLaneOptions): RemoteLaneRunner {
  const { local, target } = options;
  const here = options.here ?? local;
  const tiers = options.lanes ?? DEFAULT_TIERS;
  const tiersName = tiersText(tiers);
  const activity = options.activity ?? (() => {});
  const now = options.now ?? Date.now;
  const backoff = options.backoffMs ?? BACKOFF_MS;
  const remotePlans = options.planning === "remote";
  const remoteKey = options.environmentMode === "remote-key";
  /** Spec 026 D10: the remote's verified core while ready or asleep under `remote-key`. */
  let remoteCore: CoreEnvironmentInputs | null = null;
  const localCore = (): CoreEnvironmentInputs =>
    coreEnvironmentInputs({
      squealVersion: options.version,
      installedDependencies: "",
      allowlist: [],
    });
  let state: State = { kind: "down", since: now(), retryAt: 0, refused: false, diskCheck: false };
  let failures = 0;
  let notRun = 0;
  /** Row 026-30: files were left not run since the lane was last ready (`onRecovered`). */
  let hadOutage = false;
  /** Row 026-108 S2: the lane was ready once; only the first ready connect reads `outageBefore`. */
  let wasReady = false;
  /** Row 026-30: `count` more files left not run, an outage a later ready recovers from. */
  const leftNotRun = (count: number) => {
    notRun += count;
    if (count > 0) hadOutage = true;
  };
  /** Remote runs in flight: a sleep waits for none (B7). */
  let remoteRuns = 0;
  /** D8.3: planning calls and invalidations on the remote in flight: a sleep waits for none. */
  let planningCalls = 0;
  /** Review 0.1.619 B3: refreshes of the machine's `.git` in flight: a sleep waits for none. */
  let refreshes = 0;
  /** D8.3: the runner here was asked (a run here, or planning here): it gets each invalidation. */
  let opened = !remotePlans;
  /**
   * D8.3 (row 026-109): the last planning call fell back here. While it did and the remote is not
   * ready, an invalidation here counts as a call (021 D20.2) and reopens a closed host; else the
   * host here only runs, and an edit neither holds it up nor starts it (`invalidateIfLive`).
   */
  let plannedHere = false;
  /**
   * Row 011-493 (026 D8.3, amended 2026-12-06): the ready host a connect started, which has
   * not answered a listing yet; each invalidation that reaches it asks for one, until one does
   * (`PlanningContext.listed`), so a failed or abandoned call loses nothing.
   */
  let unlisted: RemoteHost | null = null;
  let closed = false;
  /** Row 021-46: the workers the remote machine last granted a background run or named batch; `null` before one. */
  let lastGrant: number | null = null;
  /** Ends when a sleep in flight asked its machine; a planning call waits for it. */
  let sleepEnd: Promise<void> = Promise.resolve();
  let why = "not connected yet";
  /** D12.1: when the current connection's first run was proven; `null` before. */
  let provenAt: number | null = null;
  /** D12.1: whether the lane ever started a connect: before, it is `not connected`. */
  let tried = false;
  /** The connect in flight, which a run of an `awaitConnect` lane waits for. */
  let connecting: Promise<void> = Promise.resolve();
  /** Aborted at `close`: a connect not yet started starts no host. */
  const closing = new AbortController();
  /** The host a connect reached and still compares: `close` closes it at once. */
  let comparing: RemoteHost | null = null;
  /**
   * Row 026-23: the host the lane's state stands on, from its compare until
   * it goes down; a `down` for any other host only closes it.
   */
  let standing: RemoteHost | null = null;
  /** Row 026-23: makes each admission attempt's token unique (`AdmitAsk.token`). */
  let attempts = 0;
  /** Paths invalidated since the last remote run, by path; sent before the next. */
  const pending = new Map<string, InvalidatedPath>();
  const queue = (paths: readonly InvalidatedPath[]) => {
    for (const path of paths) pending.set(path.path, coalesced(pending.get(path.path), path));
  };
  /** D9: a proven remote report's coverage records, until its tier keeps them. */
  const coverageOf = new WeakMap<RunReport, readonly RemoteRecord[]>();
  /**
   * Row 026-111: each remote reply's `expected` blobs, the tree here its
   * run started on, which the host checked before it ran.
   */
  const sentOf = new WeakMap<RemoteRunReply, Blobs>();
  /** D13.2: the per-file commands the last ready host's connect looked for; `null` before one. */
  let commandsKnown: CommandsThere | null = null;
  let commandsSaid: string | null = null;
  const commandRoute = memoCommandRoute(
    options.requiredCommands ?? (() => []),
    () => commandsKnown,
    target,
  );
  /** D13.2: the globs kept here now, their line said once it changes. */
  const commandsHere = () => {
    const { globs, text } = commandRoute();
    if (text !== commandsSaid && (text !== null || commandsSaid !== null)) {
      commandsSaid = text;
      (options.commands ?? options.status)(
        text ?? `${target} has every command requires.commands names for its test files`,
      );
    }
    return globs;
  };
  const runsRemotely = (tier: RemoteTier, file: TestFileRef) =>
    tiers.includes(tier) &&
    !closed &&
    (state.kind === "ready" || options.whenLost === "not-run") &&
    route.split([file]).there.length === 1;
  const route = repositoryRoute(
    options.needsRepository ?? (() => []),
    options.repository ?? options.status,
    options.hasGitRepository ?? (() => false),
    options.alwaysLocal ?? (() => []),
    commandsHere,
  );

  /**
   * The remote cannot take runs: closed, and tried again after a backoff.
   * Row 026-23: a `host` already down, or one the lane moved on from, is
   * only closed: no second failure, no new reason, no newer host down.
   */
  const down = (reason: string, refused: boolean, host?: RemoteHost, recheckAt?: number) => {
    void host?.adapter.close().catch(() => {});
    if (host !== undefined && host !== standing) return;
    standing = null;
    remoteCore = null;
    const since = state.kind === "down" ? state.since : now();
    why = reason;
    // Row 026-59 (review 0.1.676 B2): a slow disk is connected again at its own recheck, which the
    // connection backoff never moves; only a connection that failed counts toward that backoff.
    const retryAt = recheckAt ?? now() + (backoff[Math.min(failures, backoff.length - 1)] ?? 0);
    state = { kind: "down", since, retryAt, refused, diskCheck: recheckAt !== undefined };
    if (recheckAt === undefined) failures++;
    if (!refused) options.lost?.();
    options.log(`remote ${target}: ${reason}`);
    tell();
  };
  const tell = () => {
    if (state.kind !== "down") return;
    const then = options.whenLost === "local" ? "running here" : `${notRun} files not run`;
    options.status(
      state.refused
        ? `remote ${target} refused: ${why}; ${then}`
        : `remote ${target} unreachable since ${new Date(state.since).toISOString()} (${why}); ${then}`,
    );
  };
  const connect = () => {
    state = { kind: "connecting" };
    standing = null;
    tried = true;
    provenAt = null;
    pending.clear();
    activity();
    connecting = options
      .connect(closing.signal)
      .then(compareFirst)
      .catch((error: unknown) => {
        // Spec 021 D19.1: a command the tests need, missing there, is a refusal, not a loss.
        if (state.kind === "connecting") {
          down(
            error instanceof Error ? error.message : String(error),
            error instanceof RemoteRefusal,
            undefined,
            error instanceof DiskRefusal ? error.recheckAt : undefined,
          );
        }
      });
  };

  /**
   * Row 021-24 (`boat-trial.md` D3): a connected remote takes no run before
   * its environment is compared; a refusal is named now, not at its first
   * run. Each run compares again (review 0.1.442 B1).
   */
  const compareFirst = async (host: RemoteHost) => {
    const closed = () => host.adapter.close().catch(() => {});
    if (state.kind !== "connecting") return closed();
    options.status(`remote ${target}: connected (Node ${host.node}), not yet compared`);
    comparing = host;
    standing = host;
    const unequal = await sendPending(host)
      .then(() => compared(host))
      .then(async (found) => {
        // D8.3: the remote's first `affected` is slow (6 to 8 s); it is paid before ready.
        if (found.differences.length === 0 && remotePlans) await warm(host);
        return found.differences;
      })
      .catch((error: Error) => [error.message]);
    // Unless `close` took it meanwhile, and closed it.
    const ours = comparing === host;
    comparing = null;
    // Closed meanwhile: this host is no one's.
    if (state.kind !== "connecting") await (ours ? closed() : undefined);
    else if (runnerHostGone(host.adapter)) down("the host ended", false, host);
    else if (unequal.length > 0) down(unequal.join("; "), true, host);
    else {
      state = { kind: "ready", host, proven: false };
      // Row 011-493: a new host globs afresh; a file an earlier listing missed is listed again.
      if (remotePlans) unlisted = host;
      commandsKnown = host.commands ?? null;
      commandsHere();
      options.status(
        remoteKey && remoteCore !== null
          ? remoteKeyStatusLine(target, remoteCore)
          : `remote ${target}: ${tiersName} runs ${remotePlans ? "and planning " : ""}of ${local.name} go there (Node ${host.node}; environment equal)`,
      );
      const first = !wasReady;
      wasReady = true;
      if (hadOutage || (first && options.outageBefore?.() === true)) {
        hadOutage = false;
        options.onRecovered?.();
      }
    }
  };

  /** D8.3: the host's first `affected`; a failure is logged, and the calls that follow say it. */
  const warm = (host: RemoteHost) =>
    host.adapter
      .affected([])
      .then(() => {})
      .catch((error: Error) =>
        options.log(`remote ${target}: its first affected failed: ${error.message}`),
      );

  /** In-flight `sendPending` for a host, so concurrent planning calls wait for tree writes. */
  let sending: { readonly host: RemoteHost; readonly done: Promise<InvalidateResult> } | null =
    null;

  /** The paths invalidated since the last message to the host, sent now; the host's answer. */
  const sendPending = async (host: RemoteHost): Promise<InvalidateResult> => {
    while (sending !== null && sending.host === host) {
      const prev = sending.done;
      await prev.catch(() => {});
      if (sending?.done === prev) break;
    }
    const queued = [...pending.values()];
    if (queued.length === 0) return NOTHING;
    pending.clear();
    // Row 011-486: a rejected message loses none of its paths; the next one carries them.
    // After a host ended, the connect that follows clears them and sends the whole tree.
    const done = host.adapter.invalidate(queued).catch((error: unknown) => {
      for (const path of queued) {
        const newer = pending.get(path.path);
        pending.set(path.path, newer === undefined ? path : coalesced(path, newer));
      }
      throw error;
    });
    const entry = { host, done };
    sending = entry;
    try {
      return await done;
    } finally {
      if (sending === entry) sending = null;
    }
  };

  /**
   * The host when it can take a run now; else `null`, and a reconnect when
   * due. A lane that `awaitConnect`s, and a planning call (`wait`), answers
   * once the connect ends, and waits for a sleep in flight first. Row
   * 026-23: `CANCELLED` when `cancel` aborts during either wait.
   */
  const ready = async (
    wait = options.awaitConnect === true,
    cancel?: AbortSignal,
  ): Promise<RemoteHost | null | typeof CANCELLED> => {
    if (wait && state.kind === "asleep" && state.going) {
      if (await cancelledFirst(sleepEnd, cancel)) return CANCELLED;
    }
    return reach(wait, cancel);
  };
  const reach = async (
    wait: boolean,
    cancel?: AbortSignal,
  ): Promise<RemoteHost | null | typeof CANCELLED> => {
    if (state.kind === "down" && now() >= state.retryAt) connect();
    if (state.kind === "asleep" && !state.going) connect();
    if (state.kind === "connecting" && wait) {
      if (await cancelledFirst(connecting, cancel)) return CANCELLED;
    }
    const current = state as State;
    if (current.kind !== "ready") return null;
    const { host } = current;
    if (runnerHostGone(host.adapter)) {
      down("the host ended", false, host);
      return null;
    }
    return host;
  };
  /** A planning call's host: it waits, uncancelled. */
  const planningHost = async (): Promise<RemoteHost | null> => {
    const host = await ready(true);
    return host === CANCELLED ? null : host;
  };

  const blobCache = createBlobCache(options.root, now);
  const installedCache = createInstalledFingerprintCache(options.root, now);
  /** The host whose passing check `onVerified` was told of (D26.1). */
  let verifiedHost: RemoteHost | null = null;
  const compared = async (host: RemoteHost) => {
    const result = await compareRemoteEnvironment(host, {
      ...options,
      blobCache,
      installedCache,
      // Row 026-40: a config or setup file difference is sent again once, as a proof difference.
      resend: async (paths) => {
        queue(paths.map((path) => ({ path, kind: "change" as const })));
        await sendPending(host);
      },
    });
    if (remoteKey && result.differences.length === 0 && result.remoteCore !== null) {
      remoteCore = result.remoteCore;
      // D26.1: once per connect; a run's check on the same host tells nothing again.
      if (verifiedHost !== host) {
        verifiedHost = host;
        const { nodeVersion, platform, arch } = remoteCore;
        options.onVerified?.({ nodeVersion, platform, arch });
      }
    }
    return result;
  };
  const blobsHere = (paths: readonly string[]) => blobCache.blobs(paths);

  /**
   * The remote's run, proven over a current environment, file by file (row
   * 026-24): the proven files' results, and the refused files with why;
   * `refused` alone when no file was proven, after a differing environment
   * (then down) or a refusal of every file; `lost` when the host ended
   * during it or its admission (then down), with its incomplete report;
   * `cancelled` during its admission. A lost, cancelled or environment-refused
   * retry keeps nothing of the tier, as before. A syncable difference sends
   * the files again and retries their files once; a git-ignored one refuses
   * its files at once.
   */
  const remoteRun = async (
    host: RemoteHost,
    testFiles: readonly TestFileRef[],
    run: RunOptions,
  ): Promise<RemoteOutcome> => {
    const inputs = await runInputs(host, testFiles, run.runId).catch((error: Error) => error);
    if (!(inputs instanceof Error)) return attemptTier(host, testFiles, run, inputs);
    if (!runnerHostGone(host.adapter)) throw inputs;
    down("the host ended", false, host);
    return { lost: lostReport(testFiles) };
  };

  /**
   * The tier's attempts over `testFiles`, at most one retry: the one place
   * that decides whether another attempt starts. None starts after a proven
   * part that failed to start (`setupFailed`).
   */
  const attemptTier = async (
    host: RemoteHost,
    testFiles: readonly TestFileRef[],
    run: RunOptions,
    inputs: RunInputs,
  ): Promise<RemoteOutcome> => {
    const tally: Tally = {
      parts: [],
      ignoredFiles: [],
      ignored: new Set(),
      remoteOnly: new Set(),
      remoteOnlyFiles: new Set(),
      stayed: [],
      stayedFiles: [],
      resent: new Set(),
      deferredFiles: [],
    };
    let remaining = testFiles;
    let counted = 0;
    do {
      const step = await attempt(host, remaining, run, inputs);
      if (!("ran" in step)) return step;
      // Review 0.1.634 B1: a report holds one setup failure; no attempt runs after it.
      if (failedToStart(tally, step)) {
        return setupFailed(host, tally, remaining, step, inputs.all.length);
      }
      const onward = next(tally, remaining, step, counted, inputs);
      remaining = onward.again;
      counted += onward.spent ? 1 : 0;
    } while (remaining.length > 0 && again("differs", counted));
    return settled(host, tally, [...remaining, ...tally.stayedFiles], inputs.all.length, run);
  };

  /** `step`'s proven part, kept in `tally`; whether its run failed to start. */
  const failedToStart = (tally: Tally, { part }: Attempt): boolean => {
    if (part === null) return false;
    tally.parts.push(part);
    return part.report.startupFailure !== undefined;
  };

  /**
   * Review 0.1.634 B1 (review 0.1.457 B3): the tier's remote run after an
   * attempt whose proven part failed to start. Its syncable differences go
   * with the next message to the host; every file not proven, retried or
   * refused by this attempt or an earlier one, joins that setup failure's
   * files (`deferredTo`), so the scheduler queues it again. No later
   * attempt, and no run here, starts; nothing is refused.
   */
  const setupFailed = (
    host: RemoteHost,
    tally: Tally,
    files: readonly TestFileRef[],
    { split, syncable }: Attempt,
    paths: number,
  ): RunReport => {
    if (syncable.length > 0) {
      options.log(`remote ${target}: tree differs at ${shown(syncable)}; the next run sends it`);
      queue(syncable.map((path) => ({ path, kind: "change" as const })));
    }
    const unproved = split === null ? [] : files.filter((file) => !split.proven.includes(file));
    // A part's setup failure ends the parts, so it is the joined report's.
    const joined = joinParts(tally.parts, `remote ${target}`) as ProvenPart;
    proven(host, paths);
    const listed = new Set(joined.report.startupFailure?.testFiles.map(testFileId));
    const later = [...tally.ignoredFiles, ...unproved].filter((f) => !listed.has(testFileId(f)));
    const report = later.length === 0 ? joined.report : deferredTo(joined.report, later);
    if (joined.coverage.length > 0) coverageOf.set(report, joined.coverage);
    return report;
  };

  /**
   * The files of `files` that run again after one attempt, with the tally's
   * refusals; `spent` when the attempt counts against the one retry (a
   * host's refusal of git-ignored inputs alone does not). Review 0.1.760
   * B2: at the retry limit (`counted` attempts before this one), a file a
   * syncable path still taints stays refused as a stayed tree, though a
   * git-ignored path taints it too; one a remote-only path taints stays
   * with that refusal. Row 026-111: at the limit a tree stays different
   * only at a path an earlier attempt sent again; a file no such path
   * taints is withheld (`deferredFiles`), and every differing path goes
   * with the next run's message, as no attempt of this tier sends it.
   */
  const next = (
    tally: Tally,
    files: readonly TestFileRef[],
    { ran, split, syncable, remoteOnly, observed }: Attempt,
    counted: number,
    inputs: RunInputs,
  ): { readonly again: readonly TestFileRef[]; readonly spent: boolean } => {
    if (split === null) return { again: [], spent: true };
    const spent = ran || syncable.length > 0 || split.unsyncable.length === 0;
    const limit = !again("differs", counted + (spent ? 1 : 0));
    // Before the run, an untainted file has not run yet: it goes again with the retried ones.
    const retried = ran ? split.retry : files.filter((file) => !split.unsyncable.includes(file));
    const persisted = limit ? syncable.filter((path) => tally.resent.has(path)) : [];
    const staying = taintedBy(files, inputs, observed, persisted);
    const stays = [
      ...split.syncableToo.filter((f) => !split.onlyThere.includes(f) && staying.includes(f)),
      ...(limit ? retried.filter((file) => staying.includes(file)) : []),
    ];
    tally.stayedFiles.push(...stays);
    if (limit) tally.deferredFiles.push(...retried.filter((file) => !staying.includes(file)));
    tally.ignoredFiles.push(...split.unsyncable.filter((file) => !stays.includes(file)));
    for (const file of split.onlyThere) tally.remoteOnlyFiles.add(testFileId(file));
    for (const path of split.ignored) tally.ignored.add(path);
    for (const path of remoteOnly) tally.remoteOnly.add(path);
    if (syncable.length > 0) {
      if (limit) tally.stayed = persisted;
      else for (const path of syncable) tally.resent.add(path);
      const then = limit ? "the next run sends it" : "sending again";
      options.log(`remote ${target}: tree differs at ${shown(syncable)}; ${then}`);
      queue(syncable.map((path) => ({ path, kind: "change" as const })));
    }
    if (split.unsyncable.length > 0) {
      options.log(
        `remote ${target}: ${unsyncableReason(split.ignored, tally.remoteOnly)}; refused ${split.unsyncable.map((f) => f.path).join(", ")}`,
      );
    }
    return { again: limit ? [] : retried, spent };
  };

  /**
   * What the attempts came to: the proven parts as one report, and the
   * refused files with why. Row 026-107 (D8.5): under `ignoredInputs`
   * `"here"`, the files refused only for git-ignored inputs that exist here
   * run here now, and their report joins the proven parts. Review 0.1.760
   * B1: a cancelled tier (`run.signal` or `run.stop`) starts no such run and
   * refuses nothing (`cancelledTier`).
   */
  const settled = async (
    host: RemoteHost,
    tally: Tally,
    stayed: readonly TestFileRef[],
    paths: number,
    run: RunOptions,
  ): Promise<RemoteOutcome> => {
    const joined = joinParts(tally.parts, `remote ${target}`);
    if (joined !== null) {
      proven(host, paths);
      if (joined.coverage.length > 0) coverageOf.set(joined.report, joined.coverage);
    }
    const runsHere = (options.ignoredInputs?.() ?? "here") === "here";
    const here = runsHere
      ? tally.ignoredFiles.filter((file) => !tally.remoteOnlyFiles.has(testFileId(file)))
      : [];
    const unsyncable = tally.ignoredFiles.filter((file) => !here.includes(file));
    const local = await ignoredHere(here, run);
    if (cancelOf(run)?.aborted === true) {
      const left = [
        ...(local === null ? here : []),
        ...unsyncable,
        ...stayed,
        ...tally.deferredFiles,
      ];
      return cancelledTier(joined, local, left);
    }
    tellSettled(tally, stayed, here, unsyncable);
    const proved = local === null ? (joined?.report ?? null) : withHere(joined, local);
    const report = withDeferred(proved, tally.deferredFiles);
    const refusedPaths = runsHere ? [...tally.remoteOnly] : [...tally.ignored];
    const reasons = [
      ...(unsyncable.length > 0 ? [unsyncableReason(refusedPaths, tally.remoteOnly)] : []),
      ...(stayed.length > 0 ? [stayedReason(tally.stayed)] : []),
    ];
    const files = [...unsyncable, ...stayed];
    if (files.length === 0 && report !== null) return report;
    if (report === null) return { refused: reasons.join("; ") };
    return { partial: report, refused: reasons.join("; "), files };
  };

  /**
   * Row 026-107: the run here of the files refused only for git-ignored
   * inputs; `null` when none ran: none to run, or a cancel came before
   * the run started (review 0.1.760 B1; `runHere` answers a cancelled run).
   */
  const ignoredHere = async (
    here: readonly TestFileRef[],
    run: RunOptions,
  ): Promise<RunReport | null> => {
    if (here.length === 0 || cancelOf(run)?.aborted === true) return null;
    const report = await runHere(here, run, "ignored");
    return report.notRun?.kind === "cancelled" ? null : report;
  };

  /**
   * Review 0.1.760 B1: a cancelled tier's outcome. Its proven parts, and a
   * run here that started before the cancel, stand; the `left` files stay
   * uncompleted, so the scheduler queues them again. It refuses nothing, so
   * no loss fallback runs them here after the cancel either.
   */
  const cancelledTier = (
    joined: ProvenPart | null,
    local: RunReport | null,
    left: readonly TestFileRef[],
  ): RemoteOutcome => {
    if (left.length > 0) {
      options.log(
        `remote ${target}: cancelled; ${left.map((f) => f.path).join(", ")} not run here`,
      );
    }
    const report = local === null ? (joined?.report ?? null) : withHere(joined, local);
    return report === null ? { cancelled: cancelledRun() } : report;
  };

  /**
   * Row 026-111: `report` with `deferred` withheld: a path new on the last
   * attempt tainted them, so the scheduler queues them again, counted as a
   * discarded run, and the next run sends that path; `report` alone when
   * none. A tier with no other report withholds them alone.
   */
  const withDeferred = (
    report: RunReport | null,
    deferred: readonly TestFileRef[],
  ): RunReport | null => {
    if (deferred.length === 0) return report;
    options.log(`remote ${target}: ${deferred.map((f) => f.path).join(", ")} run again later`);
    if (report === null) return withheld(deferred, 0);
    const kept = { ...report, withheld: [...(report.withheld ?? []), ...deferred] };
    const coverage = coverageOf.get(report);
    if (coverage !== undefined) coverageOf.set(kept, coverage);
    return kept;
  };

  /** Row 026-107: the proven parts and the run here of ignored-input files, as one report. */
  const withHere = (joined: ProvenPart | null, local: RunReport): RunReport => {
    if (joined === null) return local;
    const report = merge([
      { adapter: { name: `remote ${target}` }, report: joined.report },
      { adapter: { name: "here" }, report: local },
    ]);
    if (joined.coverage.length > 0) coverageOf.set(report, joined.coverage);
    return report;
  };

  /**
   * The tier's one status line (D17): the refused files and what the policy
   * did with them, then the files that ran here for git-ignored inputs;
   * the log names those files.
   */
  const tellSettled = (
    tally: Tally,
    stayed: readonly TestFileRef[],
    here: readonly TestFileRef[],
    unsyncable: readonly TestFileRef[],
  ) => {
    const then = options.whenLost === "local" ? "ran it here" : "not run";
    const ignoredPaths = [...tally.ignored].filter((path) => !tally.remoteOnly.has(path));
    const parts: string[] = [];
    // Row 026-40: the status names the paths and the way out.
    if (stayed.length > 0) parts.push(`${stayedStatus(tally.stayed)}; ${then}`);
    else if (unsyncable.length > 0 && ignoredPaths.length > 0 && here.length === 0) {
      const notRun = options.whenLost !== "local";
      parts.push(ignoredRefusedStatus(unsyncable.length, ignoredPaths, then, notRun));
    } else if (unsyncable.length > 0) {
      parts.push(
        `refused ${unsyncable.length} files whose inputs exist only on the remote; ${then}`,
      );
    }
    if (here.length > 0) {
      parts.push(ignoredHereStatus(here.length, ignoredPaths));
      options.log(
        `remote ${target}: ran ${here.map((f) => f.path).join(", ")} here, whose git-ignored inputs are not synced to remote`,
      );
    }
    if (parts.length > 0) options.status(`remote ${target}: ${parts.join("; ")}`);
  };

  /**
   * One attempt over `files`: the environment compared, the run admitted
   * and sent, and its proof split file by file; `ran` is false when the
   * host refused it before the run. Lost, cancelled or an unequal
   * environment end the tier's run.
   */
  const attempt = async (
    host: RemoteHost,
    files: readonly TestFileRef[],
    run: RunOptions,
    inputs: RunInputs,
  ): Promise<Attempt | Ended> => {
    await sendPending(host);
    // Review 0.1.442 B1: equal for this run, after the revision's files and any install
    // reached the host; the remote changes only through these messages, sent in turn.
    const { differences: unequal, remoteCore: runCore } = await compared(host);
    if (runnerHostGone(host.adapter)) {
      down("the host ended", false, host);
      return { lost: lostReport(files) };
    }
    if (unequal.length > 0) {
      down(unequal.join("; "), true, host);
      return { refused: unequal.join("; ") };
    }
    const need = new Map(files.map((file) => [file, options.createdByRun?.(file) ?? []]));
    const asked = [...new Set([...need.values()].flat())].sort();
    const reply = await admittedRun(host, files, run, inputsFor(inputs, files), asked);
    if ("lost" in reply || "cancelled" in reply) return reply;
    if (runnerHostGone(host.adapter)) return { lost: cutShort(host, reply, files) };
    const ran = reply.refused === undefined;
    const { differ, observed } = ran
      ? await differing(reply, inputsFor(inputs, files), sentOf.get(reply) ?? {})
      : { differ: reply.refused ?? [], observed: undefined };
    // Row 026-28: every file of a remote report ran there; a failure of one names it.
    const raw = {
      ...stripped(reply),
      remote: options.remoteLabel?.() ?? target,
      ...(ran ? remoteUnmade(reply, need) : {}),
    };
    const report = remoteKey && runCore !== null ? tagReportCore(raw, runCore) : raw;
    if (ran && differ.length === 0) {
      const part = provenPart(report, reply.coverage, []);
      return { ran, split: null, syncable: [], remoteOnly: [], part };
    }
    const { syncable, remoteOnly, split } = await splitBy(files, inputs, reply, differ, observed);
    const unproved = files.filter((file) => !split.proven.includes(file));
    const part =
      ran && split.proven.length > 0 ? provenPart(report, reply.coverage, unproved) : null;
    return { ran, split, syncable, remoteOnly, part, observed };
  };

  /**
   * The paths whose blob ids after a run differ from this worktree's, of
   * those the files' keys keep (row 026-38): every `expected` path, and an
   * observed one only when its file's key keeps it (`keptObservations`),
   * with those observations. Row 026-111: less the paths edited here
   * during the run (`editedHere`, against `sent`, the tree the run started
   * on), which the scheduler's supersede and D5 checks decide.
   */
  const differing = async (
    reply: RunReport & RemoteRunReply,
    expected: readonly string[],
    sent: Blobs,
  ): Promise<{ differ: string[]; observed: readonly ObservedInputs[] | undefined }> => {
    const proof = reply.proof ?? {};
    const after = await blobsHere(Object.keys(proof));
    const moved = Object.keys(after).filter((path) => after[path] !== proof[path]);
    const edited = new Set(editedHere(moved, sent, proof));
    if (edited.size > 0) {
      options.log(
        `remote ${target}: ${shown([...edited])} changed here during the run; the proof leaves it to the scheduler`,
      );
    }
    const raw = moved.filter((path) => !edited.has(path));
    if (raw.length === 0 || reply.observed === undefined) {
      return { differ: raw, observed: reply.observed };
    }
    const observed = await keptObservations(reply.observed, raw, options.provenObserved);
    const kept = new Set([...expected, ...observed.flatMap((o) => o.paths)]);
    return { differ: raw.filter((path) => kept.has(path)), observed };
  };

  /**
   * `differ` split by the sync boundary (D10), read afresh, and `files` by
   * what taints each. When Git cannot answer, every path counts as one a
   * resend repairs, as before row 026-24.
   */
  const splitBy = async (
    files: readonly TestFileRef[],
    inputs: RunInputs,
    reply: RunReport & RemoteRunReply,
    differ: readonly string[],
    observed: readonly ObservedInputs[] | undefined,
  ) => {
    blobCache.evict(differ);
    const [inTree, here] = await Promise.all([
      treePathsFor(options.root, differ).catch(() => new Set(differ)),
      blobsHere(differ),
    ]);
    const kinds = classify(differ, inTree, here, new Set(reply.unsynced ?? []));
    return {
      syncable: kinds.syncable,
      remoteOnly: kinds.remoteOnly ?? [],
      split: splitProof(files, inputs, observed, kinds),
    };
  };

  /**
   * The paths a run's proof covers: its files' closures and the config files,
   * planned here, or under D8.3 by the host, after the queued paths reached it,
   * and each file's declared inputs, always this worktree's (row 018-106).
   */
  const runInputs = async (
    host: RemoteHost,
    testFiles: readonly TestFileRef[],
    runId: string,
  ): Promise<RunInputs> => {
    // Review 0.1.800 B1: the run's own selection, read before any planning wait.
    const declared = testFiles.map((file) => options.declaredInputs?.(file, runId) ?? []);
    const planner = remotePlans ? host.adapter : local;
    if (remotePlans) await sendPending(host);
    const closures = await Promise.all(testFiles.map((file) => planner.closure(file)));
    const configs = (await planner.environment()).flatMap((r) => r.files);
    return runInputsOf(
      testFiles,
      closures.map((c, i) => [...c.paths, ...(declared[i] ?? [])]),
      configs,
    );
  };

  /**
   * D18 (row 021-21): the run admitted by the remote machine and sent there.
   * A run that came after its grant went back did not start (review 0.1.445
   * R1): the machine is asked again, up to `RETRY.late` times in a row, then
   * the remote counts as lost. Row 026-30: the run holds the Git lease from
   * its grant to its end.
   */
  const admittedRun = async (
    host: RemoteHost,
    testFiles: readonly TestFileRef[],
    run: RunOptions,
    inputs: readonly string[],
    createdByRun: readonly string[],
  ): Promise<
    (RunReport & RemoteRunReply) | { readonly lost: RunReport } | { readonly cancelled: RunReport }
  > => {
    for (let late = 1; ; late++) {
      // Row 026-23: this attempt's own grant, which no concurrent tier's look drops.
      const token = `${run.runId}:${++attempts}`;
      const grant = await admitRun((ask) => host.admit(ask), testFiles, run, {
        token,
        tierWidth: (file, grant) => local.traits.tierWidth(file, grant),
        everyMs: options.admitEveryMs ?? ADMIT_EVERY_MS,
        log: (line) => options.log(`remote ${target}: ${line}`),
        exit: options.exitSignal,
      }).catch((error: Error) => error);
      if (grant instanceof Error) {
        down(runnerHostGone(host.adapter) ? "the host ended" : grant.message, false, host);
        return { lost: lostReport(testFiles) };
      }
      if (grant === null) return { cancelled: cancelledRun() };
      // Only named batches carry permits on the edit route. Ordinary edits need not fill the lane.
      if ((run.background === true || run.permits !== undefined) && grant > 0) lastGrant = grant;
      // Row 026-30: the Git lease from the grant on, never across the wait for permits.
      const end = await (options.gitLease?.() ?? NO_LEASE);
      const { permits: _permits, ...sent } = run;
      let started: Blobs = {};
      const reply = await blobsHere(inputs)
        .then((expected) => {
          started = expected;
          return host.adapter.run(testFiles, {
            ...sent,
            workers: grant,
            expected,
            admitted: true,
            admitToken: token,
            ...(createdByRun.length === 0 ? {} : { createdByRun }),
          } as RunOptions) as Promise<RunReport & RemoteRunReply>;
        })
        .finally(end);
      if (reply.unadmitted !== true) {
        sentOf.set(reply, started);
        return reply;
      }
      if (!again("late", late)) {
        down(`its machine's grant went back before the run came, ${RETRY.late} times`, false, host);
        return { lost: lostReport(testFiles) };
      }
      options.log(
        `remote ${target}: its machine's grant went back before the run came; asking again`,
      );
    }
  };

  /**
   * The report of a run whose host ended under it, which goes down. Row
   * 026-23: one the host's end cut short stays lost, never `completed`;
   * only a report that names its end, such as a timeout, is kept. Review
   * 0.1.637 B1: under `not-run` the host's own cause is wrapped in the
   * lane's loss text, so the daemon's recovery queues the files again; a
   * timeout keeps its end.
   */
  const cutShort = (
    host: RemoteHost,
    reply: RunReport & RemoteRunReply,
    testFiles: readonly TestFileRef[],
  ): RunReport => {
    const cause = reply.failure ?? "the host ended";
    down(cause, false, host);
    if (options.whenLost === "not-run") {
      const lost = lostReport(testFiles, cause);
      return reply.end === "timed-out"
        ? { ...lost, end: "timed-out", durationMs: reply.durationMs }
        : lost;
    }
    const named = reply.end !== "completed" && reply.failure != null;
    return named ? stripped(reply) : lostReport(testFiles);
  };

  /**
   * A lost run's report with nothing in it: every check of the tier
   * `unknown`. Row 026-30 (#278): under `not-run` it names `reason`, the
   * lane's own by default, the policy and how the files run again.
   */
  const lostReport = (testFiles: readonly TestFileRef[], reason = why): RunReport =>
    remoteLostRun(target, testFiles.length, reason, options.whenLost);

  /** Status names the first proven run of a connection; later ones go to the log alone. */
  const proven = (host: RemoteHost, paths: number) => {
    options.log(`remote ${target}: run proven over ${paths} paths`);
    if (state.kind !== "ready" || state.host !== host || state.proven) return;
    state.proven = true;
    provenAt = now();
    const at = new Date(provenAt).toISOString();
    options.status(
      remoteKey && remoteCore !== null
        ? `${remoteKeyStatusLine(target, remoteCore)}; proven at ${at} (blob ids equal before and after)`
        : `remote ${target}: ${tiersName} runs of ${local.name} go there; proven at ${at} (blob ids equal before and after)`,
    );
  };

  /**
   * Shared local dispatch boundary (review 0.1.760 B1, row 021-46, review
   * 0.1.774 B3): checks cancellation both before waiting for local permits
   * (`LocalPermits.back`) and immediately after the grant resolves, so a
   * cancelled tier never opens or enters the local adapter.
   */
  const runLocal = async (
    testFiles: readonly TestFileRef[],
    run: RunOptions,
    dir?: string,
  ): Promise<RunReport> => {
    const { permits, ...rest } = run;
    const cancel = cancelOf(run);
    const cancelled = () => cancel?.aborted === true;
    if (cancelled()) return cancelledRun();
    const workers = permits === undefined ? run.workers : await permits.back(cancel);
    if (workers === null || cancelled()) return cancelledRun();
    opened = true;
    const report = await here.run(testFiles, {
      ...rest,
      ...(dir === undefined ? {} : { logDir: join(run.logDir, dir) }),
      ...(workers === undefined ? {} : { workers }),
    });
    return remoteKey ? tagReportCore(report, localCore()) : report;
  };

  /**
   * `testFiles` run here, in the tier the scheduler admitted under the local
   * budget, in the log directory `dir` under the run's, which no other part
   * of the run uses. A run that gave its local permits back waits for them
   * again (D18, row 021-21); one that did not keeps them. A cancel before
   * the run, or during that wait, answers a cancelled run (review 0.1.760 B1).
   */
  const runHere = (
    testFiles: readonly TestFileRef[],
    run: RunOptions,
    dir: string,
  ): Promise<RunReport> => runLocal(testFiles, run, dir);

  /**
   * A run that never goes remote: here, as the scheduler admitted it, the
   * runner here now opened. Row 021-46: a background tier the scheduler
   * started for the remote holds no local permit, so a run with permits
   * waits for them here first (`LocalPermits.back`); a cancel meanwhile
   * answers a cancelled run.
   */
  const runDirect = (testFiles: readonly TestFileRef[], run: RunOptions): Promise<RunReport> =>
    runLocal(testFiles, run);

  /**
   * Row 026-30: a dropped channel under `not-run`, not a timeout (a host
   * that stopped answering), the tier's cancel or the lane's end, is worth
   * one reconnect at once: a WebSocket reset is over by then.
   */
  const droppedOnce = (lost: RunReport, run: RunOptions): boolean =>
    again("dropped", 0) &&
    options.whenLost === "not-run" &&
    lost.end !== "timed-out" &&
    run.signal?.aborted !== true &&
    run.stop?.aborted !== true &&
    !closed &&
    options.ending?.() !== true &&
    options.exitSignal?.aborted !== true;

  /**
   * Row 026-30: one connect now, past the backoff, and the tier's run there
   * once more when it is ready; `lost` stands when either fails or the
   * tier's cancel or the exit comes meanwhile. A connect a sibling tier
   * started already, or the host it reached, serves this one too.
   */
  const reconnectOnce = async (
    lost: { readonly lost: RunReport },
    testFiles: readonly TestFileRef[],
    run: RunOptions,
  ): Promise<RemoteOutcome> => {
    options.log(
      `remote ${target}: connection dropped (${why}); reconnecting once before giving up`,
    );
    if (state.kind === "down" || (state.kind === "asleep" && !state.going)) connect();
    const signals = [cancelOf(run), options.exitSignal].filter((signal) => signal !== undefined);
    const cancel = signals.length > 1 ? AbortSignal.any(signals) : signals[0];
    const host = await reach(true, cancel);
    if (host === CANCELLED || host === null) return lost;
    return remoteRun(host, testFiles, run);
  };

  /** D12.1: the lane's state as status names it. */
  const report = (): LaneReport => {
    const machine = remoteKey && remoteCore !== null ? { machine: machineText(remoteCore) } : {};
    switch (state.kind) {
      case "connecting":
        return { state: "connecting" };
      case "asleep":
        return { state: "asleep" };
      case "ready":
        return { state: "ready", ...(provenAt === null ? {} : { provenAt }), ...machine };
      default:
        if (closed || !tried) return { state: "not connected" };
        if (!state.refused) return { state: "unreachable", reason: why };
        // Row 026-59: the next disk check, not the connection backoff, is named.
        return state.diskCheck
          ? { state: "refused", reason: why, nextCheckAt: state.retryAt }
          : { state: "refused", reason: why };
    }
  };

  const busy = (): string | null => {
    if (remoteRuns > 0) return `a run is on remote ${target}`;
    if (planningCalls > 0) return `a planning call is on remote ${target}`;
    if (refreshes > 0) return `remote ${target}'s Git state is being refreshed`;
    if (state.kind === "connecting") return `remote ${target} is connecting`;
    if (state.kind === "asleep" && state.going) return `remote ${target} is going to sleep`;
    return null;
  };

  /** D8.3: a call on the remote begins; busy, and active for the idle sleep, until it ends. */
  const begin = () => {
    planningCalls++;
    activity();
    return () => {
      planningCalls--;
      activity();
    };
  };
  const ending = () => closed || options.ending?.() === true;

  /** B3: the machine's `.git` at the worktree's Git state, or known not to be, before a split. */
  const refreshRepository = async () => {
    // Called during the exit too: what it reads here then still says whether the `.git` there is current.
    if (options.refreshRepository === undefined) return;
    refreshes++;
    activity();
    await options
      .refreshRepository(closing.signal)
      .catch((error: Error) =>
        options.log(`remote ${target}: its Git state not refreshed: ${error.message}`),
      )
      .finally(() => {
        refreshes--;
        activity();
      });
  };
  /** `host` ended during a call: down, unless the lane moved on from it meanwhile. */
  const ended = (host: RemoteHost) => {
    if (state.kind === "ready" && state.host === host) down("the host ended", false, host);
  };

  /**
   * D8.3: an invalidation sent to a ready host now, its answer with the one
   * here when the runner here was asked before; while connecting, queued.
   */
  const invalidateThere = async (paths: readonly InvalidatedPath[]) => {
    const host = state.kind === "ready" ? state.host : null;
    if (state.kind === "ready" || state.kind === "connecting") {
      queue(paths);
      activity();
    }
    const ours = () => {
      if (!opened) return Promise.resolve(NOTHING);
      if (plannedHere && state.kind !== "ready") return here.invalidate(paths);
      return here.invalidateIfLive?.(paths) ?? here.invalidate(paths);
    };
    if (host === null || runnerHostGone(host.adapter)) return ours();
    const end = begin();
    let reached = true;
    const there = await sendPending(host)
      .catch((error: Error) => {
        if (!runnerHostGone(host.adapter)) throw error;
        ended(host);
        reached = false;
        return NOTHING;
      })
      .finally(end);
    const mine = await ours();
    const projects = new Set([...there.recreatedProjects, ...mine.recreatedProjects]);
    // Row 011-493: either side's listing that lacks an edited test file lists again, and so
    // does a host a connect started that has not listed yet (026 D8.3).
    const relist = (reached && unlisted === host) || there.relist === true || mine.relist === true;
    return { recreatedProjects: [...projects].sort(), ...(relist ? { relist } : {}) };
  };

  const planning = remotePlans
    ? remotePlanning({
        target,
        whenLost: options.whenLost,
        local,
        host: async () => {
          const host = await planningHost();
          if (host !== null) plannedHere = false;
          return host;
        },
        send: sendPending,
        listed: (host) => {
          if (unlisted === host) unlisted = null;
        },
        log: options.log,
        lost: ended,
        begin,
        why: () =>
          state.kind !== "down"
            ? { state: "not connected", why }
            : state.refused
              ? { state: "refused", why }
              : { state: "unreachable", why, since: new Date(state.since).toISOString() },
        ending,
        opened: () => {
          opened = true;
          plannedHere = true;
        },
        // Row 026-58: a planning call refused is an outage the next ready recovers from.
        notPlanned: () => {
          hadOutage = true;
        },
      })
    : null;

  /** This machine, as the decisions see it. */
  const localHost = {
    direct: runDirect,
    run: runHere,
  };
  /** The remote, as the decisions see it. */
  const there = {
    takes: (run: RunOptions): boolean => goesRemote(run, tiers),
    refresh: refreshRepository,
    /** What `run` awaits before its split; `null`: nothing. */
    beforeSplit: (run: RunOptions): Promise<unknown> | null => {
      // D13.2: a tier that waits for a connect waits before its split, so its answer routes the tier.
      const waits = options.awaitConnect === true || options.whenLost === "not-run";
      const commands = state.kind === "ready" ? null : commandRoute();
      if (waits && commands !== null && commands.globs.length > 0) {
        return ready(true, cancelOf(run));
      }
      if (commands?.provisional === true) {
        // Review 0.1.656 B5: one that does not wait still starts it, past the backoff, though its
        // files may all stay here meanwhile; else a lazy or sleeping lane would never connect.
        return reach(false);
      }
      return null;
    },
    /** Ready, run, reconnect once: today's chain in `remoteTier` up to its `.finally`; not async. */
    run: (testFiles: readonly TestFileRef[], run: RunOptions): Promise<RemoteOutcome | null> => {
      // Counted from before the host is picked: a sleep finds the run busy, not its host closed.
      remoteRuns++;
      activity();
      // Row 026-23: under `not-run` a run waits for a connect or wake in flight, as under `awaitConnect`.
      const wait = options.awaitConnect === true || options.whenLost === "not-run";
      return ready(wait, cancelOf(run))
        .then((host) =>
          host === CANCELLED
            ? { cancelled: cancelledRun() }
            : host === null
              ? null
              : remoteRun(host, testFiles, run),
        )
        .then((outcome): RemoteOutcome | null | Promise<RemoteOutcome> => {
          if (outcome === null || !("lost" in outcome)) return outcome;
          return droppedOnce(outcome.lost, run) ? reconnectOnce(outcome, testFiles, run) : outcome;
        })
        .finally(() => {
          remoteRuns--;
          activity();
        });
    },
    /** The reason a reachable remote refused, from the lane's state; `null`: not refused. */
    refusal: (): string | null => (state.kind === "down" && state.refused ? why : null),
    /** A proven report was kept: the counters reset. */
    kept: (): void => {
      failures = 0;
      notRun = 0;
    },
    /** `count` files left not run, and status told. */
    leftNotRun: (count: number): void => {
      leftNotRun(count);
      tell();
    },
    /** D9: the coverage records recorded for a proven remote report. */
    coverage: (report: RunReport): readonly RemoteRecord[] => coverageOf.get(report) ?? [],
  };
  /** The fallback policy, read at each use (D20.8). */
  const policy = {
    whenLost: (): WhenLost => options.whenLost,
    full: options.poolFull,
  };

  const placement = createRunPlacement({
    target,
    local: localHost,
    there,
    route,
    policy,
    log: options.log,
    coverage: options.remoteCoverage,
    deferredTo,
    withoutFiles,
    recordsWithout,
  });

  if (options.eager !== false) connect();
  const connectNow = () => {
    if (!tried && !closed) connect();
  };
  return {
    connectNow,
    reachNow() {
      if (tried && !closed && state.kind === "down" && !state.diskCheck) connect();
    },
    async firstConnect() {
      connectNow();
      await connecting;
      return report();
    },
    ...here,
    name: local.name,
    adapterVersion: local.adapterVersion,
    traits: {
      ...local.traits,
      backgroundRunsRemotely: (file) => runsRemotely("background", file),
      promotedRunsRemotely: (file) => runsRemotely("edit", file),
      remoteGrant: () => lastGrant,
    },
    invalidate(paths) {
      const names = paths.map((p) => p.path);
      blobCache.evict(names);
      installedCache.onInvalidate(names);
      if (remotePlans) return invalidateThere(paths);
      // While connecting too: the tree it sent may predate them. A connect sends the whole tree.
      if (state.kind === "ready" || state.kind === "connecting") {
        queue(paths);
        activity();
      }
      return here.invalidate(paths);
    },
    affected: (paths) => local.affected(paths),
    closure: (file) => local.closure(file),
    enumerate: (file) => local.enumerate(file),
    testFiles: () => local.testFiles(),
    ...planning,
    async environment() {
      if (planning !== null) {
        const envs = await planning.environment();
        return remoteKey && state.kind === "ready" && remoteCore !== null
          ? attachRemoteCore(envs, remoteCore)
          : envs;
      }
      if (remoteKey && state.kind === "connecting") await ready(true);
      const envs = await local.environment();
      return remoteKey && remoteCore !== null ? attachRemoteCore(envs, remoteCore) : envs;
    },
    run: placement.run,
    busy,
    report,
    async sleep(machineSleep) {
      const refused = busy();
      if (refused !== null) return { busy: refused };
      const host = state.kind === "ready" ? state.host : null;
      state = { kind: "asleep", going: true };
      standing = null;
      let asleep = () => {};
      sleepEnd = new Promise<void>((resolve) => {
        asleep = resolve;
      });
      try {
        await host?.adapter.close().catch(() => {});
        await machineSleep();
      } finally {
        if (state.kind === "asleep") state = { kind: "asleep", going: false };
        asleep();
      }
      failures = 0;
      options.status(`remote ${target}: asleep; the next ${tiersName} run wakes it`);
      return "slept";
    },
    async close() {
      const host = state.kind === "ready" ? state.host : comparing;
      comparing = null;
      standing = null;
      closed = true;
      state = {
        kind: "down",
        since: now(),
        retryAt: Number.POSITIVE_INFINITY,
        refused: false,
        diskCheck: false,
      };
      closing.abort();
      // A connect in flight ends too; it closes any host it reaches later (`compareFirst`).
      await Promise.allSettled([connecting, host?.adapter.close(), here.close()]);
    },
  };
}

/**
 * Row 026-113 (spec 026 D28.3): `RunReport.remoteRuntimeUnmade` of a remote
 * reply, for each completed file whose `createdByRun` runtime files (`need`)
 * were asked: those the remote left unmade, or every one when the host did
 * not answer (fail closed).
 */
function remoteUnmade(
  reply: RunReport & RemoteRunReply,
  need: ReadonlyMap<TestFileRef, readonly RelativePath[]>,
): Pick<RunReport, "remoteRuntimeUnmade"> {
  const unmade = reply.unmadeRuntime === undefined ? null : new Set(reply.unmadeRuntime);
  const byId = new Map([...need].map(([file, paths]) => [testFileId(file), paths]));
  const checks = reply.completedFiles.flatMap((testFile) => {
    const paths = byId.get(testFileId(testFile)) ?? [];
    if (paths.length === 0) return [];
    return [{ testFile, paths: unmade === null ? paths : paths.filter((p) => unmade.has(p)) }];
  });
  return checks.length === 0 ? {} : { remoteRuntimeUnmade: checks };
}

/** A report without what only the lane reads. */
function stripped(report: RunReport & RemoteRunReply): RunReport {
  const {
    refused: _refused,
    proof: _proof,
    unadmitted: _unadmitted,
    coverage: _coverage,
    unmadeRuntime: _unmadeRuntime,
    ...rest
  } = report;
  return rest;
}
