import { worktreeIdOfRealPath } from "../../fs/git-layout.js";
import { unboundPlanError, unboundRun } from "../../scheduler/placement/not-placed.js";
import type { AbsolutePath, EpochMs } from "../../types/common.js";
import type { ExecBeginOutcome, RemoteSleepOutcome } from "../../types/daemon.js";
import type { PoolFull } from "../../types/not-run.js";
import type { RunnerAdapter } from "../../types/runner.js";
import { liveTraits } from "../../types/runner-traits.js";
import { RemoteRefusal } from "./connect.js";
import type {
  DaemonRemote,
  DaemonRemoteOptions,
  LaneSpec,
  PoolContext,
  PoolRemote,
} from "./daemon-lane.js";
import { type RemoteDormancy, runnersUsed } from "./dormant.js";
import { dormantLine, stackDormantMachine } from "./dormant-line.js";
import { HEARTBEAT_MS, ownerOf } from "./lease.js";
import { LEASE_RETRY_MS, LeaseWatch, Passes, poolHasRoom, retryTimer } from "./lease-wait.js";
import {
  isLocalPool,
  type LanePool,
  maxLeasesOf,
  type RemotePool,
  type RemoteStack,
} from "./pools.js";
import type { Liveness } from "./prune-unused.js";
import type { RemoteRunner } from "./settings.js";
import type { CarriedSlot } from "./share-lease.js";
import {
  claimSlot,
  releaseSlot,
  renewSlot,
  type SlotClaim,
  type SlotClaimant,
  type SlotKey,
} from "./slot-lease.js";
import {
  type LaneReport,
  poolNames,
  REMOTE_POOL_TOPIC,
  REMOTE_SUMMARY_TOPIC,
  type StackState,
  stackSummaryLine,
} from "./summary.js";

/*
 * Spec 026 D20, D21.1, D21.2, D23.1 (row 026-52): the pool router, the
 * `DaemonRemote` of a stacked entry. It names no provider: it reads a pool
 * only as local or remote (`isLocalPool`), and the rest through the lane
 * (`poolRemote`, today's body over one remote pool), its machine share and
 * the registry (`slot-lease.ts`).
 *
 * A stack that starts `on-demand` is dormant until a wake, whatever its
 * pools cover (D20.2); `eager` walks at once. A walk tries the pools in
 * order (D20.3): a remote pool that lacks a runner the policy uses is
 * passed; a capped pool claims its slot before any provider call and is
 * passed as full when refused; `local` binds at once; a remote pool binds
 * once its first runner host's connect is ready or refused (D20.4: a
 * refusal binds and is named, so a broken setup is never hidden behind
 * cloud spend); unreachable, it loses its slot and its machine and the
 * walk goes on. No pool bound: `whenFull` (D21): `"local"` runs here with
 * no slot; `"not-run"` leaves the work not run and the stack dormant
 * again, so the next wake walks again; `"wait"` (row 026-54) leaves the
 * stack dormant, waiting for a lease: the scheduler keeps the work owed
 * (`waitsForLease`), and a timer (`lease-wait.ts`) walks again once a pool
 * shows room; a walk it started that binds calls `onBound`, so the owed
 * work runs. An unavailable pool is passed untried for a minute. Once
 * bound, the daemon never walks again (D20.6); a later reach that finds
 * the bound pool full under `"wait"` leaves its files not run, and the
 * timer claims the slot once the pool shows room, then calls `onBound`.
 *
 * A runner wrapped before the bind (D20.7) is `spec.local`'s, its members
 * unchanged: its calls during a walk wait for it (so no file runs here
 * while a pool is tried, whatever a pool's `whenLost`), and at the bind it
 * becomes the bound pool's runner, also for its synchronous members. A
 * runner wrapped after the bind is the bound pool's directly.
 *
 * The slot (D19.5, D19.6): on a pool whose machine is leased the lease
 * carries it (`CarriedSlot`); otherwise the router renews it alone each
 * heartbeat. The exit (D20.10) aborts a walk in flight, which removes the
 * slot it claimed, then releases the bound pool's machine and its slot.
 */

