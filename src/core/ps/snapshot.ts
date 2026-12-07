import type { EpochMs } from "../types/common.js";
import { readCheckouts } from "./checkouts.js";
import type { PsContainer } from "./containers.js";
import { discover, lockedAgain } from "./discover.js";
import { readHeldCommands, withPermits } from "./held-commands.js";
import { hostTotals, readPool } from "./host.js";
import { below, measure, takeSample } from "./measure.js";
import type {
  Attribution,
  DaemonWork,
  Discovery,
  Flag,
  FoundDaemon,
  HeldCommandModel,
  ProcessOwner,
  PsModel,
  PsPlaces,
} from "./model.js";
import { attribute } from "./processes.js";
import type { PsCheckout, PsSnapshot, PsUnknown } from "./shape.js";
import { shapeOf, type WindowRead } from "./snapshot-shape.js";
import type { ProcessRow, ProcessTable, PsSource } from "./source.js";
import { readWork } from "./work.js";

/*
 * Spec 014 D1, D4 (task 014-11): one `squeal ps` snapshot. The window opens
 * at the first sample, and every other read runs inside it (D4): discovery,
 * the stores, the marks and the host. The rest of the window is waited out,
 * and the second sample closes it. That second reading reads Squeal's
 * processes, `/proc/locks`, their stores and their marks again, so the flags
 * that confirm on two samples (D7) have both, and a lock either reading
 * shows is held (`lessons.md` P9): the phases, the socket owners and the
 * pool read both. The rules of the whole host read the first sample, which
 * holds every process. For the CPU it also reads every
 * process below Squeal's and each one born in the window (D4), which the
 * flags do not see. The CPU is over the monotonic window; the phases and
 * ages are against the epoch clock read at the first sample. Nothing here
 * writes, signals or connects.
 */

/** The CPU window (D4): about half the error of 1 s. */
export const SAMPLE_MS = 2_000;

export interface SnapshotOptions {
  readonly source: PsSource;
  readonly places: PsPlaces;
  /** D7: `flag` of `flags.ts`. */
  readonly flag: Flag;
  /** `--full`: each descendant, and the counts of the files that never get a flag (D1). */
  readonly full: boolean;
  /** `--repo`: the current repository's daemons, processes, flags and files only (D1). */
  readonly repo: boolean;
  readonly sampleMs: number;
  /** The epoch clock, read once at the first sample. */
  readonly now: () => EpochMs;
  /** Waits out the rest of the window. */
  readonly wait: (ms: number) => Promise<void>;
  /**
   * Spec 027 D7.3 (row 027-06): lists Squeal's managed containers
   * (`listManagedContainers`); absent, the snapshot lists none.
   */
  readonly containers?: () => Promise<readonly PsContainer[]>;
}

export async function takeSnapshot(options: SnapshotOptions): Promise<PsSnapshot> {
  // Inside the window: Docker answers while the sample waits; a failed list is empty.
  const listed = options.containers?.().catch(() => []);
  const read = await readWindow(options);
  const shape = shapeOf(read, options.flag(read.model), options);
  let checkouts: PsCheckout[] = [];
  let unknown = shape.unknown;
  try {
    checkouts = readCheckouts(options.places, options.repo);
  } catch (error) {
    // Spec 023 D6: a folder that cannot be read leaves the listing unknown, not the snapshot.
    const why = error instanceof Error ? error.message : String(error);
    unknown = [...unknown, { what: "checkouts", why: `not read: ${why}` }];
  }
  const flags = checkouts.reduce((n, c) => n + c.flags.length, 0);
  const storeProcesses = read.model.discovery.storeProcesses ?? [];
  const containers = listed === undefined ? {} : { containers: await listed };
  return {
    ...shape,
    checkouts,
    storeProcesses,
    ...containers,
    flags: shape.flags + flags,
    unknown,
  };
}

