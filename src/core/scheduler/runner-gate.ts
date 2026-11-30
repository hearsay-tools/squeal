import { CHECK_RUNNERS } from "../daemon/check-groups.js";
import type { CheckRunner } from "../types/check-groups.js";
import type { ProjectName } from "../types/common.js";
import type { TestFileRef } from "../types/keys.js";
import type { Policy } from "../types/policy.js";
import type { InvalidatedPath } from "../types/runner.js";
import { type ConfigKey, KINDS, RUNNER_KINDS, type RunnerKind } from "../types/runner-kinds.js";
import { runnerKeyingDeferred } from "./deferred-keying.js";

/*
 * Review 0.1.616 B1 (repair 026-r1): spec 026 D1 defers each runner on its
 * own. The daemon's composite runner asks the gate before each keying call
 * to a member (`createCompositeRunner`): a deferred member that no
 * explicit request holds open is shut, gets no call, and owes what it
 * missed. The scheduler holds the runners an explicit request needs open
 * until their owed work is applied (`hold`). An open member that missed a
 * call reports its projects recreated at its next `invalidate` or
 * `recheck`, so the scheduler lists and keys them afresh (D1.4).
 */

/** What a shut runner missed, handed to its first open `invalidate` or `recheck`. */
export interface OwedCalls {
  /** The invalidations it did not get, in arrival order. */
  readonly paths: readonly InvalidatedPath[];
  /** A recheck asked while it was shut. */
  readonly recheck: boolean;
}

/** A runner the gate shuts: a check runner, or an ungrouped runner for dormancy only (D24). */
export type GatedRunner = ConfigKey;

/*
 * Spec 026 D24 (row 026-51): no check group selects an ungrouped runner (028
 * D7.4: Jest), so D1's deferral never asks about it; it is gated for a dormant
 * remote only, owed what it missed as the others are.
 */
const UNGROUPED: readonly GatedRunner[] = KINDS.filter((kind) => !RUNNER_KINDS[kind].grouped).map(
  (kind) => RUNNER_KINDS[kind].key,
);

function isGrouped(runner: GatedRunner): runner is CheckRunner {
  return !UNGROUPED.includes(runner);
}

/** Spec 026 D14.2: what the gate reads of a remote's dormancy (`remote/dormant.ts`). */
export interface Dormancy {
  dormant(): boolean;
  /** D14.5; D21.3 (row 026-54): a stack's wake answers its walk. */
  wake(): void | Promise<void>;
  /** D21.3: a wake that finds no pool free keeps the remote dormant, waiting for a lease. */
  waitsForLease?(): boolean;
  /** D21.3: resolves once no walk is in flight. */
  settled?(): Promise<void>;
  /** Review 0.1.673 B1: why a wake bound no pool, as the remote's summary says it; `null`: bound. */
  why?(): string | null;
}

/** One explicit request's hold on the runners it opened (`RunnerGate.hold`). */
export interface RunnerHold {
  /** The deferred runners the hold keeps open; empty: it holds none. */
  readonly runners: readonly GatedRunner[];
  release(): void;
}

export class RunnerGate {
  /** How many explicit requests hold each runner open. */
  readonly #holds = new Map<GatedRunner, number>();
  /** Runners that missed a call: their next open `invalidate` or `recheck` reports a recreate. */
  readonly #stale = new Set<GatedRunner>();
  /** Runners an open `testFiles` has listed in this daemon. */
  readonly #listed = new Set<GatedRunner>();
  readonly #owed = new Map<GatedRunner, { paths: InvalidatedPath[]; recheck: boolean }>();
  /** Spec 026 D14.2: the remote lane's dormancy; absent: no lane, never dormant. */
  #remote: Dormancy | null = null;
  /** Spec 026 D21.3: told when a stack that waited for a lease got one (`remoteBound`). */
  readonly #bound = new Set<() => void>();

  constructor(private readonly policy: () => Policy) {}

  /** D14.2: the remote lane's dormancy, given once the daemon made its lane; `null`: no lane. */
  attachRemote(remote: { readonly dormancy: Dormancy } | null): void {
    this.#remote = remote === null ? null : remote.dormancy;
  }

  /** D14.2: the remote is dormant: no runner gets a keying call until it wakes. */
  remoteDormant(): boolean {
    return this.#remote?.dormant() ?? false;
  }