/** What `createPoolRouter` needs beside the stack. */
export interface PoolRouterOptions {
  readonly options: DaemonRemoteOptions;
  readonly say: (text: string, topic?: string) => void;
  /** The repository's key in `pools.json`. */
  readonly key: string;
  readonly stack: RemoteStack;
  /** The stack's label in notes (`stackLabel`). */
  readonly label: string;
  /** Today's body over one remote pool (`daemon-lane.ts`). */
  readonly poolRemote: (context: Omit<PoolContext, "options" | "say" | "key">) => PoolRemote;
}

/** D30.3: why a walk passes a remote pool while the repository forbids remote lanes. */
const FORBIDDEN = "forbidden (remote.allowed: false)";

/** `stack local, lan-1`: a stacked entry as a note names it. */
export function stackLabel(stack: RemoteStack): string {
  return `stack ${poolNames(stack.pools)}`;
}

/** The slot of one named pool, as the router holds it; it holds none while the pool has no cap. */
interface RouterSlot extends CarriedSlot {
  /** The last claim's answer. */
  last(): SlotClaim | null;
  /** The slot's index as `1 of 2`; `null` while none is held. */
  leaseText(): string | null;
  /** D19.5: renews the slot when no machine lease carries it; a slot gone is claimed again. */
  beat(): Promise<void>;
  /** B2: the daemon's exit began: no beat or claim starts from now. */
  close(): void;
  /** D19.6: closes, waits for a beat or claim in flight, then removes the slot record while held. */
  release(): Promise<void>;
}

/** A runner wrapped before the bind (D20.7). */
interface Entry {
  readonly spec: LaneSpec<RunnerAdapter>;
  /** `spec.local`'s runner, or `here`'s when given: its members, before the bind. */
  readonly base: RunnerAdapter;
  /** The bound pool's runner, once bound. */
  target: RunnerAdapter | null;
}

/** The pool a walk tries now, with the runners wrapped on it. */
interface Attempt {
  readonly remote: PoolRemote;
  readonly made: Map<Entry, RunnerAdapter>;
}

/** Where the daemon is bound: a remote pool, `local`, or here by `whenFull: "local"` (no pool). */
interface Binding {
  readonly pool: string | null;
  readonly remote: PoolRemote | null;
  readonly slot: RouterSlot | null;
  readonly made?: Map<Entry, RunnerAdapter>;
}

/** Member names of `RunnerAdapter` whose value, when present, is a function answering a promise. */
export type AsyncRunnerMember = {
  [K in keyof Required<RunnerAdapter>]: Required<RunnerAdapter>[K] extends (
    ...args: never[]
  ) => Promise<unknown>
    ? K
    : never;
}[keyof Required<RunnerAdapter>];

/** The members of `RunnerAdapter` that answer a promise: a call during a walk waits for it. */
const ASYNC_MEMBERS = {
  invalidate: true,
  invalidateIfLive: true,
  recheck: true,
  affected: true,
  closure: true,
  enumerate: true,
  testFiles: true,
  globalSetups: true,
  environment: true,
  run: true,
  releaseLane: true,
  close: true,
} satisfies Record<AsyncRunnerMember, true>;

export const ASYNC: ReadonlySet<PropertyKey> = new Set<PropertyKey>(Object.keys(ASYNC_MEMBERS));

