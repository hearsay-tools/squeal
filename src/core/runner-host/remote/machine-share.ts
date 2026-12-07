import type { AbsolutePath } from "../../types/common.js";
import type { RemoteSleepOutcome } from "../../types/daemon.js";
import { RemoteRefusal } from "./connect.js";
import { type DiskProbe, judgeDisk } from "./disk-check.js";
import { DISK_RECHECK_MS, DiskRefusal, replacementBudget } from "./disk-recheck.js";
import type { LaneSleep } from "./lane.js";
import { HEARTBEAT_MS } from "./lease.js";
import { claimBeforeUse } from "./machine-claim.js";
import { MachineGone } from "./machine-gone.js";
import {
  changeMachinesSoon,
  forgetMachine,
  forgettingClaim,
  readMachines,
  recordMachine,
  updateMachine,
} from "./machines-store.js";
import { worktreePresence } from "./presence.js";
import {
  type MachineRecord,
  type MachineRequest,
  machineTemplate,
  type RemoteMachine,
  recordOf,
  shareable,
} from "./provider.js";
import { providerOf } from "./providers/index.js";
import type { Liveness } from "./prune-unused.js";
import { idleSleepMinutesOf, keepHoursOf, keepOf, type RemoteLane } from "./settings.js";
import {
  type CarriedSlot,
  EXIT_EVICT_MS,
  forgettingMachine,
  recordingAcquired,
  releaseEvicted,
  releaseEvictedAtExit,
  retargeting,
  sameTarget,
  shareLease,
} from "./share-lease.js";
import { closeMaster, controlSocket, multiplexed, type SshTarget } from "./ssh.js";

/*
 * Spec 026 D6, D7, D8 (rows 026-10, 026-11): one worktree's remote machine,
 * shared by every lane that goes there: each runner's (Vitest, each
 * node:test and pytest project), and each slow or group lane's per pass.
 * The first lane to connect acquires it and records it in
 * `remote-machines.json`; the others reach the same machine, over one ssh
 * connection while it is awake (`ssh.ts`, a ControlMaster). It is woken
 * only after Squeal put it to sleep or a lane lost it, and released once,
 * at the daemon's exit.
 *
 * Sleep (D12.4, B7) takes every lane: none may have a remote run or a
 * connect in flight; then each closes its channel, the shared connection
 * ends, and the machine is asked to sleep once and recorded once. D7.3:
 * after `idleSleepMinutes` with no remote run, connect or invalidation on
 * any lane, the machine sleeps so; the next remote run wakes it. A machine
 * that does not sleep when idle (a static host) has its idle channels
 * closed then, and is never recorded sleeping. The idle timer never holds
 * the daemon up; no ssh keepalive outlives it (`ControlPersist` is the
 * idle time).
 *
 * Review 0.1.617 B1: the daemon's exit starts no further work on the
 * machine. A queued `serial` work and a later `reach` are refused; an
 * acquire, wake, sleep or `serial` work in flight is waited for. Only then
 * does the shared connection end and the machine get released, once.
 *
 * Review 0.1.619 B3 (spec 026 D8.4): a machine whose tree keeps `.git`
 * counts as a Git repository only while that `.git` is at the worktree's
 * Git state (`gitCurrent`). Before a lane splits a tier, `refreshGit` reads
 * that state here; only when it moved does it reach the machine, as
 * `serial` work, so the exit waits for it or refuses it.
 *
 * Review 0.1.619-r2 N1: on such a machine a remote run holds a lease
 * (`gitLease`) for its time there, and a refresh that reaches the machine
 * waits until no run holds one, while runs that ask meanwhile wait for the
 * refresh: no test reads a `.git` that moves under it. Runs share the
 * lease, and a machine that keeps no `.git` current gives it at once.
 *
 * Spec 026 D11 (row 026-13): before the first host of each incarnation
 * (an acquire, or a wake after a sleep or a loss) starts, `checkDisk`
 * measures the machine's disk once for every lane. A degraded disk is
 * named in the log and status (`note`); `onSlowDisk: "warn"` goes on,
 * `"refuse"` refuses the machine. A machine that sleeps on idle (a managed
 * cloud instance) is replaced first, within the budget below: it is
 * released as removed, and the next connect acquires a fresh one.
 *
 * Review 0.1.620 B2, S1: the verdict holds for the whole incarnation, so a
 * second lane or a reconnect measures nothing. Row 026-59 (#330): a
 * refusal holds until its recheck is due (`DISK_RECHECK_MS` after its
 * measurement, `DiskRefusal.recheckAt`); the next connect then measures the
 * disk again. A machine that sleeps on idle, acquired or woken, is replaced
 * within `replacementBudget`: once per check, a bounded number an hour. A slow
 * machine stays the share's, and tracked, until its removal succeeded:
 * when it fails the machine is refused, not replaced, and the daemon's
 * exit, which waits for a removal in flight, removes it again. Review
 * 0.1.676 B1: only through the worktree's registry claim on it, so a
 * machine another worktree claimed after an idle sleep stays that
 * worktree's; a later healthy measure drops the removal.
 *
 * Row 026-20 (lessons O1): the daemon's exit aborts the acquire in flight
 * (`MachineRequest.signal`); a provider deletes a machine it created then.
 * Review 0.1.623 B1: the exit says so first (`beginExit`), at once, before
 * it waits for the lanes to close, since a lane's close waits for its
 * connect and so for the acquire. A machine acquired already is unchanged:
 * its work runs to its end, and `release` puts it to sleep.
 *
 * Review 0.1.620 N1: a wake of a machine that keeps `.git` current
 * (`syncGit`) brings `.git` to the worktree's Git state, so it waits for
 * the runs' leases as `refreshGit` does.
 *
 * Row 026-30: once the exit began (`exitSignal`), a Git refresh only
 * reads the worktree's Git state here and no write starts, and one waiting for the runs' leases is refused at once,
 * so a lane that no longer runs anything holds the exit up no more.
 *
 * Spec 026 D15.3 to D15.6 (row 026-46): a shareable machine (`shareable`)
 * is the worktree's by lease (`share-lease.ts`). Each reach that finds the
 * machine asleep, lost, unknown or its lease gone claims first, before any
 * provider call: the same machine is woken; another, or none, means the
 * provider's `acquire`, given the record claimed (`MachineRequest.claimed`).
 * The idle sleep lets the lease go (`sleeping`), so another worktree may
 * claim the machine, and the exit lets it go `detached`; both release the
 * machines the keep cap evicts `unused`, the exit within `EXIT_EVICT_MS`.
 * A shareable machine whose worktree is gone is not deleted for that alone
 * (D15.8): it is first in the keep cap's order. An `ssh` machine, and a
 * `command` one that does not sleep on idle, stays keyed by worktree.
 *
 * Spec 026 D19.5 to D19.7, D20.8 (row 026-52): a share of a named pool
 * claims machines of that pool only (`MachineRequest.pool`). A capped
 * pool's slot (`ShareOptions.slot`) is claimed before the lease claim of
 * any reach that has none, and the lease carries it (`share-lease.ts`):
 * renewed with it, and let go with it at the idle sleep and the exit.
 * A reach that finds the pool full fails with `PoolFull`, a loss and not
 * a refusal, so the lane retries it with its backoff.
 */

