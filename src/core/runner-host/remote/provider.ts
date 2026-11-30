import type { AbsolutePath, EpochMs, WorktreeId } from "../../types/common.js";
import type { RemotePlaces } from "./bundle.js";
import { machineScope } from "./presence.js";
// Spec 029 D1: the traits are read through the registry. Its modules import
// from here only types, or values read inside functions, so the cycle is inert.
import { providerOf } from "./providers/index.js";
import type { LaneStart } from "./settings.js";
import type { SshTarget } from "./ssh.js";

/*
 * Spec 026 D6 (row 026-10): every remote lane reaches its machine through
 * this seam and never branches on a vendor name. A provider acquires a
 * machine for one worktree and brings it to an SSH-ready state; the lane
 * then speaks the runner-host protocol over `machine.ssh` as for any
 * static host (spec 021 Part 3). `wake`, `sleep` and `release` let a
 * provider stop compute while the lane is idle and free the machine when
 * the worktree is gone.
 */

export interface MachineCapabilities {
  /** True when the remote tree holds `.git` (lets 021 D19 `needsRepository` tests run remotely). */
  readonly hasGitRepository: boolean;
  /** True when closing idle SSH connections lets the provider stop compute billing or sleep the host. */
  readonly sleepOnIdle: boolean;
  /** True when the host key may rotate across relocations or restarts (the provider supplies its own SSH args). */
  readonly ephemeralHostKey: boolean;
}

/** A static host: none of the capabilities (D7.1). */
export const STATIC_CAPABILITIES: MachineCapabilities = {
  hasGitRepository: false,
  sleepOnIdle: false,
  ephemeralHostKey: false,
};

export interface MachineRequest {
  /** The key of the repository's entry in `remote.json`: its root path or one of its remote URLs. */
  readonly repositoryKey: string;
  readonly worktreeId: WorktreeId;
  readonly worktreeRoot: AbsolutePath;
  readonly commonDir: AbsolutePath;
  readonly remoteUrls: readonly string[];
  /** Local Node version string (e.g. `v26.13.0`), used by providers that provision Node. */
  readonly nodeVersion: string;
  readonly log: (line: string) => void;
  /** The env a provider's own processes (hooks, `ssh`) run with. Default the daemon's. */
  readonly env?: NodeJS.ProcessEnv;
  /**
   * Row 026-20 (lessons O1): aborts when the daemon's exit began. An
   * `acquire` then starts no machine, and deletes one it created meanwhile,
   * so none is left billing untracked. Absent: never.
   */
  readonly signal?: AbortSignal;
  /**
   * Spec 026 D15.3 (Slice 1): the shareable machine the core claimed and
   * leased for this worktree before calling `acquire`. A provider reuses it
   * and never looks a machine up by `worktreeId`. Absent: none was free, or
   * the machine is not shareable; the provider creates or finds one as before.
   */
  readonly claimed?: MachineRecord;
  /**
   * Spec 026 D19.7 (row 026-50): the named pool the machine is acquired
   * for; its record carries it. Absent: a legacy entry's anonymous pool.
   */
  readonly pool?: string;
  /**
   * Spec 026 D22 (row 026-55): the index of the capped pool's slot the
   * daemon holds as the machine is acquired. An `ssh` provider keeps one
   * tree per slot (`slotTreeDir`). Absent: no slot is held (no cap, or a
   * legacy entry).
   */
  readonly slotIndex?: number;
}

/**
 * Why a machine is released: `idle` sleeps, `daemon-exit` sleeps or
 * detaches, `worktree-removed` destroys. Row 026-43: `unused`, no daemon
 * used it for the lane's `deleteUnusedHours`, destroys as `worktree-removed` does.
 */
export type ReleaseReason = "idle" | "daemon-exit" | "worktree-removed" | "unused";

