import { lstatSync, readFileSync, renameSync, writeFileSync } from "node:fs";

/*
 * FROZEN. NEVER UPDATE THIS FILE.
 *
 * Spec 026 D19.1 (row 026-50, review c67b5ab8 B1): the reader, the
 * whole-file writer and the machine pickers of `remote-machines.json` as
 * Squeal 0.1.670 shipped them (tag `squeal--v0.1.670`,
 * `src/core/runner-host/remote/{machines-store,lease,provider,presence}.ts`),
 * copied as they were, with only their imports inlined and their types
 * made local. A 0.1.670 daemon keeps running beside a newer one and shares
 * the file, so `registry-compat.test.ts` proves every record a newer
 * Squeal writes against this code, not against today's. When today's code
 * changes, this file stays: it is what is installed on users' machines.
 */

type Liveness = "alive" | "absent" | "unknown";

interface Lease {
  readonly worktreeId: string;
  readonly worktreeRoot: string;
  readonly scope: string;
  readonly leaseSeenAt: number;
}

/** A record as 0.1.670 types it; fields it does not know ride along unread. */
export interface Record670 {
  readonly provider: string;
  readonly id: string;
  readonly worktreeId: string;
  readonly worktreeRoot: string;
  readonly repositoryKey: string;
  readonly capabilities: { readonly sleepOnIdle: boolean };
  readonly state?: unknown;
  readonly scope?: string;
  readonly status: string;
  readonly lastUsedAt: number;
  readonly detachedAt?: number;
  readonly template?: string;
  readonly lastWorktreeId?: string;
  readonly lease?: Lease | null;
  readonly [field: string]: unknown;
}

export interface Clock670 {
  readonly now: number;
  readonly here: string;
  readonly daemonLive: (root: string) => Liveness;
}

const LEASE_TTL_MS = 10 * 60_000;
const HOUR_MS = 3_600_000;
const AGENT37_DEFAULTS = { region: "eu", type: "vm", template: "agent37-base" };

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

// machines-store.ts at 0.1.670.

/** `readMachinesAt` at 0.1.670: the records it keeps, with its defaults. */
export function readMachines670(path: string): Record670[] {
  let text: string;
  try {
    text = readFileSync(path, "utf8");
  } catch {
    return [];
  }
  try {
    const value: unknown = JSON.parse(text);
    if (isRecord(value) && value.v === 1 && Array.isArray(value.machines)) {
      return value.machines.filter(isMachineRecord).map(withDefaults);
    }
  } catch {
    // Below.
  }
  return [];
}

/** `write` at 0.1.670: `edit` of the records it read, the whole file replaced. */
export function write670(path: string, edit: (machines: Record670[]) => Record670[]): void {
  const machines = readMachines670(path);
  const temporary = `${path}.${process.pid}.tmp`;
  writeFileSync(temporary, `${JSON.stringify({ v: 1, machines: edit(machines) }, null, 2)}\n`, {
    mode: 0o600,
  });
  renameSync(temporary, path);
}

export function isMachineRecord(value: unknown): value is Record670 {
  return (
    isRecord(value) &&
    typeof value.provider === "string" &&
    typeof value.id === "string" &&
    typeof value.worktreeId === "string" &&
    typeof value.worktreeRoot === "string" &&
    typeof value.repositoryKey === "string" &&
    typeof value.destination === "string" &&
    Array.isArray(value.sshArgs) &&
    isRecord(value.places) &&
    isRecord(value.capabilities) &&
    typeof value.status === "string" &&
    typeof value.createdAt === "number" &&
    typeof value.lastUsedAt === "number"
  );
}

export function withDefaults(record: Record670): Record670 {
  const raw = record as unknown as Record<string, unknown>;
  const held = record.status === "awake" || record.status === "sleeping";
  return {
    ...record,
    template:
      typeof raw.template === "string"
        ? raw.template
        : templateFromState(record.provider, record.state),
    lastWorktreeId: typeof raw.lastWorktreeId === "string" ? raw.lastWorktreeId : record.worktreeId,
    lease:
      raw.lease !== undefined
        ? leaseOf(raw.lease)
        : held
          ? {
              worktreeId: record.worktreeId,
              worktreeRoot: record.worktreeRoot,
              scope: record.scope ?? "",
              leaseSeenAt: record.lastUsedAt,
            }
          : null,
  };
}

function leaseOf(value: unknown): Lease | null {
  return isRecord(value) &&
    typeof value.worktreeId === "string" &&
    typeof value.worktreeRoot === "string" &&
    typeof value.scope === "string" &&
    typeof value.leaseSeenAt === "number"
    ? (value as unknown as Lease)
    : null;
}

// provider.ts at 0.1.670.