export function createPoolRouter(router: PoolRouterOptions): DaemonRemote {
  const { options, say, stack } = router;
  const env = options.env ?? process.env;
  const now = options.now ?? Date.now;
  const names = poolNames(stack.pools);
  const worktreeId = worktreeIdOfRealPath(options.root);
  const live = options.daemonLive === undefined ? {} : { daemonLive: options.daemonLive };
  const entries = new Set<Entry>();
  const exiting = new AbortController();
  let state: StackState = { kind: "dormant" };
  let passed: readonly string[] = [];
  let binding: Binding | null = null;
  let attempt: Attempt | null = null;
  let walking: Promise<void> | null = null;
  let heartbeat: NodeJS.Timeout | null = null;
  /** Every slot holder made, so the exit closes and releases each (B2). */
  const slots = new Set<RouterSlot>();
  const watch = new LeaseWatch({
    env,
    now,
    scope: ownerOf({ worktreeId }).scope,
    ...live,
  });
  const retry = retryTimer(options.leaseRetryMs ?? LEASE_RETRY_MS, exiting.signal, options.log);

  const summarize = () => {
    // Spec 026 D29.3 (row 026-71): a dormant stack names the machine its keys are for.
    const machine =
      state.kind === "dormant"
        ? stackDormantMachine(options.machineRecords, router.key, stack)
        : null;
    const line =
      machine === null
        ? stackSummaryLine(state, names, passed)
        : `${dormantLine("stack", machine)} (${names})`;
    say(line, REMOTE_SUMMARY_TOPIC);
  };
  /** D23.1: the bound pool's name beside the summary; empty when bound to none. */
  const tellPool = (pool: string | null) => say(pool ?? "", REMOTE_POOL_TOPIC);

  const slotOf = (pool: RemotePool & { readonly name: string }): RouterSlot => {
    const slot = routerSlot(pool, {
      claimant: {
        pool: pool.name,
        repositoryKey: router.key,
        worktreeId,
        worktreeRoot: options.root,
      },
      env,
      now,
      live,
      log: options.log,
    });
    slots.add(slot);
    if (exiting.signal.aborted) slot.close();
    return slot;
  };

  /** B2: the exit began: no heartbeat, and no slot holder starts a beat or a claim. */
  const stopBeating = () => {
    if (heartbeat !== null) clearInterval(heartbeat);
    heartbeat = null;
    for (const slot of slots) slot.close();
  };

  /** D20.7: the runner of `spec` on the bound pool. */
  const build = (spec: LaneSpec<RunnerAdapter>, bound: Binding): RunnerAdapter =>
    bound.remote === null ? (spec.here ?? spec.local) : bound.remote.wrap(spec);

  const bind = (bound: Binding, line: StackState) => {
    retry.stop();
    binding = bound;
    state = line;
    for (const entry of entries)
      entry.target ??= bound.made?.get(entry) ?? build(entry.spec, bound);
    bound.remote?.connectWakes();
    if (bound.slot !== null) {
      const slot = bound.slot;
      heartbeat = setInterval(() => {
        slot.beat().catch((error: unknown) => {
          options.log(`pool ${bound.pool}: slot not renewed: ${String(error)}`);
        });
      }, options.heartbeatMs ?? HEARTBEAT_MS);
      heartbeat.unref();
    }
    tellPool(bound.pool);
    if (bound.remote === null) summarize();
    else bound.remote.summarize();
    options.log(`remote ${router.label}: bound to ${bound.pool ?? "this machine"}`);
  };

  /** D20.3, D20.4: `pool` tried: its runners wrapped on it, its first runner host connected. */
  const tryRemote = async (
    pool: LanePool,
    name: string,
    slot: RouterSlot,
    signal: AbortSignal,
  ): Promise<LaneReport> => {
    const full = () => slot.last()?.kind === "full";
    let remote: PoolRemote | null = null;
    remote = router.poolRemote({
      lane: pool,
      dormancy: poolDormancy(() => binding !== null && binding.remote === remote),
      summary: (line) => {
        if (binding === null || binding.remote !== remote) return;
        state = { kind: "remote", pool: name, line };
        summarize();
      },
      // D20.8: a reach that finds the pool full goes by `whenFull`; "wait" leaves it not run for now.
      whenLost: () => (full() ? (stack.whenFull === "local" ? "local" : "not-run") : pool.whenLost),
      slot,
      poolFull: () => fullNow(slot, name, pool.maxLeases),
    });
    const tried: Attempt = { remote, made: new Map() };
    attempt = tried;
    for (const entry of entries) tried.made.set(entry, remote.wrap(entry.spec));
    const outcome = await firstConnect(remote);
    attempt = null;
    if (signal.aborted || outcome.state !== "ready") {
      if (signal.aborted || outcome.state !== "refused") {
        remote.beginExit();
        await remote.release().catch((error: unknown) => {
          options.log(`pool ${name}: machine not released: ${String(error)}`);
        });
        await slot.release();
      }
    }
    if (!signal.aborted && (outcome.state === "ready" || outcome.state === "refused")) {
      bind(
        { pool: name, remote, slot, made: tried.made },
        { kind: "remote", pool: name, line: "" },
      );
    }
    return outcome;
  };

  /**
   * D20.8: why `slot`'s pool takes no run now: claimed when none is held
   * (one registry edit, bounded by its lock; it never waits for a lease),
   * and full. `null`: held, or free and claimed now.
   */
  const fullNow = async (
    slot: RouterSlot,
    name: string,
    loaded: number | undefined,
  ): Promise<PoolFull | null> => {
    if (slot.held() !== null || (await slot.claim())) return null;
    const claim = slot.last();
    const counts = claim?.kind === "full" ? `${claim.leased}/${claim.maxLeases}` : undefined;
    // D21.3: the files wait for the slot, claimed once the pool shows room.
    if (stack.whenFull === "wait") retry.start(() => claimWhenFree(slot, name, loaded));
    return {
      pool: name,
      ...(counts === undefined ? {} : { counts }),
      whenFull: stack.whenFull,
    };
  };

  /** D20.8, D21.3: the bound pool's slot claimed once it shows room; then the owed work runs. */
  const claimWhenFree = async (slot: RouterSlot, name: string, loaded: number | undefined) => {
    if (slot.held() !== null) return retry.stop();
    // D20.10: no claim starts once the exit began.
    if (exiting.signal.aborted || !poolHasRoom(watch.context, name, loaded)) return;
    if (!(await slot.claim(exiting.signal)) || exiting.signal.aborted) return;
    retry.stop();
    options.log(`pool ${name}: a lease was free again; the files left waiting run`);
    // The files run as any reach of the pool does: its machine next (D15.3), else its `whenLost`.
    options.onBound?.();
  };

  /** D20.3, D21.3: whether the walk passes `pool` untried: not eligible, or resting after an outage. */
  const untried = (
    pool: RemotePool,
    name: string,
    used: readonly RemoteRunner[],
    passes: Passes,
  ) => {
    const lacks = isLocalPool(pool)
      ? undefined
      : used.find((runner) => !pool.runners.includes(runner));
    // D30.3: `remote.allowed: false` passes every pool but `local`: no slot, no provider call.
    if (!isLocalPool(pool) && !options.policy().remote.allowed) {
      passes.pass(`${name} ${FORBIDDEN}`, `${name} ${FORBIDDEN}`);
    } else if (lacks !== undefined) passes.pass(`${name} lacks ${lacks}`, `${name} lacks ${lacks}`);
    // D21.3: a pool found unavailable less than a minute ago is passed untried.
    else if (watch.resting(name))
      passes.unavailable(name, `${name} unreachable (tried less than a minute ago)`, false);
    else return false;
    return true;
  };

  /** D19.3: `slot` claimed for the walk: `"go"`, or passed as full or unavailable, or the exit came. */
  const claimed = async (
    slot: RouterSlot,
    name: string,
    signal: AbortSignal,
    passes: Passes,
  ): Promise<"go" | "pass" | "aborted"> => {
    let failed: unknown = null;
    const free = await slot.claim(signal).catch((error: unknown) => {
      failed = error;
      return null;
    });
    if (signal.aborted) {
      await slot.release();
      return "aborted";
    }
    if (free === null) {
      passes.unavailable(name, `${name} unavailable (${String(failed)})`);
      return "pass";
    }
    const claim = slot.last();
    if (claim?.kind !== "full") return "go";
    const counts = `${claim.leased}/${claim.maxLeases}`;
    passes.pass(`${name} full ${counts}`, `${name} ${counts}`);
    watch.full(name, claim.maxLeases);
    return "pass";
  };

  /** One walk of the stack (D20.3 to D20.5, D21). */
  const walkOnce = async (signal: AbortSignal): Promise<void> => {
    const passes = new Passes(watch);
    passed = passes.passing;
    watch.reset();
    const used = runnersUsed(options.root, options.policy());
    for (const pool of stack.pools) {
      if (signal.aborted) return;
      const name = pool.name ?? pool.provider;
      if (untried(pool, name, used, passes)) continue;
      // Review 0.1.672 B1: every named pool claims, its cap read live: one loaded with none may have one now.
      const slot = slotOf({ ...pool, name });
      const go = await claimed(slot, name, signal, passes);
      if (go === "aborted") return;
      if (go === "pass") continue;
      if (isLocalPool(pool)) {
        bind(
          { pool: name, remote: null, slot },
          { kind: "local", pool: name, lease: slot.leaseText() },
        );
        return;
      }
      const outcome = await tryRemote(pool, name, slot, signal);
      if (signal.aborted) return;
      if (outcome.state === "ready" || outcome.state === "refused") return;
      passes.unavailable(
        name,
        `${name} unreachable${outcome.reason === undefined ? "" : ` (${outcome.reason})`}`,
      );
    }
    // D30.3: a flip to `remote.allowed: false` after a remote-only router started runs here, never waits.
    if (!options.policy().remote.allowed && !stack.pools.some(isLocalPool)) {
      bind({ pool: null, remote: null, slot: null }, { kind: "here", forbidden: true });
      return;
    }
    // D20.5, D21: no pool bound; `whenFull` decides, never a pool's `whenLost`.
    if (stack.whenFull === "local") {
      bind({ pool: null, remote: null, slot: null }, { kind: "here" });
      return;
    }
    state =
      stack.whenFull === "wait"
        ? { kind: "waiting", pools: passes.waits }
        : { kind: "none", whenFull: stack.whenFull };
    tellPool(null);
    summarize();
    options.log(`remote ${router.label}: no pool bound (${passes.passing.join("; ")})`);
    // D21.3: a timer the exit stops walks again once a pool shows room.
    if (stack.whenFull === "wait") retry.start(walkWhenFree);
  };

  /** D21.3: a walk once a pool shows room; one that binds runs the owed work (`onBound`). */
  const walkWhenFree = async () => {
    if (binding !== null) return retry.stop();
    if (walking !== null || !watch.room()) return;
    startWalk();
    await walking;
    if (binding !== null && !exiting.signal.aborted) options.onBound?.();
  };

  const startWalk = () => {
    if (walking !== null || binding !== null || exiting.signal.aborted) return;
    state = { kind: "walking" };
    summarize();
    walking = walkOnce(exiting.signal)
      .catch((error: unknown) => {
        options.log(`remote ${router.label}: the walk failed: ${String(error)}`);
        if (binding === null) state = { kind: "none", whenFull: stack.whenFull };
      })
      .finally(() => {
        walking = null;
        if (binding === null && state.kind === "walking") state = { kind: "dormant" };
      });
  };

  /** A call of an unbound runner: run, not run; a keying call, refused with why; else nothing here. */
  const unbound = (entry: Entry, name: PropertyKey, args: unknown[]): Promise<unknown> => {
    if (name === "close") {
      entries.delete(entry);
      return entry.base.close();
    }
    if (name === "run") {
      return Promise.resolve(
        unboundRun(stackSummaryLine(state, names, passed), state.kind === "waiting"),
      );
    }
    if (name === "invalidate" || name === "invalidateIfLive" || name === "recheck")
      return Promise.resolve({ recreatedProjects: [] });
    if (name === "releaseLane") return call(entry.base, name, args);
    return Promise.reject(
      unboundPlanError(stackSummaryLine(state, names, passed), state.kind === "waiting"),
    );
  };

  const dispatch = async (entry: Entry, name: PropertyKey, args: unknown[]): Promise<unknown> => {
    while (entry.target === null && walking !== null) await walking;
    if (entry.target !== null) return call(entry.target, name, args);
    return unbound(entry, name, args);
  };

  const wrap = <R extends RunnerAdapter>(spec: LaneSpec<R>): R => {
    if (binding !== null) return build(spec as LaneSpec<RunnerAdapter>, binding) as R;
    const base = spec.here ?? spec.local;
    const entry: Entry = { spec: spec as LaneSpec<RunnerAdapter>, base, target: null };
    entries.add(entry);
    if (attempt !== null) attempt.made.set(entry, attempt.remote.wrap(entry.spec));
    // Row 021-46: wrappers above the router (`withSlowInstance`, `afterEachRun`) capture
    // `runner.traits` once before binding, so return a live view that follows `entry.target`.
    const traits = liveTraits(() => (entry.target ?? base).traits);
    return new Proxy(base, {
      get(target, name) {
        if (name === "traits") return traits;
        const bound = entry.target;
        if (bound !== null) return member(bound, name);
        const value: unknown = Reflect.get(target, name, target);
        if (typeof value !== "function") return value;
        if (ASYNC.has(name)) return (...args: unknown[]) => dispatch(entry, name, args);
        // D20.7: a synchronous member is `local`'s before the bind, the bound pool's after it.
        return (...args: unknown[]) => call(entry.target ?? target, name, args);
      },
    }) as R;
  };

  const dormancy: RemoteDormancy = {
    // Review 0.1.673 B2: under "wait" a walk does not end the dormancy, only a bind does, so no
    // keying call reaches an unbound pool during a walk and fails when it binds none.
    dormant: () =>
      binding === null &&
      (walking === null || stack.whenFull === "wait") &&
      state.kind !== "here" &&
      !exiting.signal.aborted,
    wake: () => {
      startWalk();
      return walking ?? Promise.resolve();
    },
    keptEagerBy: () => null,
    waitsForLease: () => stack.whenFull === "wait",
    settled: () => walking ?? Promise.resolve(),
    // Review 0.1.673 B1, N1: unbound and dormant, also while a timer's walk is in flight.
    why: () => (dormancy.dormant() ? stackSummaryLine(state, names, passed) : null),
  };

  /**
   * Spec 030 D2.2 (row 030-03): `squeal exec` wakes a dormant stack and
   * waits for that one walk only: a walk never waits for a lease (under
   * `whenFull: "wait"` it passes a full pool, tries the next, and leaves
   * its retry to the timer), so a stack that bound no pool refuses at once.
   */
  const execBegin = async (token: string): Promise<ExecBeginOutcome> => {
    if (binding === null && !exiting.signal.aborted) {
      startWalk();
      await walking;
    }
    const bound = binding as Binding | null;
    if (bound?.remote != null && bound.remote.execBegin !== undefined)
      return bound.remote.execBegin(token);
    if (bound !== null) {
      const reason =
        bound.pool === null
          ? `${router.label} runs this worktree's commands here`
          : `pool ${bound.pool} is this machine`;
      return { placement: "local", reason };
    }
    const reason = exiting.signal.aborted
      ? "the daemon is exiting"
      : `no pool took the command: ${stackSummaryLine(state, names, passed)}`;
    return { placement: "refused", reason };
  };

  if (stack.start === "eager") startWalk();
  else summarize();
  if (binding === null) tellPool(null);

  return {
    dormancy,
    wrap,
    sleepRemote: async (): Promise<RemoteSleepOutcome> => {
      const remote = binding?.remote ?? null;
      if (remote !== null) return remote.sleepRemote();
      return {
        kind: "none",
        reason:
          binding === null
            ? `no remote lane: ${router.label} is bound to no pool yet`
            : `no remote lane: ${binding.pool === null ? "this machine" : `pool ${binding.pool}`} runs this worktree's tests here`,
      };
    },
    reachNow: () => binding?.remote?.reachNow?.(),
    execBegin,
    execEnd: async (token) =>
      (await binding?.remote?.execEnd?.(token)) ?? {
        kind: "none",
        reason: `no squeal exec ${token} is on a remote pool`,
      },
    execReconcile: async (live) => {
      await binding?.remote?.execReconcile?.(live);
    },
    beginExit: () => {
      exiting.abort();
      stopBeating();
      attempt?.remote.beginExit();
      binding?.remote?.beginExit();
    },
    release: async () => {
      exiting.abort();
      stopBeating();
      attempt?.remote.beginExit();
      await walking;
      await retry.inFlight();
      const bound = binding;
      if (bound?.remote != null) {
        bound.remote.beginExit();
        await bound.remote.release();
      }
      // B2: every slot holder, the bound pool's and any a cut walk left, after its work in flight.
      await Promise.all([...slots].map((slot) => slot.release()));
    },
  };
}