/** What the machine asks of each lane on it: whether it may sleep, and its sleep (`RemoteLaneRunner`). */
export interface SharedLane {
  busy(): string | null;
  sleep(machineSleep: () => Promise<void>): Promise<LaneSleep>;
}

export interface MachineShare {
  /** The machine, once a lane reached it; else `null`. */
  current(): RemoteMachine | null;
  /** The machine awake, acquired at the first call, and the ssh target its channels take. */
  reach(): Promise<{ readonly machine: RemoteMachine; readonly ssh: SshTarget }>;
  /** Reached and not put to sleep or lost since: a lane made per pass waits for its connect. */
  awake(): boolean;
  /** A lane's remote run, connect or invalidation: the idle clock starts again. */
  activity(): void;
  /**
   * `work` after every earlier `serial` work on the machine ended (a host's
   * start); refused, unrun, once `signal` aborted or the daemon's exit began.
   */
  serial<T>(work: () => Promise<T>, signal?: AbortSignal): Promise<T>;
  /** The daemon's exit began (`release`): no new work may reach the machine. */
  ending(): boolean;
  /**
   * The machine's tree is a Git repository at the worktree's Git state as
   * `refreshGit` last read it. A provider that keeps no `.git` current
   * (`RemoteMachine.syncGit` absent): its capability as it stands.
   */
  gitCurrent(): boolean;
  /**
   * The worktree's Git state read here; when the machine's `.git` is not at
   * it and the machine is awake, brought there as `serial` work. Refused,
   * unrun, once `signal` aborted or the daemon's exit began.
   */
  refreshGit(signal?: AbortSignal): Promise<void>;
  /**
   * N1: a remote run's lease on the machine's `.git`, held until the
   * returned call; waits while a refresh reaches the machine.
   */
  gitLease(): Promise<() => void>;
  /**
   * D11: the disk check of `m` with `probe`, once per incarnation of the
   * machine. Rejects with a `RemoteRefusal` for a refused slow disk; a
   * `FreshMachine` when the machine was released to be acquired again.
   */
  checkDisk(m: RemoteMachine, probe: () => Promise<DiskProbe>): Promise<void>;
  /** A lane lost its channel: the machine may have slept by itself, so the next reach wakes it. */
  lost(): void;
  /** `lane` takes part in the machine's sleep until the returned call. */
  join(lane: SharedLane): () => void;
  /** D12.4: every lane's channel closed, then the machine asked to sleep, once. */
  sleep(): Promise<RemoteSleepOutcome>;
  /**
   * Review 0.1.623 B1: the daemon's exit began. Aborts the acquire in flight
   * at once; waits for nothing, and leaves work on a machine acquired
   * already, and its `release`, as they are.
   */
  beginExit(): void;
  /**
   * Row 026-30: aborted once the daemon's exit began (`beginExit`), so a
   * lane's wait for remote permits ends then and no Git refresh starts.
   */
  readonly exitSignal: AbortSignal;
  /** The daemon's exit: the shared connection ended and the machine released (`daemon-exit`). */
  release(): Promise<void>;
  /**
   * Spec 030 D3.1 (row 030-03): the `squeal exec` command of hold `token`
   * uses the machine: until `execIdle(token)` no sleep, idle or asked for,
   * closes its connection or lets its lease go; the lease's heartbeat goes on.
   */
  execBusy(token: string): void;
  /** Spec 030 D3.2, D3.3: the command `token` no longer uses the machine; the idle clock starts again. */
  execIdle(token: string): void;
  /** The tokens `execBusy` marked and no `execIdle` cleared, oldest first. */
  execTokens(): readonly string[];
}