export function shareable(record: Pick<Record670, "provider" | "capabilities">): boolean {
  return (
    record.provider === "agent37" ||
    (record.provider === "command" && record.capabilities.sleepOnIdle)
  );
}

function templateFromState(provider: string, state: unknown): string {
  if (provider !== "agent37" || !isRecord(state)) return "";
  return agent37Template(state);
}

function agent37Template(from: Readonly<Record<string, unknown>>): string {
  const { template } = from;
  if (typeof template === "string" && template !== AGENT37_DEFAULTS.template) return template;
  const region = typeof from.region === "string" ? from.region : AGENT37_DEFAULTS.region;
  const type = typeof from.type === "string" ? from.type : AGENT37_DEFAULTS.type;
  return `${region}/${type}`;
}

// presence.ts at 0.1.670.

function worktreePresence(path: string): "present" | "gone" | "unknown" {
  try {
    lstatSync(path);
    return "present";
  } catch (error) {
    const code = (error as NodeJS.ErrnoException).code;
    return code === "ENOENT" || code === "ENOTDIR" ? "gone" : "unknown";
  }
}

// lease.ts at 0.1.670.

export interface Group670 {
  readonly provider: string;
  readonly repositoryKey: string;
  readonly template: string;
}

export interface Claimant670 extends Group670 {
  readonly worktreeId: string;
  readonly worktreeRoot: string;
  readonly scope?: string;
}

function ownedBy(
  lease: Lease | null | undefined,
  owner: { readonly worktreeId: string; readonly scope: string },
): lease is Lease {
  return (
    lease != null &&
    lease.scope !== "" &&
    lease.worktreeId === owner.worktreeId &&
    lease.scope === owner.scope
  );
}

function leaseExpired(lease: Lease, clock: Clock670): boolean {
  if (lease.scope !== "" && lease.scope === clock.here) {
    const live = clock.daemonLive(lease.worktreeRoot);
    if (live === "absent") return true;
    if (live === "alive") return false;
  }
  return clock.now - lease.leaseSeenAt > LEASE_TTL_MS;
}

function heldBy(record: Record670, clock: Clock670): Lease | null {
  const lease = record.lease ?? null;
  return lease === null || leaseExpired(lease, clock) ? null : lease;
}

function lastActive(record: Record670): number {
  return Math.max(record.detachedAt ?? 0, record.lastUsedAt, record.lease?.leaseSeenAt ?? 0);
}

function unleasedSince(record: Record670): number {
  return record.lease == null && record.detachedAt !== undefined
    ? record.detachedAt
    : lastActive(record);
}

function inGroup(record: Record670, group: Group670): boolean {
  return (
    record.provider === group.provider &&
    record.repositoryKey === group.repositoryKey &&
    (record.template ?? "") === group.template
  );
}

export function pickForClaim(
  machines: readonly Record670[],
  claimant: Claimant670,
  clock: Clock670,
): Record670 | undefined {
  const group = machines.filter(
    (m) => shareable(m) && m.status !== "deleting" && inGroup(m, claimant),
  );
  const self = { worktreeId: claimant.worktreeId, scope: claimant.scope ?? clock.here };
  const own = group.find((m) => ownedBy(m.lease, self));
  if (own !== undefined) return own;
  const affinity = (m: Record670) => (m.lastWorktreeId === claimant.worktreeId ? 1 : 0);
  return group
    .filter((m) => heldBy(m, clock) === null)
    .sort((a, b) => affinity(b) - affinity(a) || lastActive(b) - lastActive(a))[0];
}

export function evictions(
  machines: readonly Record670[],
  group: Group670,
  cap: { readonly keep: number; readonly keepHours: number },
  clock: Clock670,
): { record: Record670; why: "keep" | "age"; idleMs: number; gone: boolean }[] {
  const of = (record: Record670, why: "keep" | "age") => ({
    record,
    why,
    idleMs: Math.max(0, clock.now - unleasedSince(record)),
    gone: record.scope === clock.here && worktreePresence(record.worktreeRoot) === "gone",
  });
  const free = machines.filter(
    (m) =>
      shareable(m) && m.status !== "deleting" && inGroup(m, group) && heldBy(m, clock) === null,
  );
  const aged =
    cap.keepHours > 0
      ? free.filter((m) => clock.now - unleasedSince(m) >= cap.keepHours * HOUR_MS)
      : [];
  const rest = free
    .filter((m) => !aged.includes(m))
    .map((m) => of(m, "keep"))
    .sort(
      (a, b) =>
        Number(b.gone) - Number(a.gone) || unleasedSince(a.record) - unleasedSince(b.record),
    );
  return [
    ...aged.map((m) => of(m, "age")),
    ...rest.slice(0, Math.max(0, rest.length - Math.max(0, cap.keep))),
  ];
}