/** A remote pool's dormancy under the router: dormant until it is the bound pool (D20.2). */
function poolDormancy(bound: () => boolean): RemoteDormancy {
  return { dormant: () => !bound(), wake: () => {}, keptEagerBy: () => null };
}

/**
 * D20.3: how `remote`'s first connect ended: of its first runner's own
 * lane; with none made, the machine's reach, and then the lane made
 * meanwhile, if any.
 */
async function firstConnect(remote: PoolRemote): Promise<LaneReport> {
  const probe = remote.ownLanes()[0];
  if (probe !== undefined) return settled(await probe.firstConnect());
  const reached = await remote.reach().then(
    (): LaneReport => ({ state: "ready" }),
    (error: unknown): LaneReport => ({
      state: error instanceof RemoteRefusal ? "refused" : "unreachable",
      reason: error instanceof Error ? error.message : String(error),
    }),
  );
  const late = remote.ownLanes()[0];
  return reached.state === "ready" && late !== undefined
    ? settled(await late.firstConnect())
    : reached;
}

/** A lane that is not ready nor refused after its connect was not reached. */
function settled(report: LaneReport): LaneReport {
  return report.state === "ready" || report.state === "refused" || report.state === "unreachable"
    ? report
    : { state: "unreachable", reason: report.reason ?? `its connect ended ${report.state}` };
}

