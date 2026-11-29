import { worktreeIdOfRealPath } from "../../fs/git-layout.js";
import type { AbsolutePath, EpochMs } from "../../types/common.js";
import type { RemoteSleepOutcome } from "../../types/daemon.js";
import type { RunnerAdapter, RunReport } from "../../types/runner.js";
import { RemoteRefusal } from "./connect.js";
import type {
  DaemonRemote,
  DaemonRemoteOptions,
  LaneSpec,
  PoolContext,
  PoolRemote,
} from "./daemon-lane.js";
import { type RemoteDormancy, runnersUsed } from "./dormant.js";
import { HEARTBEAT_MS, ownerOf } from "./lease.js";
import {
  isLocalPool,
  type LanePool,
  maxLeasesOf,
  type RemotePool,
  type RemoteStack,
} from "./pools.js";
import type { Liveness } from "./prune-unused.js";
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
 * again, so the next wake walks again. Until row 026-54, `"wait"` is
 * `"not-run"`. Once bound, the daemon never walks again (D20.6).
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
  /** The repository's key in `remote.json`. */
  readonly key: string;
  readonly stack: RemoteStack;
  /** The stack's label in notes (`stackLabel`). */
  readonly label: string;
  /** Today's body over one remote pool (`daemon-lane.ts`). */
  readonly poolRemote: (context: Omit<PoolContext, "options" | "say" | "key">) => PoolRemote;
}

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

/** The members of `RunnerAdapter` that answer a promise: a call during a walk waits for it. */
const ASYNC = new Set<PropertyKey>([
  "invalidate",
  "recheck",
  "affected",
  "closure",
  "enumerate",
  "testFiles",
  "globalSetups",
  "environment",
  "run",
  "releaseLane",
  "close",
]);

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

  const summarize = () => {
    say(stackSummaryLine(state, names, passed), REMOTE_SUMMARY_TOPIC);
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
      // D20.8: a reach that finds the pool full goes by `whenFull`; until row 026-54 "wait" is "not-run".
      whenLost: () => (full() ? (stack.whenFull === "local" ? "local" : "not-run") : pool.whenLost),
      slot,
      poolFull: () => fullNow(slot, name),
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
  const fullNow = async (slot: RouterSlot, name: string): Promise<string | null> => {
    if (slot.held() !== null || (await slot.claim())) return null;
    const claim = slot.last();
    const counts = claim?.kind === "full" ? ` ${claim.leased}/${claim.maxLeases}` : "";
    return `pool ${name} full${counts} (whenFull "${stack.whenFull}")`;
  };

  /** One walk of the stack (D20.3 to D20.5, D21). */
  const walkOnce = async (signal: AbortSignal): Promise<void> => {
    const passing: string[] = [];
    passed = passing;
    const used = runnersUsed(options.root, options.policy());
    for (const pool of stack.pools) {
      if (signal.aborted) return;
      const name = pool.name ?? pool.provider;
      if (!isLocalPool(pool)) {
        const lacks = used.find((runner) => !pool.runners.includes(runner));
        if (lacks !== undefined) {
          passing.push(`${name} lacks ${lacks}`);
          continue;
        }
      }
      // B1: every named pool claims, its cap read live: one loaded with none may have one now.
      const slot = slotOf({ ...pool, name });
      const free = await slot.claim(signal).catch((error: unknown) => {
        if (!signal.aborted) passing.push(`${name} unavailable (${String(error)})`);
        return null;
      });
      if (signal.aborted) {
        await slot.release();
        return;
      }
      if (free === null) continue;
      const claim = slot.last();
      if (claim?.kind === "full") {
        passing.push(`${name} full ${claim.leased}/${claim.maxLeases}`);
        continue;
      }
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
      passing.push(
        `${name} unreachable${outcome.reason === undefined ? "" : ` (${outcome.reason})`}`,
      );
    }
    // D20.5, D21: no pool bound; `whenFull` decides, never a pool's `whenLost`.
    if (stack.whenFull === "local") {
      bind({ pool: null, remote: null, slot: null }, { kind: "here" });
      return;
    }
    state = { kind: "none", whenFull: stack.whenFull };
    tellPool(null);
    summarize();
    options.log(`remote ${router.label}: no pool bound (${passing.join("; ")})`);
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

  /** Why a call that found no pool bound does nothing: the stack's summary. */
  const unboundWhy = () => `remote ${stackSummaryLine(state, names, passed)}`;

  /** A call of an unbound runner: run, not run; a keying call, refused with why; else nothing here. */
  const unbound = (entry: Entry, name: PropertyKey, args: unknown[]): Promise<unknown> => {
    if (name === "close") {
      entries.delete(entry);
      return entry.base.close();
    }
    if (name === "run") return Promise.resolve(notRun(unboundWhy()));
    if (name === "invalidate" || name === "recheck")
      return Promise.resolve({ recreatedProjects: [] });
    if (name === "releaseLane") return call(entry.base, name, args);
    return Promise.reject(new Error(`${unboundWhy()}; not planned here`));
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
    return new Proxy(base, {
      get(target, name) {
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
    dormant: () =>
      binding === null && walking === null && state.kind !== "here" && !exiting.signal.aborted,
    wake: startWalk,
    keptEagerBy: () => null,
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

/** D21.2: a run no pool takes: its files not run, with why. */
function notRun(why: string): RunReport {
  return {
    end: "crashed",
    durationMs: 0,
    completedFiles: [],
    results: [],
    fileErrors: [],
    failure: `${why}; not run here`,
  };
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