export interface ShareOptions {
  readonly lane: RemoteLane;
  readonly request: MachineRequest;
  readonly env?: NodeJS.ProcessEnv;
  readonly now?: () => number;
  /** D11: the machine's disk status line (`degraded disk: ...`). Absent: the log alone. */
  readonly note?: (text: string) => void;
  /** D17.1: the idle sleep let the machine's lease go after `minutes` idle. Absent: none. */
  readonly idleReleased?: (minutes: number) => void;
  /** D15.4: the lease's renewal period; absent, `HEARTBEAT_MS`. For tests. */
  readonly heartbeatMs?: number;
  /** D15.6: the exit's bound on the evicted machines' releases; absent, `EXIT_EVICT_MS`. For tests. */
  readonly evictMs?: number;
  /** D15.4: a lease holder's daemon; absent, `recordedDaemonLiveness`. For tests. */
  readonly daemonLive?: (root: AbsolutePath) => Liveness;
  /** D19.5, D19.6: the capped pool's slot a leased machine carries; absent, no cap. */
  readonly slot?: CarriedSlot;
}

/** How long the shared connection stays after its last channel on a machine with no idle sleep. */
const PERSIST_SECONDS = 600;

/** A lane refused the machine's sleep. */
class Busy extends Error {}

/** Work refused because its lane closed or the daemon's exit began. */
export class MachineEnding extends Error {}

/** D11: a slow disk refused a machine released to be replaced: its lane connects once more. */
export class FreshMachine extends RemoteRefusal {}

/** D20.8: a reach found its capped pool full: no lease is free now. */
export class PoolFull extends Error {}

