import { join } from "node:path";
import type { DatabaseSync } from "node:sqlite";
import { keyingDeferred } from "../scheduler/deferred-keying.js";
import { type SlowSlotOwner, takePermit } from "../slow/slot.js";
import { DORMANT_LISTING_LOCK_FILE } from "../slow/slot-files.js";
import type { AbsolutePath } from "../types/common.js";
import type { DormantListing, DormantListingCall } from "../types/dormant-listing.js";
import type { NodeTestProject, Policy } from "../types/policy.js";
import type { RunnerAdapter } from "../types/runner.js";
import { currentUid, preparePrivateDir } from "./paths.js";

/**
 * Spec 026 D27.4: the listing's bounds. Constants; a test changes them
 * only through the clock (`DormantListingClock`).
 */
export const DORMANT_LISTING_BOUNDS = {
  /** The permit is asked again this often while another worktree holds it. */
  retryMs: 200,
  /** The wait for the permit ends here: `null`. */
  waitMs: 60_000,
  /** One deadline over the hosts' start and their answers, once the permit is held. */
  deadlineMs: 10_000,
  /** The permit is released after at most this much of the hosts' close. */
  closeMs: 2_000,
} as const;

/** The listing's time: real by default, faster in a test. */
export interface DormantListingClock {
  now(): number;
  /** Resolves after `ms`, or at once when `signal` aborts. Never rejects. */
  sleep(ms: number, signal: AbortSignal): Promise<void>;
}

export interface DormantListingOptions {
  /** The live policy, read at each call. */
  readonly policy: () => Policy;
  /**
   * A dedicated local Vitest adapter (the daemon's `vitestInstance("vitest")`);
   * absent when the daemon runs no Vitest (`runsVitest`). `signal` aborts at
   * the deadline, at the call's abort and at another adapter's failure: a
   * host still starting then ends and the promise rejects, so no host is
   * left before its adapter exists (`HostProxyOptions.signal`).
   */
  readonly vitest?: (signal: AbortSignal) => Promise<RunnerAdapter>;
  /** A dedicated local node:test adapter of `project` (`localNodeTestAdapter`); `signal` as Vitest's. */
  readonly nodeTest: (project: NodeTestProject, signal: AbortSignal) => Promise<RunnerAdapter>;
  /** The slot's directory, `slowSlotDir()`: the permit's lock file is in it. */
  readonly permitDir: AbsolutePath;
  /** Recorded in the lock file as its holder. */
  readonly owner: SlowSlotOwner;
  /** The uid the directory must belong to. Default: this process's. */
  readonly uid?: number;
  /** The daemon's log: one line per call (D27.5: no note). */
  readonly log: (line: string) => void;
  readonly clock?: DormantListingClock;
}

const REAL_CLOCK: DormantListingClock = {
  now: () => Date.now(),
  sleep: (ms, signal) =>
    new Promise((resolve) => {
      if (signal.aborted) return resolve();
      const done = (): void => {
        clearTimeout(timer);
        signal.removeEventListener("abort", done);
        resolve();
      };
      const timer = setTimeout(done, ms);
      signal.addEventListener("abort", done, { once: true });
    }),
};

/** Why a call answers `null`; its message is the log line's reason. */
class NoListing extends Error {}

/**
 * Spec 026 D27 (row 026-66): the daemon's dormant listing call. With an
 * eligible policy (D27.2) it takes the host-wide 1-slot permit (D27.3),
 * starts its own adapters, asks each `environment()`, `testFiles()` and
 * `traits.omittedTestFiles()` and nothing else (D27.1), closes them and
 * releases the permit, inside D27.4's bounds. Any failure answers `null`
 * with one log line (D27.5). The environments are this machine's: under
 * `"remote-key"` the scheduler attaches the recorded machine (D28.2).
 */
export function createDormantListing(options: DormantListingOptions): DormantListingCall {
  const clock = options.clock ?? REAL_CLOCK;
  return async (signal) => {
    const began = clock.now();
    try {
      const policy = options.policy();
      const refused = ineligible(policy);
      if (refused !== null) throw new NoListing(refused);
      const permit = await waitForPermit(options, clock, signal);
      try {
        // Review 0.1.680: an abort while the permit was granted is seen here, before any host.
        unlessAborted(signal);
        const listing = await listWithin(options, clock, signal, opened(policy));
        unlessAborted(signal);
        options.log(
          `dormant listing: ${listing.testFiles.length} test files in ${clock.now() - began} ms`,
        );
        return listing;
      } finally {
        permit.close();
      }
    } catch (error) {
      options.log(`dormant listing: none, ${reason(error)}`);
      return null;
    }
  };
}

/** D27.2: why `policy` is not listed while dormant, or `null` when it is. */
function ineligible(policy: Policy): string | null {
  if (policy.jest.length > 0) return "the policy has a Jest project";
  if (policy.pytest.length > 0) return "the policy has a pytest project";
  if (policy.nodeTest.some((project) => project.container !== undefined)) {
    return "the policy has a container project";
  }
  if (keyingDeferred(policy)) return "the policy defers its keying";
  return null;
}

