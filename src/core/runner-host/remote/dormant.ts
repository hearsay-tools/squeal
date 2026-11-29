import { runsVitest } from "../../daemon/runner.js";
import type { Policy } from "../../types/policy.js";
import { type RemoteLane, type RemoteRunner, startOf } from "./settings.js";

/*
 * Spec 026 D14.2 (row 026-44): the remote is dormant while its lane starts
 * `on-demand`, the lane covers every runner the resolved policy uses, and
 * this daemon has not woken it yet. Once woken it is never dormant again in
 * the daemon's life; an idle sleep is not dormancy. Dormancy is its own
 * predicate, apart from D1's `keyingDeferred`: the D2 exit and the listing
 * wait read the policy alone.
 */

/** The remote's dormancy, as the runner gate and the scheduler read it. */
export interface RemoteDormancy {
  /** D14.2: no connect, acquire or remote planning call is made while this holds. */
  dormant(): boolean;
  /**
   * D14.5: ends the dormancy for this daemon's life; the lanes connect.
   * Idempotent. Spec 026 D21.3 (row 026-54): a stack's wake answers its
   * walk, which ends once a pool is bound or none is.
   */
  wake(): void | Promise<void>;
  /**
   * D21.3: a wake that finds no pool free leaves the remote dormant and
   * waiting for a lease, so the scheduler keeps the work owed (`whenFull:
   * "wait"`). Absent: never.
   */
  waitsForLease?(): boolean;
  /** D21.3: resolves once no walk is in flight. Absent: none ever is. */
  settled?(): Promise<void>;
  /**
   * Review 0.1.673 B1: why the remote takes no request after a wake bound
   * no pool, as its summary says it; `null`: it is not so. Absent: never.
   */
  why?(): string | null;
  /**
   * D14.2: the runner the policy uses that the lane leaves to local hosts,
   * which kept the start eager; `null`: none, or the lane starts `eager`.
   */
  keptEagerBy(): RemoteRunner | null;
}

export interface DormancyOptions {
  readonly lane: Pick<RemoteLane, "provider" | "start" | "runners">;
  readonly root: string;
  readonly policy: () => Policy;
  /** Called once, at the wake. */
  readonly woke?: () => void;
}

/** D14.2: the runners `policy` uses, by their remote names; Vitest as the daemon decides it. */
export function runnersUsed(root: string, policy: Policy): RemoteRunner[] {
  const used: RemoteRunner[] = [];
  if (runsVitest(root, policy)) used.push("vitest");
  if (policy.nodeTest.length > 0) used.push("node-test");
  if (policy.pytest.length > 0) used.push("pytest");
  if ((policy.jest?.length ?? 0) > 0) used.push("jest");
  return used;
}

export function remoteDormancy(options: DormancyOptions): RemoteDormancy {
  const { lane } = options;
  const onDemand = startOf(lane) === "on-demand";
  let woken = !onDemand;
  const keptEagerBy = (): RemoteRunner | null => {
    if (!onDemand) return null;
    const used = runnersUsed(options.root, options.policy());
    return used.find((runner) => !lane.runners.includes(runner)) ?? null;
  };
  return {
    dormant: () => !woken && keptEagerBy() === null,
    wake: () => {
      if (woken) return;
      woken = true;
      options.woke?.();
    },
    keptEagerBy,
  };
}

/** A remote that is never dormant: no lane, or a lane that starts eager. */
export const NEVER_DORMANT: RemoteDormancy = {
  dormant: () => false,
  wake: () => {},
  keptEagerBy: () => null,
};