export interface RemoteMachine {
  /** Stable display id for status and logs, e.g. `build-box`, `agent37:eu:vm:c0myhlo00m`, `cmd:lan-1`. */
  readonly id: string;
  readonly provider: string;
  readonly ssh: SshTarget;
  readonly places: RemotePlaces;
  readonly capabilities: MachineCapabilities;
  /** The provider's own state for this machine, kept in `remote-machines.json` (JSON). */
  readonly state?: unknown;
  /**
   * Ensures the machine is awake and SSH-reachable before opening a runner-host channel.
   * Spec 029 D3.1: resolves the machine's SSH target when waking moved it (a new
   * address, new args); the core then uses and records that one. `void`: unchanged.
   */
  // biome-ignore lint/suspicious/noConfusingVoidType: a provider's `async () => {}` wake (`Promise<void>`) stays one
  wake(signal?: AbortSignal): Promise<SshTarget | void>;
  /** Notifies the provider after the daemon closes idle SSH channels so compute may sleep. */
  sleep(): Promise<void>;
  /**
   * Lifecycle release: `idle` sleeps, `daemon-exit` sleeps or detaches, `worktree-removed` and `unused` destroy.
   * Review 0.1.658 B1: `signal` ends the provider's own work (its HTTP call, its hook process)
   * where it stands; the release then rejects, and the machine's fate is unknown.
   */
  release(reason: ReleaseReason, signal?: AbortSignal): Promise<void>;
  /**
   * Review 0.1.619 B3 (spec 026 D8.4): on a machine whose tree keeps `.git`
   * (`hasGitRepository`), whether that `.git` was found at the worktree's
   * Git state (HEAD, its branch or detached, the tags) as `syncGit` last
   * read it here. Absent: the provider does not keep it current, and the
   * capability stands as it is.
   */
  gitCurrent?(): boolean;
  /**
   * Reads the worktree's Git state here and, when the remote `.git` is not
   * at it and `ssh` is given, brings it there now: `.git` alone, never a
   * working-tree file. `ssh` `null`: the read here alone, no SSH. Resolves
   * `gitCurrent()` after; never rejects. `acquire` and `wake` call it too.
   */
  syncGit?(ssh: SshTarget | null, signal?: AbortSignal): Promise<boolean>;
}

/**
 * Where a tracked machine stands, as `squeal remote list` shows it (D12).
 * Row 026-43 (review 0.1.667 B2): `deleting`, a prune claimed it to
 * release it; no daemon reuses it, and the next prune or the worktree's
 * next daemon releases it again when that prune ended first.
 */
export type MachineStatus = "awake" | "sleeping" | "detached" | "deleting";

/**
 * One machine in `$XDG_STATE_HOME/squeal/remote-machines.json`: what a
 * provider needs to reach it again without acquiring (`reattach`), so
 * `squeal remote sleep` and `prune` work with no daemon running.
 */
export interface MachineRecord {
  readonly provider: string;
  readonly id: string;
  readonly worktreeId: WorktreeId;
  readonly worktreeRoot: AbsolutePath;
  readonly repositoryKey: string;
  readonly destination: string;
  readonly sshArgs: readonly string[];
  readonly places: RemotePlaces;
  readonly capabilities: MachineCapabilities;
  readonly state?: unknown;
  /**
   * Review 0.1.658 N1: the filesystem scope the record was written in
   * (`presence.ts`, `machineScope`). The automatic prune trusts
   * `worktreeRoot` only in that scope. Absent: written before the field.
   */
  readonly scope?: string;
  readonly status: MachineStatus;
  readonly createdAt: EpochMs;
  readonly lastUsedAt: EpochMs;
  /**
   * Row 026-43: when the daemon's exit marked it `detached`, the start of
   * its time with no daemon. Absent: written before the field, or never
   * detached; a stale one on a record awake again is not read.
   */
  readonly detachedAt?: EpochMs;
  /**
   * Spec 026 D15.2 (row 026-45): which machines may stand in for this one
   * (`machineTemplate`). A record read from the file always has it; an
   * older record's comes from its `state` (`templateFromState`).
   */
  readonly template?: string;
  /** D15.2: the worktree that last held it; an older record's is its `worktreeId`. */
  readonly lastWorktreeId?: WorktreeId;
  /**
   * D15.2: the daemon holding a shareable machine, `null` when none does.
   * An older record `awake` or `sleeping` reads as leased to its worktree,
   * seen at `lastUsedAt`; else `null`.
   */
  readonly lease?: MachineLease | null;
  /**
   * Spec 026 D19.7 (row 026-50): the named pool a machine was acquired
   * for, or a slot record's pool (D19.2). Absent: the anonymous pool of a
   * legacy entry, as every record 0.1.670 wrote. A 0.1.670 rewrite keeps
   * it (D19.1).
   */
  readonly pool?: string;
  /** D19.2: a slot record's lease number in its pool, the lowest free at its claim; absent on a machine. */
  readonly slotIndex?: number;
}

/** Spec 026 D15.2: a worktree's daemon's hold on a shareable machine. */
export interface MachineLease {
  readonly worktreeId: WorktreeId;
  readonly worktreeRoot: AbsolutePath;
  /** The filesystem scope the holder wrote it in (`machineScope`); `""`: not known. */
  readonly scope: string;
  /** D15.4: when its daemon last rewrote it (the heartbeat). */
  readonly leaseSeenAt: EpochMs;
}