function member(target: RunnerAdapter, name: PropertyKey): unknown {
  const value: unknown = Reflect.get(target, name, target);
  return typeof value === "function" ? value.bind(target) : value;
}

function call(target: RunnerAdapter, name: PropertyKey, args: unknown[]): Promise<unknown> {
  const fn = Reflect.get(target, name, target) as (...a: unknown[]) => Promise<unknown>;
  return fn.apply(target, args);
}

interface SlotContext {
  readonly claimant: SlotClaimant;
  readonly env: NodeJS.ProcessEnv;
  readonly now: () => number;
  readonly live: { readonly daemonLive?: (root: AbsolutePath) => Liveness };
  readonly log: (line: string) => void;
}

/**
 * D19.3 to D19.6: `pool`'s slot as the router holds it. Review 0.1.672 B1:
 * every named pool has one, whatever cap the daemon loaded: each claim
 * reads the cap as `remote.json` says it then (D18.6), `uncapped` holds no
 * slot, and `full` is honoured even when the daemon loaded no cap. B2: once
 * closed (the daemon's exit began) no beat or claim starts; `release` waits
 * for those in flight, then removes the slot, so none lands after it.
 */
function routerSlot(
  pool: RemotePool & { readonly name: string },
  context: SlotContext,
): RouterSlot {
  const { claimant, env, live } = context;
  const owner = ownerOf(claimant);
  const scoped = { ...claimant, scope: owner.scope };
  let held: SlotKey | null = null;
  let index: number | null = null;
  /** The cap the last claim read. */
  let cap: number | undefined;
  let carried = false;
  let closed = false;
  let last: SlotClaim | null = null;
  const at = () => context.now() as EpochMs;
  let claiming: Promise<boolean> | null = null;
  let beating: Promise<void> | null = null;
  const ended = () => new Error(`pool ${pool.name}: the daemon's exit began; no slot is claimed`);
  const claimOnce = async (signal?: AbortSignal): Promise<boolean> => {
    last = await claimSlot(scoped, {
      env,
      at: at(),
      ...live,
      ...(signal === undefined ? {} : { signal }),
      maxLeases: () => {
        cap = maxLeasesOf(env, pool.name, pool.maxLeases);
        return cap;
      },
    });
    if (last.kind === "held") {
      held = { provider: last.slot.provider, id: last.slot.id };
      index = last.slot.slotIndex ?? 0;
    } else {
      // Uncapped now: no slot (a held one went in the edit); full: none was given.
      held = null;
      index = null;
    }
    return last.kind !== "full";
  };
  const renewOnce = async (slot: SlotKey): Promise<void> => {
    if (await renewSlot(slot, owner, { env, at: at() })) return;
    if (held === slot) self.forget();
    if (closed) return;
    // D19.5: a slot gone is claimed again; bound for life, the daemon keeps its pool when full.
    if (!(await self.claim())) {
      context.log(`pool ${pool.name}: its slot was gone and the pool is full; held without one`);
    }
  };
  const self: RouterSlot = {
    held: () => held,
    last: () => last,
    leaseText: () => (index === null || cap === undefined ? null : `${index + 1} of ${cap}`),
    claim(signal) {
      if (closed) return Promise.reject(ended());
      if (held !== null) return Promise.resolve(true);
      // D20.8: a reach's claim and a fallback's at once share one registry edit.
      claiming ??= claimOnce(signal).finally(() => {
        claiming = null;
      });
      return claiming;
    },
    forget: () => {
      held = null;
      index = null;
    },
    carry: (on) => {
      carried = on;
    },
    beat() {
      const slot = held;
      if (closed || slot === null || carried || beating !== null) return Promise.resolve();
      beating = renewOnce(slot).finally(() => {
        beating = null;
      });
      return beating;
    },
    close: () => {
      closed = true;
    },
    async release() {
      closed = true;
      // B2: a beat or claim in flight (each bounded by the registry lock's wait) lands first.
      await Promise.allSettled([beating, claiming]);
      const slot = held;
      self.forget();
      if (slot === null) return;
      await releaseSlot(slot, owner, { env, at: at() }).catch((error: unknown) => {
        context.log(`pool ${pool.name}: slot not released: ${String(error)}`);
      });
    },
  };
  return self;
}