/** The node:test entries the daemon opens: one with a `prepare` is left out (spec 020 D15.6). */
function opened(policy: Policy): readonly NodeTestProject[] {
  return policy.nodeTest.filter((project) => project.prepare === undefined);
}

/** D27.3, D27.4: the permit, asked every `retryMs` until `waitMs`; the signal ends the wait. */
async function waitForPermit(
  options: DormantListingOptions,
  clock: DormantListingClock,
  signal: AbortSignal,
): Promise<DatabaseSync> {
  const { retryMs, waitMs } = DORMANT_LISTING_BOUNDS;
  preparePrivateDir(options.permitDir, options.uid ?? currentUid(), "slow slot directory");
  const path = join(options.permitDir, DORMANT_LISTING_LOCK_FILE);
  const since = clock.now();
  for (;;) {
    if (signal.aborted) throw new NoListing("aborted while waiting for the permit");
    const permit = takePermit(path, options.owner);
    if (permit !== null) return permit;
    const left = waitMs - (clock.now() - since);
    if (left <= 0) throw new NoListing(`the permit stayed held for ${waitMs} ms`);
    await clock.sleep(Math.min(retryMs, left), signal);
  }
}

/**
 * D27.1, D27.4: starts the adapters, Vitest first as the composite orders
 * them, and lists each, under one deadline that the signal also ends.
 * Every adapter, one that starts after the deadline too, is closed; the
 * answer waits for that close at most `closeMs`.
 */
async function listWithin(
  options: DormantListingOptions,
  clock: DormantListingClock,
  signal: AbortSignal,
  projects: readonly NodeTestProject[],
): Promise<DormantListing> {
  const { deadlineMs, closeMs } = DORMANT_LISTING_BOUNDS;
  unlessAborted(signal);
  const ended = new AbortController();
  const stop = (): void => ended.abort();
  // A listener added to an aborted signal never runs: checked once more above, synchronously.
  signal.addEventListener("abort", stop, { once: true });
  const starts: Promise<RunnerAdapter>[] = [
    ...(options.vitest === undefined ? [] : [options.vitest(ended.signal)]),
    ...projects.map((project) => options.nodeTest(project, ended.signal)),
  ];
  const cut = clock.sleep(deadlineMs, ended.signal).then(() => {
    throw new NoListing(signal.aborted ? "aborted" : `the deadline of ${deadlineMs} ms passed`);
  });
  try {
    return await Promise.race([
      cut,
      Promise.all(starts.map((start) => listOne(start, ended.signal))).then(merged),
    ]);
  } finally {
    ended.abort();
    signal.removeEventListener("abort", stop);
    const closes = starts.map((start) =>
      start.then(
        (adapter) =>
          adapter.close().catch((error: unknown) => {
            options.log(`dormant listing: ${adapter.name} did not close: ${reason(error)}`);
          }),
        () => {},
      ),
    );
    const quiet = new AbortController();
    await Promise.race([Promise.all(closes), clock.sleep(closeMs, quiet.signal)]);
    quiet.abort();
  }
}

interface Listed {
  readonly adapter: RunnerAdapter;
  readonly listing: DormantListing;
}

/** One adapter's answers; once `ended` aborts (the deadline, the signal) it asks nothing more. */
async function listOne(start: Promise<RunnerAdapter>, ended: AbortSignal): Promise<Listed> {
  const asked = <T>(value: T): T => {
    if (ended.aborted) throw new NoListing("ended");
    return value;
  };
  const adapter = asked(await start);
  const environments = asked(await adapter.environment());
  const testFiles = asked(await asked(adapter).testFiles());
  const omitted = asked(adapter).traits.omittedTestFiles();
  return { adapter, listing: { environments, testFiles, omitted } };
}

/** The adapters' answers in order; a project two of them report is refused, as the composite does. */
function merged(parts: readonly Listed[]): DormantListing {
  const owners = new Map<string, RunnerAdapter>();
  for (const { adapter, listing } of parts) {
    for (const { project } of listing.environments) {
      const owner = owners.get(project);
      if (owner !== undefined && owner !== adapter) {
        throw new NoListing(
          `project ${JSON.stringify(project)} is reported by both ${owner.name} and ${adapter.name}`,
        );
      }
      owners.set(project, adapter);
    }
  }
  return {
    environments: parts.flatMap((part) => part.listing.environments),
    testFiles: parts.flatMap((part) => part.listing.testFiles),
    omitted: parts.reduce((sum, part) => sum + part.listing.omitted, 0),
  };
}

/** Ends the call with `null` once `signal` aborted (review 0.1.680: an abort between awaits). */
function unlessAborted(signal: AbortSignal): void {
  if (signal.aborted) throw new NoListing("aborted");
}

function reason(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