async function readWindow(o: SnapshotOptions): Promise<WindowRead> {
  const { source, places } = o;
  const first = takeSample(source);
  const now = o.now();
  const locks = source.locks();
  const found = discover(source, first.table, places, locks);
  const work = readWork(source, first.table, found.daemons);
  const attribution = attribute(source, first.table, ownersOf(found.daemons, work.work));
  // Spec 030 D6.1: the `squeal exec` and `squeal hold` commands that run now.
  const held = readHeldCommands(source, places, first.table, found.daemons, now);
  const bootTime = source.bootTime();
  await o.wait(Math.max(0, o.sampleMs - (performance.now() - first.atMs)));

  const own = measured(found, attribution, held.held);
  const pids = followed(own, work.work, attribution);
  // The CPU reads what lies below Squeal's processes, and what was born there (D4).
  const tree = below(first.table, own);
  const read = takeSample(
    source,
    [...new Set([...pids, ...tree])],
    tree.length > 0 ? first.table : undefined,
  );
  // The memory right after that read (`lessons.md` P4): the stores below take tens of ms.
  const costs = measure(source, first, read, own);
  // One read can miss a held lock, and a read right after it often misses the same one (`lessons.md` P9).
  const locksAgain = source.locks();
  const discovery = lockedAgain(source, found, [locks, locksAgain]);
  const readable = [locks, locksAgain].filter((l) => l !== null).length;
  const daemonPids = new Set(discovery.daemons.map((d) => d.row.pid));
  const pool = readPool(source, places, daemonPids, [locks, locksAgain], read.host.cpus);
  const second = { ...read, table: only(read.table, pids) };
  const live = discovery.daemons.filter(
    (d) => second.table.get(d.row.pid)?.startTicks === d.row.startTicks,
  );
  const again = readWork(source, second.table, live);
  const model: PsModel = {
    now,
    places,
    source,
    locksRead: readable === 2 ? "both" : readable === 1 ? "one" : "none",
    discovery,
    first: { sample: first, work: work.work, attribution },
    second: {
      sample: second,
      work: again.work,
      attribution: attribute(source, second.table, ownersOf(live, again.work)),
    },
    pool,
    heldCommands: withPermits(held.held, source, places, [locks, locksAgain]),
  };
  return {
    model,
    host: hostTotals(first.host, second.host),
    costs,
    bootTime,
    unknown: [
      ...discovery.unknown,
      ...work.unknown,
      ...held.unknown,
      ...again.unknown,
      ...blind(first.table, tree),
    ],
  };
}

/** D4 on a source without children's times (D10): a process that ends in the window adds none. */
function blind(table: ProcessTable, pids: readonly number[]): PsUnknown[] {
  if (!pids.some((pid) => table.get(pid)?.childTicks === null)) return [];
  const why =
    "a lower bound: the source reads no children's CPU on this platform (D10), so a process that ends in the window adds none";
  return [{ what: "squeal cpuPct", why }];
}

/**
 * The live daemons, each with the token and tiers of the work read as its
 * own, never a pid key alone (`reviews/wave-1.md` input 2): a starting
 * daemon's work has neither, since its row is a predecessor's.
 */
function ownersOf(
  daemons: readonly FoundDaemon[],
  work: ReadonlyMap<number, DaemonWork>,
): ProcessOwner[] {
  return daemons.map((d) => {
    const own = work.get(d.row.pid);
    return { pid: d.row.pid, token: own?.token ?? null, tiers: own?.tiers ?? [] };
  });
}

/**
 * The daemons, their test processes and those processes' descendants, and
 * the local held commands' processes (spec 030 D6.1): what the window
 * measures. A remote command's compute is the remote's; its local `ssh` is
 * not measured as the command's cost.
 */
function measured(
  discovery: Discovery,
  attribution: Attribution,
  held: readonly HeldCommandModel[],
): number[] {
  return [
    ...new Set([
      ...discovery.daemons.map((d) => d.row.pid),
      ...attribution.processes.flatMap((p) => [p.pid, ...p.descendants]),
      // Spec 021 D17: a daemon's runner hosts, local, or the ssh that reaches a remote one.
      ...(attribution.hosts ?? []).map((h) => h.pid),
      ...held.filter((h) => h.placement !== "remote").flatMap((h) => h.pids),
    ]),
  ];
}

/**
 * What the second sample reads: Squeal's processes, the marked ones nobody
 * owns, and the consumers' harnesses. No other process is in it, so a rule
 * of the whole host reads the first (`reviews/wave-2.md` B1).
 */
function followed(
  own: readonly number[],
  work: ReadonlyMap<number, DaemonWork>,
  attribution: Attribution,
): number[] {
  const pids = new Set(own);
  for (const u of attribution.unowned) pids.add(u.pid);
  for (const w of work.values())
    for (const c of w.consumers) if (c.harness !== null) pids.add(c.harness.pid);
  return [...pids].sort((a, b) => a - b);
}

/** The rows of `pids`: what the flags read at the second sample. */
function only(table: ProcessTable, pids: readonly number[]): ProcessTable {
  const kept = new Map<number, ProcessRow>();
  for (const pid of pids) {
    const row = table.get(pid);
    if (row !== undefined) kept.set(pid, row);
  }
  return kept;
}