  /**
   * D14.5: wakes a dormant remote for the daemon's life. D21.3: resolves
   * once a stack's walk ended; else at once.
   */
  wakeRemote(): Promise<void> {
    return Promise.resolve(this.#remote?.wake());
  }

  /**
   * Spec 026 D21.3 (row 026-54): a wake that finds no pool free leaves the
   * remote dormant and waiting for a lease (`whenFull: "wait"`), so the work
   * stays owed until `remoteBound`.
   */
  waitsForLease(): boolean {
    return this.#remote?.waitsForLease?.() ?? false;
  }

  /**
   * Review 0.1.673 B1: why the remote, a stack bound to no pool after a
   * wake, takes no request; `null` when it is not so.
   */
  remoteUnbound(): string | null {
    if (!this.remoteDormant()) return null;
    return this.#remote?.why?.() ?? null;
  }

  /** D21.3: resolves once the remote's walk in flight, if any, ended. */
  remoteSettled(): Promise<void> {
    return this.#remote?.settled?.() ?? Promise.resolve();
  }

  /**
   * D21.3: a stack that waited for a lease got one (the daemon's
   * `DaemonRemoteOptions.onBound`); each listener runs the owed work.
   */
  remoteBound(): void {
    for (const listener of this.#bound) listener();
  }

  /** D21.3: `listener` runs at each `remoteBound` until the returned function is called. */
  onRemoteBound(listener: () => void): () => void {
    this.#bound.add(listener);
    return () => this.#bound.delete(listener);
  }

  /** The runner of a composite member, by its adapter name; `null`: never gated. */
  runnerOf(adapterName: string): GatedRunner | null {
    return Object.hasOwn(RUNNER_KINDS, adapterName)
      ? RUNNER_KINDS[adapterName as RunnerKind].key
      : null;
  }

  /**
   * D1.1: `runner` waits for an explicit request under the policy as it is
   * now; spec 026 D14.2: or the remote is dormant. D24: an ungrouped runner
   * waits for the remote only; the policy is never asked about it.
   */
  deferred(runner: GatedRunner): boolean {
    if (this.remoteDormant()) return true;
    return isGrouped(runner) && runnerKeyingDeferred(this.policy(), runner);
  }

  /** D1.2: `runner` gets no keying call now: deferred, and no request holds it open. */
  shut(runner: GatedRunner): boolean {
    return this.deferred(runner) && (this.#holds.get(runner) ?? 0) === 0;
  }

  /** A shut runner missed a call; `paths` and `recheck` it owes its next open one. */
  missed(runner: GatedRunner, paths: readonly InvalidatedPath[] = [], recheck = false): void {
    this.#stale.add(runner);
    if (paths.length === 0 && !recheck) return;
    const owed = this.#owed.get(runner) ?? { paths: [], recheck: false };
    owed.paths.push(...paths);
    owed.recheck ||= recheck;
    this.#owed.set(runner, owed);
  }

  /** An open `testFiles` listed `runner`. */
  listed(runner: GatedRunner): void {
    this.#listed.add(runner);
  }

  /**
   * At an open `invalidate` or `recheck` of `runner`: what it owes, and
   * whether it missed a call, so its projects count as recreated. Taken
   * once; the caller hands it to every member of the runner.
   */
  take(runner: GatedRunner): { readonly owed: OwedCalls; readonly stale: boolean } {
    const owed = this.#owed.get(runner) ?? { paths: [], recheck: false };
    const stale = this.#stale.delete(runner);
    this.#owed.delete(runner);
    return { owed, stale };
  }

  /**
   * A start that keyed `runners` afresh (`baseline`): nothing they missed
   * before is owed. D24: the baseline keys every open member, so Jest's
   * debt goes with them.
   */
  keyed(runners: readonly CheckRunner[]): void {
    for (const runner of [...runners, ...UNGROUPED]) {
      if (this.shut(runner)) continue;
      this.#stale.delete(runner);
      this.#owed.delete(runner);
    }
  }

  /**
   * Of `runners`, the deferred ones that owe a wake: each missed a call,
   * and, with `unlistedOnly`, has not been listed in this daemon either.
   */
  owing<R extends GatedRunner>(runners: readonly R[], unlistedOnly = false): R[] {
    return runners.filter(
      (runner) =>
        this.deferred(runner) &&
        this.#stale.has(runner) &&
        (!unlistedOnly || !this.#listed.has(runner)),
    );
  }

  /**
   * D1.4: holds the deferred ones of `runners` open until `release`. D24:
   * while the remote is dormant the hold keeps Jest open too, as the
   * request's wake would (D14.5): no request names Jest's runner.
   */
  hold(runners: readonly GatedRunner[]): RunnerHold {
    const asked: readonly GatedRunner[] = this.remoteDormant()
      ? [...runners, ...UNGROUPED.filter((runner) => !runners.includes(runner))]
      : runners;
    const held = asked.filter((runner) => this.deferred(runner));
    for (const runner of held) this.#holds.set(runner, (this.#holds.get(runner) ?? 0) + 1);
    let released = false;
    return {
      runners: held,
      release: () => {
        if (released) return;
        released = true;
        for (const runner of held) this.#holds.set(runner, (this.#holds.get(runner) ?? 1) - 1);
      },
    };
  }
}

/*
 * Review 0.1.616-r2 N1 (row 026-17): a daemon that starts again beside a
 * deferred runner has no listing of it yet, and the composite's listing
 * holds none of its files. That listing is not a complete one: the
 * composite marks it with the projects it holds in full, those of the
 * members that answered, and a stored file of any other project is kept
 * (`listsInFull`), with its closure and its known checks, until the
 * deferred runner's own listing says whether it is gone (spec 026 D1.3).
 */

/** What a composite listing leaves out: the deferred runners that gave none. */
export interface ListingGap {
  /** The deferred runners shut before any listing in this daemon. */
  readonly runners: readonly GatedRunner[];
  /** The projects the listing holds in full: those of the members that answered. */
  readonly projects: ReadonlySet<ProjectName>;
}

const GAPS = new WeakMap<readonly TestFileRef[], ListingGap>();

/** Marks `listed` as leaving out the runners and projects `gap` names. */
export function markListingGap(listed: readonly TestFileRef[], gap: ListingGap): void {
  GAPS.set(listed, gap);
}

/** The gap of `listed`; `null`: a complete listing. */
export function listingGap(listed: readonly TestFileRef[]): ListingGap | null {
  return GAPS.get(listed) ?? null;
}

/** Whether `listed` holds `ref`'s project in full, so `ref` missing from it is gone. */
export function listsInFull(listed: readonly TestFileRef[], ref: TestFileRef): boolean {
  return listingGap(listed)?.projects.has(ref.project) ?? true;
}

/** Every runner, for a request that may need any (`run --all`, a retry, a named path). */
export const ALL_RUNNERS: readonly CheckRunner[] = CHECK_RUNNERS;