export function shareMachine(options: ShareOptions): MachineShare {
  const { lane, request, env } = options;
  const now = options.now ?? Date.now;
  // The settings kept only entries whose provider is built in.
  const provider = providerOf(lane.provider);
  if (provider === null) throw new Error(`no remote provider "${lane.provider}"`);
  const key = { provider: provider.kind, worktreeId: request.worktreeId };
  const registry = env ?? process.env;
  const template = machineTemplate(provider.kind, lane.providerConfig);
  const lanes = new Set<SharedLane>();
  /** Spec 030 D3.1: the `squeal exec` commands on the machine, by hold token. */
  const execs = new Set<string>();
  let machine: RemoteMachine | null = null;
  /** Woken or acquired, and not put to sleep or lost since. */
  let awake = false;
  let reaching: Promise<RemoteMachine> | null = null;
  let last = now();
  let timer: NodeJS.Timeout | null = null;
  let released = false;
  let releasing: Promise<void> | null = null;
  let queue: Promise<unknown> = Promise.resolve();
  /** A sleep in flight, which the daemon's exit waits for. */
  let sleeping: Promise<unknown> = Promise.resolve();
  /** Row 026-98: a lease loss that met a busy lane or failed, retried from `activity()`. */
  let unclosedLoss: { readonly machine: RemoteMachine; readonly incarnation: number } | null = null;
  let retryingLoss = false;
  /**
   * D11: each acquire or wake starts an incarnation; S1: its disk verdict, a
   * refusal's reason or none. Row 026-59: a refusal's, until `recheckAt`.
   */
  let incarnation = 0;
  let verdict: {
    readonly at: number;
    readonly refusal: string | null;
    readonly recheckAt: number;
  } | null = null;
  /** Spec 029 D3.2: the SSH target a wake moved a machine to, which `machine.ssh` no longer is. */
  const moved = new WeakMap<RemoteMachine, SshTarget>();
  /** Spec 029 D3.3: the shared connection a lost machine's `lost()` closes, which the next reach waits for. */
  let closing: Promise<void> = Promise.resolve();
  /** B2: a slow machine's removal in flight, which the daemon's exit waits for. */
  let removing: Promise<unknown> | null = null;
  /** B2: the machine whose removal failed: the daemon's exit removes it again. */
  let unremoved: RemoteMachine | null = null;
  /** Row 026-59: the replacements of slow machines, bounded. */
  const budget = replacementBudget();
  let degraded = false;
  /** N1: remote runs holding the Git lease, and the refresh that waits for none or writes now. */
  let leased = 0;
  let quiet: (() => void)[] = [];
  let gitWriting: Promise<void> | null = null;
  const refused = () => new MachineEnding("the daemon's exit released the remote machine");
  /** Row 026-20 (lessons O1): aborted when the exit begins, so an acquire in flight stops. */
  const exiting = new AbortController();
  const asked: MachineRequest = {
    ...request,
    signal:
      request.signal === undefined
        ? exiting.signal
        : AbortSignal.any([request.signal, exiting.signal]),
  };
  /** The exit began (`beginExit`), or `release` with it. */
  const exited = () => released || exiting.signal.aborted;

  const track = (write: () => void) => {
    try {
      write();
    } catch (error) {
      request.log(`remote machines file not written: ${String(error)}`);
    }
  };
  /** Close every lane's channel and the shared SSH master without sleeping the machine itself. */
  const closeChannels = (m: RemoteMachine, lostAt: number) => {
    // Review 0.1.723 B1: a reach that claimed and woke a machine while the lanes closed owns
    // the lanes' new channels and the master; the loss this close answers no longer stands.
    const stands = () => machine === m && incarnation === lostAt && !awake;
    return sleepAll(
      m,
      async () => {
        if (!stands()) return;
        const at = socket(m);
        if (at !== null) await closeMaster(sshOf(m), at);
      },
      stands,
    );
  };
  /** Row 026-98: retry closing channels after a lease loss that met a busy lane or failed. */
  const retryLeaseLoss = () => {
    const loss = unclosedLoss;
    if (loss === null) return;
    if (machine !== loss.machine || incarnation !== loss.incarnation || awake || exited()) {
      unclosedLoss = null;
      return;
    }
    if (retryingLoss) return;
    retryingLoss = true;
    void closeChannels(loss.machine, loss.incarnation)
      .then(
        (slept) => {
          if (slept === "slept" && unclosedLoss === loss) unclosedLoss = null;
        },
        () => {},
      )
      .finally(() => {
        retryingLoss = false;
      });
  };
  /** D15.4, row 026-98: a renewal found the lease taken: the channels close now, or at the first free `activity()`. */
  const leaseLost = (id: string) => {
    const m = machine;
    if (m?.id !== id || exited()) return;
    request.log(`remote machine ${id}: its lease was taken; the next run claims a machine again`);
    awake = false;
    verdict = null;
    disarm();
    const at = incarnation;
    const remember = () => {
      if (machine === m && incarnation === at && !awake && !exited()) {
        unclosedLoss = { machine: m, incarnation: at };
      }
    };
    void closeChannels(m, at).then((slept) => {
      if (slept !== "slept") remember();
    }, remember);
  };
  const lease = shareLease({
    claimant: {
      provider: provider.kind,
      repositoryKey: request.repositoryKey,
      template,
      worktreeId: request.worktreeId,
      worktreeRoot: request.worktreeRoot,
      // D19.7: a named pool's share claims and evicts that pool's machines only.
      ...(request.pool === undefined ? {} : { pool: request.pool }),
    },
    env: registry,
    ...(options.slot === undefined ? {} : { slot: options.slot }),
    slotLost: () => {
      request.log(`pool ${request.pool ?? ""}: its slot was gone at a heartbeat; claimed again`);
      const m = machine;
      // D19.5: a slot gone is claimed again; when the pool is full then, the machine goes as at idle.
      void options.slot
        ?.claim()
        .then((free) => {
          if (free || m === null || machine !== m || exited()) return;
          request.log(`pool ${request.pool ?? ""} is full; remote machine ${m.id} let go`);
          return sleepAll(m).then(() => {});
        })
        .catch((error: unknown) => {
          request.log(`pool ${request.pool ?? ""}: slot not claimed again: ${String(error)}`);
        });
    },
    cap: { keep: keepOf(lane), keepHours: keepHoursOf(lane) },
    heartbeatMs: options.heartbeatMs ?? HEARTBEAT_MS,
    now,
    log: request.log,
    lost: leaseLost,
    ...(options.daemonLive === undefined ? {} : { daemonLive: options.daemonLive }),
  });
  /** The evicted machines' releases of idle sleeps, which the exit aborts and never waits for. */
  const evicting = new AbortController();
  const evictedRelease = { provider, config: lane.providerConfig, env: registry, log: request.log };
  /**
   * D15.1: whether the machine is the worktree's by lease. Before any is
   * known, its provider's `sharing` says (spec 029 D1): `always` yes,
   * `never` no, `when-sleeps-on-idle` unless the worktree's record names a
   * machine that does not sleep on idle.
   */
  const leases = (): boolean => {
    if (machine !== null) return shareable(machine);
    if (provider.sharing !== "when-sleeps-on-idle") return provider.sharing === "always";
    return !readMachines(registry).machines.some(
      (m) => m.provider === key.provider && m.worktreeId === key.worktreeId && !shareable(m),
    );
  };
  /** D15.3: claimed before any provider call; the record `acquire` is to reuse, else `null`. */
  const reclaim = async (): Promise<MachineRecord | null> => {
    const claimed = await lease.claim(exiting.signal).catch((error: unknown) => {
      throw exited() ? refused() : error;
    });
    const m = machine;
    if (claimed !== null && m !== null && claimed.id === m.id) return null;
    if (m !== null) {
      // Its lease was taken or let go, and another machine, or none, is the worktree's now.
      request.log(`remote machine ${m.id} is no longer this worktree's; reaching another`);
      machine = null;
      awake = false;
      verdict = null;
      disarm();
      const at = socket(m);
      if (at !== null) await closeMaster(sshOf(m), at).catch(() => {});
    }
    return claimed;
  };
  /** The record of `acquired`, leased to the worktree, by `(provider, id)`. */
  const recordAcquired = async (acquired: RemoteMachine, claimed: MachineRecord | null) => {
    const record = recordOf(acquired, request, now(), template);
    const stale = claimed !== null && claimed.id !== acquired.id ? claimed : null;
    try {
      await changeMachinesSoon(registry, recordingAcquired(record, stale));
    } catch (error) {
      request.log(`remote machines file not written: ${String(error)}`);
    }
    if (shareable(acquired)) lease.hold(acquired.id);
    else lease.drop();
  };
  /** Spec 029 D3.2: `m`'s moved SSH target written to its record, by `(provider, id)`. */
  const recordMoved = async (m: RemoteMachine) => {
    const ssh = sshOf(m);
    await changeMachinesSoon(registry, retargeting(m, ssh)).catch((error: unknown) => {
      request.log(`remote machines file not written: ${String(error)}`);
    });
  };
  /** D15.5: the lease let go at a sleep, and the machines the keep cap evicts released, unawaited. */
  const releaseAtSleep = async (m: RemoteMachine) => {
    const evicted = await lease.release(m, "sleeping").catch((error: unknown) => {
      request.log(`remote machine ${m.id}: lease not released: ${String(error)}`);
      return [];
    });
    void releaseEvicted(evicted, { ...evictedRelease, signal: evicting.signal });
  };
  const idleMs = (m: RemoteMachine) =>
    idleSleepMinutesOf(lane, m.capabilities.sleepOnIdle) * 60_000;
  /** Spec 029 D3.2: `m`'s SSH target, as its last wake moved it, else as acquired. */
  const sshOf = (m: RemoteMachine): SshTarget => moved.get(m) ?? m.ssh;
  const socket = (m: RemoteMachine) => controlSocket(sshOf(m), m.id, request.worktreeRoot);
  const target = (m: RemoteMachine): SshTarget => {
    const at = socket(m);
    const idle = idleMs(m);
    const ssh = sshOf(m);
    return at === null ? ssh : multiplexed(ssh, at, idle > 0 ? idle / 1000 : PERSIST_SECONDS);
  };
  /**
   * Spec 029 D3.2: `woke`, the target `m`'s wake resolved, taken when it
   * moved the machine from `was` (captured before `wake`, since a provider's
   * `m.ssh` getter may already reflect `woke`): the shared connection to the
   * old one closed, and the new one recorded. False when it did not move.
   */
  const moveTo = async (
    m: RemoteMachine,
    // biome-ignore lint/suspicious/noConfusingVoidType: what `RemoteMachine.wake` resolves
    woke: SshTarget | void,
    was: SshTarget = sshOf(m),
  ): Promise<boolean> => {
    if (woke === undefined || sameTarget(woke, was)) return false;
    const at = socket(m);
    if (at !== null) await closeMaster(was, at);
    moved.set(m, woke);
    request.log(`remote machine ${m.id} woke at ${woke.destination} (was ${was.destination})`);
    return true;
  };

  const disarm = () => {
    if (timer !== null) clearTimeout(timer);
    timer = null;
  };
  const arm = (m: RemoteMachine) => {
    const idle = idleMs(m);
    if (idle <= 0 || timer !== null || released) return;
    timer = setTimeout(() => void idleCheck(m), Math.max(0, idle - (now() - last)));
    timer.unref();
  };
  const idleCheck = async (m: RemoteMachine) => {
    timer = null;
    if (!awake || released || machine !== m) return;
    if (now() - last < idleMs(m)) return arm(m);
    const slept = await sleepAll(m).catch((error: unknown) => {
      request.log(`remote machine ${m.id} did not sleep when idle: ${String(error)}`);
      return null;
    });
    if (slept === "slept") {
      request.log(`remote machine ${m.id}: idle ${idleMs(m) / 60_000} min; asleep`);
      if (shareable(m)) options.idleReleased?.(idleMs(m) / 60_000);
    } else {
      // Busy, or its sleep failed: idle again from now.
      last = now();
      arm(m);
    }
  };

  /** Every lane's channel closed, the connection ended, then the machine's own sleep, once. */
  const sleepAll = (
    m: RemoteMachine,
    inner?: () => Promise<void>,
    stands?: () => boolean,
  ): Promise<LaneSleep> => {
    const run = sleepChain(m, inner, stands);
    sleeping = run.catch(() => {});
    return run;
  };
  /**
   * Every lane's channel closed, then `inner`: by default the machine's sleep.
   * `stands`, read before each lane after the first busy read: once false, no
   * further lane is closed (review 0.1.723 B1). Absent: every lane, as before.
   */
  const sleepChain = async (
    m: RemoteMachine,
    inner?: () => Promise<void>,
    stands?: () => boolean,
  ): Promise<LaneSleep> => {
    // Spec 030 D3.1: a `squeal exec` command keeps the machine, its connection and its lease.
    if (execs.size > 0) return { busy: execBusyText(execs.size) };
    const busy = [...lanes].map((l) => l.busy()).find((why) => why !== null);
    if (busy !== undefined) return { busy };
    const asleep = async () => {
      const at = socket(m);
      if (at !== null) await closeMaster(sshOf(m), at);
      awake = false;
      disarm();
      await m.sleep();
      if (shareable(m)) {
        if (lease.holds(m.id)) await releaseAtSleep(m);
      } else if (m.capabilities.sleepOnIdle) {
        track(() => updateMachine(key, { status: "sleeping" }, env));
      }
    };
    const chain = [...lanes].reduceRight<() => Promise<void>>(
      (inner, shared) => async () => {
        if (stands !== undefined && !stands()) return;
        const slept = await shared.sleep(inner);
        if (slept !== "slept") throw new Busy(slept.busy);
      },
      inner ?? asleep,
    );
    try {
      await chain();
      return "slept";
    } catch (error) {
      if (error instanceof Busy) return { busy: error.message };
      throw error;
    }
  };

  /** D19.3, D20.8: a capped pool's slot claimed before the lease when none is held; `PoolFull` when refused. */
  const claimSlot = async () => {
    const { slot } = options;
    if (slot === undefined || slot.held() !== null) return;
    const free = await slot.claim(exiting.signal).catch((error: unknown) => {
      throw exited() ? refused() : error;
    });
    if (!free) throw new PoolFull(`pool ${request.pool ?? ""} is full: no lease is free now`);
  };

  /**
   * Before any provider call: a leased machine's claim (D15.3), the record
   * `acquire` is to reuse; else the worktree's record's (row 026-43).
   */
  const claimFirst = async (leased: boolean): Promise<MachineRecord | null> => {
    if (leased) {
      await claimSlot();
      // Review 0.1.670 B2: after a pause longer than the heartbeat, the registry says whose it is.
      const claimed =
        machine === null || !awake || !lease.confirmed(machine.id) ? await reclaim() : null;
      if (released) throw refused();
      return claimed;
    }
    if (machine === null || !awake) {
      // Row 026-43 (review 0.1.667 B2): claimed before any reuse, so no prune deletes it meanwhile.
      const gone = await claimBeforeUse({
        key,
        provider,
        config: lane.providerConfig,
        env: env ?? process.env,
        at: now(),
        signal: exiting.signal,
        log: request.log,
      }).catch((error: unknown) => {
        throw exited() ? refused() : error;
      });
      if (gone !== null && machine?.id === gone) {
        machine = null;
        awake = false;
        disarm();
      }
      if (released) throw refused();
    }
    return null;
  };

  /**
   * Row 026-108 S1 (#343): `m`'s wake proved it gone. It is dropped, with
   * its record and its lease, so the next reach acquires another instead
   * of waking it again.
   */
  const dropGone = async (m: RemoteMachine, error: MachineGone) => {
    request.log(
      `remote machine ${m.id} is gone (${error.message}); the next reach acquires another`,
    );
    machine = null;
    awake = false;
    verdict = null;
    disarm();
    if (lease.holds(m.id)) lease.drop();
    const at = socket(m);
    if (at !== null) await closeMaster(sshOf(m), at).catch(() => {});
    await changeMachinesSoon(registry, forgettingMachine(m)).catch((e: unknown) => {
      request.log(`remote machines file not written: ${String(e)}`);
    });
  };

  const reachOnce = async (): Promise<RemoteMachine> => {
    await closing;
    const leased = leases();
    const claimed = await claimFirst(leased);
    if (machine === null) {
      const slotIndex = heldSlotIndex(options.slot);
      const acquired = await provider.acquire(
        {
          ...asked,
          ...(claimed === null ? {} : { claimed }),
          ...(slotIndex === null ? {} : { slotIndex }),
        },
        lane.providerConfig,
      );
      // Acquired during the exit too: recorded, and `release` waits for this and releases it.
      machine = acquired;
      incarnation++;
      if (leased) await recordAcquired(acquired, claimed);
      else track(() => recordMachine(recordOf(acquired, request, now(), template), env));
      if (released) throw refused();
    } else if (!awake) {
      const m = machine;
      const was = sshOf(m);
      const wake = () =>
        m.wake(asked.signal).catch((error: unknown) => {
          throw exited() ? refused() : error;
        });
      // N1: the wake moves `.git` too, so it waits for the runs there as `writeGit` does.
      const woke = await (m.syncGit === undefined ? wake() : asWriter(wake)).catch(
        async (error: unknown) => {
          if (error instanceof MachineGone && machine === m) await dropGone(m, error);
          throw error;
        },
      );
      incarnation++;
      const moves = await moveTo(m, woke, was);
      if (released) throw refused();
      // D15.3: a leased machine's claim marked it awake and used already.
      if (!leased) track(() => updateMachine(key, { status: "awake", lastUsedAt: now() }, env));
      if (moves) await recordMoved(m);
    }
    awake = true;
    last = now();
    arm(machine);
    return machine;
  };

  const serial = <T>(work: () => Promise<T>, signal?: AbortSignal): Promise<T> => {
    if (released) return Promise.reject(refused());
    const turn = () => {
      if (released) throw refused();
      if (signal?.aborted === true) throw new MachineEnding("its lane closed");
      return work();
    };
    const run = queue.then(turn, turn);
    queue = run.catch(() => {});
    return run;
  };

  /** N1: resolves once no remote run holds the Git lease, `signal` aborted or the exit began. */
  const leaseFree = (signal?: AbortSignal): Promise<void> =>
    new Promise((resolve) => {
      if (leased === 0 || exited() || signal?.aborted === true) return resolve();
      quiet.push(resolve);
      signal?.addEventListener("abort", () => resolve(), { once: true });
    });

  /**
   * N1: `write` once no remote run holds the Git lease, while runs that ask
   * for one wait; refused, unrun, once the daemon's exit began meanwhile.
   */
  const asWriter = async <T>(write: () => Promise<T>, signal?: AbortSignal): Promise<T> => {
    let open = () => {};
    gitWriting = new Promise((resolve) => {
      open = resolve;
    });
    try {
      await leaseFree(signal);
      if (exited()) throw refused();
      return await write();
    } finally {
      gitWriting = null;
      open();
    }
  };

  /** N1: `m`'s `.git` brought to the worktree's Git state once no run holds the lease. */
  const writeGit = async (m: RemoteMachine, signal?: AbortSignal) => {
    if (!awake || machine !== m || exited()) return;
    await asWriter(async () => {
      if (awake && machine === m && signal?.aborted !== true) await m.syncGit?.(target(m), signal);
    }, signal);
  };

  /** D11: the line of a slow disk in status; a healthy one after it clears the line. */
  const diskNote = (m: RemoteMachine, text: string | null) => {
    if (text === null && !degraded) return;
    degraded = text !== null;
    options.note?.(`remote ${m.id}: ${text ?? "disk within its limit again"}`);
  };
  const checkDisk = async (m: RemoteMachine, probe: () => Promise<DiskProbe>) => {
    const at = incarnation;
    if (verdict?.at === at && machine === m) {
      const { refusal, recheckAt } = verdict;
      if (refusal === null) return;
      // Row 026-59: a refusal holds until its recheck is due; then the disk is measured again.
      if (now() < recheckAt) throw new DiskRefusal(refusal, recheckAt);
    }
    const judged = await judgeDisk(lane.diskCheck, probe);
    if (judged.kind === "unmeasured") {
      // Not a verdict on the disk: the host's start says what is wrong with the machine.
      request.log(`remote machine ${m.id}: disk not measured: ${judged.why}`);
      return;
    }
    if (judged.kind !== "slow") {
      // B1: a disk within its limit again leaves nothing for the exit to remove.
      if (unremoved === m) unremoved = null;
      if (judged.kind === "healthy") {
        request.log(`remote machine ${m.id}: disk ${judged.probe.medianMs.toFixed(2)} ms/sync`);
        diskNote(m, null);
      }
      verdict = { at, refusal: null, recheckAt: Number.POSITIVE_INFINITY };
      return;
    }
    request.log(`remote machine ${m.id}: ${judged.text}`);
    if (lane.diskCheck.onSlowDisk === "warn") {
      diskNote(m, `${judged.text}; runs go there anyway (onSlowDisk "warn")`);
      verdict = { at, refusal: null, recheckAt: Number.POSITIVE_INFINITY };
      return;
    }
    const measuredAt = now();
    // Spec 029 D1: a provider whose fresh machine would land on the same storage keeps it, refused.
    const replaceable = provider.replaceOnSlowDisk && m.capabilities.sleepOnIdle;
    if (replaceable && machine === m && !released && removing === null) {
      const kept = budget.refusal(measuredAt);
      if (kept === null) {
        budget.spend(measuredAt);
        await replace(m, judged.text);
      } else request.log(`remote machine ${m.id} kept: ${kept}`);
    }
    diskNote(m, `${judged.text}; refused (onSlowDisk "refuse")`);
    const recheckAt = measuredAt + DISK_RECHECK_MS;
    verdict = { at, refusal: judged.text, recheckAt };
    throw new DiskRefusal(judged.text, recheckAt);
  };

  /**
   * B2: `m` removed so that the next connect acquires a fresh machine
   * (`FreshMachine`). Kept, tracked and awake again when its removal
   * fails: then it returns, and the caller refuses it.
   */
  const replace = async (m: RemoteMachine, text: string): Promise<void> => {
    diskNote(m, `${text}; acquiring a fresh machine instead`);
    const wasAwake = awake;
    awake = false;
    disarm();
    const removal = (async () => {
      const shared = socket(m);
      if (shared !== null) await closeMaster(sshOf(m), shared);
      await m.release("worktree-removed");
    })();
    removing = removal.catch(() => {});
    try {
      await removal;
    } catch (error) {
      request.log(`remote machine ${m.id} not removed, kept and refused: ${String(error)}`);
      unremoved = m;
      if (released || machine !== m) return;
      awake = wasAwake;
      if (awake) arm(m);
      return;
    } finally {
      removing = null;
    }
    machine = null;
    if (unremoved === m) unremoved = null;
    verdict = null;
    if (shareable(m)) {
      lease.drop();
      await changeMachinesSoon(registry, forgettingMachine(m)).catch((error: unknown) => {
        request.log(`remote machines file not written: ${String(error)}`);
      });
    } else {
      track(() => forgetMachine(key, env));
    }
    if (released) throw refused();
    throw new FreshMachine(text);
  };

  /** The exit began: the acquire in flight aborts, and a refresh or wake waiting for the leases writes nothing. */
  const beginExit = () => {
    exiting.abort();
    const waiting = quiet;
    quiet = [];
    for (const resolve of waiting) resolve();
  };

  /** Every work in flight on the machine ended, then the connection closed and the machine released. */
  const releaseOnce = async (): Promise<void> => {
    released = true;
    beginExit();
    disarm();
    // A queued work, refused at its turn, still waits for those before it.
    await queue;
    await reaching?.catch(() => {});
    await sleeping;
    await removing;
    evicting.abort();
    const m = machine;
    if (m === null || shareable(m)) return exitLeased(m);
    awake = false;
    const at = socket(m);
    if (at !== null) await closeMaster(sshOf(m), at);
    // B2: a slow machine whose removal failed is removed now, and forgotten once it is.
    // Row 026-37 (#301): so is one whose worktree is already gone, as `squeal remote prune` would.
    // Review 0.1.658 B2: gone only when confirmed missing; a path that cannot be checked keeps it.
    // N1: this machine is this daemon's, acquired and recorded here, so its path is of this scope.
    const presence = worktreePresence(request.worktreeRoot);
    if (presence === "unknown") {
      request.log(
        `remote machine ${m.id} kept: its worktree ${request.worktreeRoot} could not be checked`,
      );
    }
    const removed = unremoved === m || presence === "gone";
    let gone = false;
    try {
      await m.release(removed ? "worktree-removed" : "daemon-exit");
      gone = removed;
    } catch (error) {
      request.log(`remote machine ${m.id} not released: ${String(error)}`);
    }
    // B3: forget only this machine's record; a replacement written meanwhile stays.
    track(() =>
      gone
        ? forgetMachine(key, env, { id: m.id })
        : // Row 026-43: from now the machine has no daemon; the prune deletes it after `deleteUnusedHours`.
          updateMachine(key, { status: "detached", detachedAt: now() }, env),
    );
  };

  /**
   * Review 0.1.676 B1: a slow machine whose removal failed, removed at the
   * exit only through the worktree's registry claim (`claimRemoval`): when
   * another worktree claimed it since, its lease and record stand and the
   * exit goes on as for a machine not held (false). Claimed, it is removed
   * and forgotten; a removal that fails again leaves it `deleting`, for the
   * next prune.
   */
  const removeAtExit = async (m: RemoteMachine): Promise<boolean> => {
    unremoved = null;
    const claim = await lease.claimRemoval(m).catch((error: unknown) => {
      request.log(`remote machine ${m.id}: not claimed for removal: ${String(error)}`);
      return null;
    });
    if (claim === null) {
      request.log(`remote machine ${m.id} not removed at the exit: another worktree holds it`);
      return false;
    }
    try {
      await m.release("worktree-removed");
    } catch (error) {
      request.log(`remote machine ${m.id} not removed, left to the next prune: ${String(error)}`);
      return true;
    }
    await changeMachinesSoon(registry, forgettingClaim(claim)).catch((error: unknown) => {
      request.log(`remote machines file not written: ${String(error)}`);
    });
    return true;
  };

  /**
   * D15.6: the exit of a share whose machine is leased (or none reached,
   * a claim held): the machine released `daemon-exit` while still the
   * worktree's, or removed after a failed removal; then, in one edit, the
   * lease let go `detached` and the keep cap's evictions claimed, which are
   * released `unused` within `EXIT_EVICT_MS`.
   */
  const exitLeased = async (m: RemoteMachine | null): Promise<void> => {
    const held = lease.held();
    if (m === null && held === null) return;
    const ours = m !== null && lease.holds(m.id);
    if (m !== null) {
      awake = false;
      const at = socket(m);
      if (at !== null) await closeMaster(sshOf(m), at);
    }
    // B1: a machine the registry no longer gives this worktree to remove is not released either.
    const retained = m !== null && unremoved === m;
    if (retained && (await removeAtExit(m))) return;
    if (m !== null && ours && !retained) {
      await m.release("daemon-exit").catch((error: unknown) => {
        request.log(`remote machine ${m.id} not released: ${String(error)}`);
      });
    }
    const of = m ?? { provider: provider.kind, id: held as string };
    const evicted = await lease.release(of, "detached").catch((error: unknown) => {
      request.log(`remote machine ${of.id}: lease not released at the exit: ${String(error)}`);
      return [];
    });
    await releaseEvictedAtExit(evicted, evictedRelease, options.evictMs ?? EXIT_EVICT_MS);
  };

  return {
    current: () => machine,
    async reach() {
      if (released) throw refused();
      // Lanes that connect at once share one acquire or wake.
      reaching ??= reachOnce().finally(() => {
        reaching = null;
      });
      const reached = await reaching;
      if (released) throw refused();
      return { machine: reached, ssh: target(reached) };
    },
    serial,
    ending: () => released,
    gitCurrent() {
      const m = machine;
      return m?.capabilities.hasGitRepository === true && (m?.gitCurrent?.() ?? true);
    },
    async refreshGit(signal) {
      const m = machine;
      if (m?.syncGit === undefined) return;
      // Row 026-30: after the exit began only this read runs, so `gitCurrent` stays true to it.
      // No SSH while the worktree's Git state is the one last found there; the read here always.
      if (await m.syncGit(null, signal)) return;
      if (!awake || exited() || signal?.aborted === true) return;
      await serial(() => writeGit(m, signal), signal);
    },
    async gitLease() {
      // A machine that keeps no `.git` current: no lease, so its runs never wait on one another.
      if (machine?.syncGit === undefined) return () => {};
      while (gitWriting !== null) await gitWriting;
      leased++;
      let held = true;
      return () => {
        if (!held) return;
        held = false;
        leased--;
        if (leased > 0) return;
        const waiting = quiet;
        quiet = [];
        for (const resolve of waiting) resolve();
      };
    },
    checkDisk,
    awake: () => awake,
    activity() {
      last = now();
      retryLeaseLoss();
    },
    lost() {
      awake = false;
      verdict = null;
      // Spec 029 D3.3: a guest stopped or moved leaves no master bound to its old address.
      const m = machine;
      const at = m === null ? null : socket(m);
      if (m !== null && at !== null) closing = closeMaster(sshOf(m), at);
    },
    join(shared) {
      lanes.add(shared);
      return () => lanes.delete(shared);
    },
    async sleep() {
      const m = machine;
      if (m === null)
        return {
          kind: "none",
          reason: `remote ${lane.target ?? lane.provider} reached no machine yet`,
        };
      const named = { provider: m.provider, machine: m.id };
      if (released) return { kind: "busy", ...named, reason: "the daemon's exit is releasing it" };
      if (removing !== null)
        return { kind: "busy", ...named, reason: "its slow disk's removal is in flight" };
      if (!m.capabilities.sleepOnIdle) return { kind: "always-on", ...named };
      const slept = await sleepAll(m);
      return slept === "slept"
        ? { kind: "slept", ...named }
        : { kind: "busy", ...named, reason: slept.busy };
    },
    beginExit,
    exitSignal: exiting.signal,
    release() {
      releasing ??= releaseOnce();
      return releasing;
    },
    execBusy(token) {
      execs.add(token);
      last = now();
    },
    execIdle(token) {
      if (!execs.delete(token)) return;
      // D3.2: idle from the command's end; a lease loss met busy closes its channels now.
      last = now();
      retryLeaseLoss();
      const m = machine;
      if (m !== null && awake && execs.size === 0) arm(m);
    },
    execTokens: () => [...execs],
  };
}

/** Spec 030 D3.1: why a sleep is refused while `count` `squeal exec` commands use the machine. */
export function execBusyText(count: number): string {
  return count === 1
    ? "a squeal exec command runs on it"
    : `${count} squeal exec commands run on it`;
}

/**
 * Spec 026 D22 (row 026-55): the index of the slot `slot` holds now, read
 * from its record's id (`slotId`: `slot:<pool>:<slotIndex>`); `null` when
 * none is held. The router claimed it before the acquire (D20.3).
 */
export function heldSlotIndex(slot: CarriedSlot | undefined): number | null {
  const held = slot?.held() ?? null;
  if (held === null) return null;
  const index = /:(\d+)$/.exec(held.id)?.[1];
  return index === undefined ? null : Number(index);
}