/**
 * Spec 026 D19.2: the provider kind of every slot record, of every pool
 * kind (`slot-lease.ts`). Never a machine: no lane has this provider.
 */
export const SLOT_PROVIDER = "slot";

/**
 * Spec 026 D15.1, spec 029 D1: a machine worktrees of one repository may
 * share in turn, as its provider's `sharing` says: `always`, or
 * `when-sleeps-on-idle` and this machine does. Any other (an unknown
 * provider, `ssh`, a `command` machine always on) stays one per worktree.
 */
export function shareable(record: Pick<MachineRecord, "provider" | "capabilities">): boolean {
  const sharing = providerOf(record.provider)?.sharing ?? "never";
  return (
    sharing === "always" || (sharing === "when-sleeps-on-idle" && record.capabilities.sleepOnIdle)
  );
}

/** Spec 026 D15.2, spec 029 D1: the template a lane's new machine is made from, as its provider keys it; `""` when none. */
export function machineTemplate(
  provider: string,
  config: Readonly<Record<string, unknown>>,
): string {
  return providerOf(provider)?.template(config) ?? "";
}

/** D15.2: an older record's template, from the provider's `state` it kept; `""` when not known. */
export function templateFromState(provider: string, state: unknown): string {
  return providerOf(provider)?.templateFromState?.(state) ?? "";
}

export interface RemoteMachineProvider {
  readonly kind: string;
  /**
   * Spec 026 D15.1, spec 029 D1: whether worktrees of one repository share a
   * machine in turn: `always`, `never`, or only a machine that sleeps on idle.
   */
  readonly sharing: "always" | "never" | "when-sleeps-on-idle";
  /** Spec 026 D15.2: the template key of a lane's `providerConfig`; `""` when none. */
  template(config: Readonly<Record<string, unknown>>): string;
  /** D15.2: the template key of a record written before `template` existed, from its `state`; `""` when not known. */
  templateFromState?(state: unknown): string;
  /** Spec 026 D14.1, D11.2: what a lane gets when it names no `start` or `diskCheck.onSlowDisk`. */
  readonly defaults: {
    readonly start: LaneStart;
    readonly onSlowDisk: "warn" | "refuse";
  };
  /**
   * Spec 026 D11, spec 029 D1: whether a disk refused as slow destroys a
   * machine that sleeps on idle and acquires a fresh one, once. False: it is
   * kept and refused (a fresh one would land on the same storage).
   */
  readonly replaceOnSlowDisk: boolean;
  /** Validates provider-specific config under 001 D11 loader rules; returns problem text or `null`. */
  validate(config: Readonly<Record<string, unknown>>): string | null;
  /** Acquires or reuses a machine for one worktree and brings it to an SSH-ready state. */
  acquire(
    request: MachineRequest,
    config: Readonly<Record<string, unknown>>,
  ): Promise<RemoteMachine>;
  /**
   * The machine `record` names, reached again without acquiring: for
   * `squeal remote sleep` and `prune`, which run without a daemon (D12).
   */
  reattach(
    record: MachineRecord,
    config: Readonly<Record<string, unknown>>,
    env?: NodeJS.ProcessEnv,
  ): RemoteMachine;
}

/**
 * The record of `machine`, acquired for `request`, at `now`: leased to
 * its worktree (D15.2), of `request.pool` when it names one (D19.7).
 * `template`: the lane's (`machineTemplate`); absent, the one
 * `machine.state` names.
 */
export function recordOf(
  machine: RemoteMachine,
  request: Pick<MachineRequest, "worktreeId" | "worktreeRoot" | "repositoryKey" | "pool">,
  now: EpochMs,
  template?: string,
): MachineRecord {
  const scope = machineScope();
  return {
    provider: machine.provider,
    id: machine.id,
    worktreeId: request.worktreeId,
    worktreeRoot: request.worktreeRoot,
    repositoryKey: request.repositoryKey,
    destination: machine.ssh.destination,
    sshArgs: machine.ssh.args ?? [],
    places: machine.places,
    capabilities: machine.capabilities,
    ...(machine.state === undefined ? {} : { state: machine.state }),
    scope,
    status: "awake",
    createdAt: now,
    lastUsedAt: now,
    template: template ?? templateFromState(machine.provider, machine.state),
    lastWorktreeId: request.worktreeId,
    lease: {
      worktreeId: request.worktreeId,
      worktreeRoot: request.worktreeRoot,
      scope,
      leaseSeenAt: now,
    },
    ...(request.pool === undefined ? {} : { pool: request.pool }),
  };
}
