import { AsyncLocalStorage } from "node:async_hooks";
import { existsSync } from "node:fs";
import type { DatabaseSync } from "node:sqlite";
import { fileURLToPath } from "node:url";
import type { OpenCodeStoreOptions } from "../code/store/open.js";
import type { Statement } from "../daemon/write-batch.js";
import { SendingConnection, type WriteSender } from "../delivery/sending-connection.js";
import type { Connection } from "../store/connection.js";
import type { AbsolutePath, WorktreeId } from "../types/common.js";
import { batchSeq } from "./guard.js";
import type { OwnedJob, OwnerTiming, Settled } from "./owner.js";
import { storeProcessSocketPath } from "./paths.js";
import type { WriteKind } from "./queue.js";
import { noFallback, type RelayCounts, reportLine, snapshotOf } from "./relay-counts.js";
import type { HandedLease, RelayAnswer } from "./relay-thread.js";
import { type RelayScript, RelayWorker } from "./relay-worker.js";
import type { StoreProcessLaunch } from "./spawn.js";

/*
 * Spec 021 D22.3 and D22.4 (row 021-36, rebuilt 2026-11-19 on one rule):
 * a daemon's code-store writes go to the clone's store process. Each
 * connection the daemon opens is a `SendingConnection` (D15's client) that
 * hands each transaction's statements to this relay as one batch and goes
 * on: the daemon's main thread never waits for a write. The relay's thread
 * (`relay-thread.ts`, `BatchOwner`) owns each batch until it is written
 * exactly once. A caller that reads what it wrote awaits its own earlier
 * batches (`sent()`); a batch that failed is thrown by its connection's
 * next transaction or `sent()`, and its connection's batches sent before
 * that are not written. With no relay script, the daemon writes with a
 * plain `Connection`, as before this row.
 */

export interface CodeRelayOptions {
  readonly commonDir: AbsolutePath;
  readonly worktreeId: WorktreeId;
  /** The code store's schema this Squeal writes (`CODE_SCHEMA_VERSION`). */
  readonly storeSchema: number;
  /** How to start the store process; `null`: use one only when it serves. */
  readonly launch: StoreProcessLaunch | null;
  /** The relay thread's script and its Node options; default `relayScript()`. `null`: no relay. */
  readonly thread?: { readonly script: string; readonly execArgv?: readonly string[] } | null;
  readonly env?: NodeJS.ProcessEnv;
  /** D22.6: the daemon's log, where a line a minute says how its batches went. */
  readonly log?: (line: string) => void;
  /** How often that line is written, when a batch was written since the last. Default a minute. */
  readonly reportMs?: number;
  /** Tests shorten the thread's bounds. */
  readonly timing?: Partial<OwnerTiming>;
}

interface KindNow {
  readonly kind: WriteKind;
  readonly splittable: boolean;
}

/** What a batch is for the store process's queue, set by the code that writes it (`withWriteKind`). */
const kinds = new AsyncLocalStorage<KindNow>();

/**
 * Runs `fn`, its awaited continuations included, with its batches queued
 * as `kind`; `splittable` ones may be written in slices, so their
 * statements must be ones that may run twice. Unset: `record`.
 */
export function withWriteKind<T>(kind: WriteKind, fn: () => T, splittable = false): T {
  return kinds.run({ kind, splittable }, fn);
}

/** The relay thread's script beside this module; `null` from the TypeScript sources. */
export function relayScript(
  module: URL = new URL(import.meta.url),
): { readonly script: string; readonly execArgv?: readonly string[] } | null {
  for (const name of ["./relay-thread.js", "./store-relay.mjs"]) {
    const script = fileURLToPath(new URL(name, module));
    if (existsSync(script)) return { script };
  }
  return null;
}

/** SQLite's busy error, as `isBusy` reads it, so callers treat it as a busy store. */
function locked(message: string): Error {
  return Object.assign(new Error(`database is locked: ${message}`), {
    code: "ERR_SQLITE_ERROR",
    errcode: 5,
  });
}

/** D22.6: how often the daemon logs its code-store batches. */
const REPORT_MS = 60_000;
/**
 * How long a daemon's stop waits for its batches still owned by the
 * thread; past it they are left to the store process that holds them, or
 * not written, as at a crash. No caller is left to retry them.
 */
const CLOSE_MS = 5_000;
/** A batch handed over, and how its caller hears of its end. */
interface Posted {
  readonly epoch: number;
  readonly epochNow: () => number;
  resolve(): void;
  reject(error: Error): void;
}

/** A thread being replaced (`collect`): the batches posted meanwhile wait for its successor. */
interface Replacing {
  readonly waiting: OwnedJob[];
  readonly done: Promise<void>;
  end(): void;
}

export class CodeRelay {
  readonly counts: RelayCounts = {
    sent: 0,
    direct: 0,
    superseded: 0,
    failed: 0,
    fallback: noFallback(),
  };
  /** The counts at the last line logged. */
  #reported = snapshotOf(this.counts);
  #reporter: NodeJS.Timeout | null = null;
  readonly #options: CodeRelayOptions;
  readonly #script: RelayScript | null;
  /** The thread now; `null` with no relay script. */
  #thread: RelayWorker | null = null;
  readonly #start = Date.now();
  #counter = 0;
  #connections = 0;
  readonly #posted = new Map<number, Posted>();
  /** Review of 0.1.571 B4: the current thread ended unasked (also before `close`, as at a failed start). */
  #dead = false;
  #closed = false;
  /** Spec 025 D17: the idle release asked for a new thread, once no batch is in flight. */
  #replaceWanted = false;
  #replacing: Replacing | null = null;
  /** What the replaced thread's heap held, for the line logged once its successor runs. */
  #heapAtHandover: number | null = null;

  constructor(options: CodeRelayOptions) {
    this.#options = options;
    if (options.log !== undefined) {
      this.#reporter = setInterval(() => this.#report(), options.reportMs ?? REPORT_MS);
      this.#reporter.unref();
    }
    this.#script = options.thread === undefined ? relayScript() : options.thread;
    if (this.#script !== null) this.#thread = this.#started(this.#script, undefined);
  }

  /**
   * Options for `openCodeStore`: its connection sends its writes through
   * this relay. With no relay thread (no script beside this module), none:
   * the store is written as before this row, with a plain `Connection`.
   */
  codeStoreOptions(): Pick<OpenCodeStoreOptions, "connection"> {
    return this.#thread === null ? {} : { connection: (db) => this.connection(db) };
  }

  /** A connection over `db` whose writes go through this relay. */
  connection(db: DatabaseSync): Connection {
    const conn = ++this.#connections;
    let epoch = 0;
    const sender: WriteSender = {
      leased: true,
      send: async () => "not-taken",
      release: async () => {},
      post: (batch) => this.#post(batch, conn, epoch, () => epoch),
      surfaced: () => {
        epoch++;
      },
    };
    return new SendingConnection(db, sender);
  }

  /**
   * Spec 025 D17 (row 025-54, review 0.1.788 B1): the daemon's idle
   * release. The thread's V8 heap, 150 to 180 MiB after a start's batches
   * (research `idle-daemon-ram.md` 1), goes with the thread: once no batch
   * is in flight, a new thread takes its place, its lease handed over, and
   * the old one ends. No `gc` is taken anywhere, so `--expose-gc` is never
   * on while the project's threads run (row 011-69). With a batch in
   * flight, its write connection is shrunk once that batch settled (D19,
   * B2), and the thread is replaced once none is left. A relay closing,
   * ended or with no thread: nothing.
   */
  collect(): void {
    const thread = this.#thread;
    if (thread === null || this.#closed || this.#dead || this.#replacing !== null) return;
    if (this.#posted.size === 0) {
      void this.#replace(thread);
      return;
    }
    this.#replaceWanted = true;
    thread.post({ shrink: true });
  }

  /** Batches handed over and not settled yet. */
  get unsettled(): number {
    return this.#posted.size;
  }

  /**
   * Ends the thread once it settled what it holds, within `CLOSE_MS`; its
   * lease at the store process ends with it. A replacement under way ends
   * first, so the lease is released by the thread that holds it.
   */
  async close(leaving = false): Promise<void> {
    if (this.#closed) return;
    this.#closed = true;
    if (this.#reporter !== null) clearInterval(this.#reporter);
    if (this.#replacing !== null) await Promise.race([this.#replacing.done, cap(CLOSE_MS)]);
    const thread = this.#thread;
    // An ended thread is not waited for (review of 0.1.571 B4); its port closes all the same.
    if (thread !== null) await thread.close(leaving, CLOSE_MS);
    this.#abandon("the daemon stopped before this code-store batch was written");
    this.#report();
  }

  /** A thread from `script`; with `lease`, the one its predecessor handed over. */
  #started(script: RelayScript, lease: HandedLease | undefined): RelayWorker {
    const options = this.#options;
    const thread = new RelayWorker(
      script,
      {
        commonDir: options.commonDir,
        worktreeId: options.worktreeId,
        storeSchema: options.storeSchema,
        socketPath: storeProcessSocketPath(options.commonDir, "code", options.env),
        launch: options.launch,
        env: { ...(options.env ?? process.env) },
        ...(options.timing === undefined ? {} : { timing: options.timing }),
        ...(lease === undefined ? {} : { lease }),
      },
      (answer, from) => this.#answer(answer, from),
    );
    void thread.exit.then(() => {
      // A replaced thread ends once it handed over: it owed no batch.
      if (this.#thread !== thread) return;
      this.#dead = true;
      this.#abandon("the daemon's code-store relay ended");
      this.#replacing?.end();
    });
    return thread;
  }

  /**
   * Spec 025 D17: `old`, with no batch in flight, hands its lease over and
   * ends; batches posted meanwhile wait and go to the new thread in order.
   */
  async #replace(old: RelayWorker): Promise<void> {
    this.#replaceWanted = false;
    let end = () => {};
    const done = new Promise<void>((resolve) => {
      end = resolve;
    });
    const replacing: Replacing = {
      waiting: [],
      done,
      end: () => {
        if (this.#replacing === replacing) this.#replacing = null;
        end();
      },
    };
    this.#replacing = replacing;
    // Its answer, `handedOver`, is owed from here.
    old.hold(true);
    // Only for the log line: a thread slow to answer is replaced without it.
    this.#heapAtHandover = await old.heapInUse(1_000);
    old.post({ handover: true });
  }

  /** The old thread handed its lease over: its successor starts and takes the waiting batches. */
  #handedOver(lease: HandedLease, from: RelayWorker): void {
    const replacing = this.#replacing;
    from.hold(false);
    // The old thread's exit cannot come before this answer: it ends only once dismissed.
    from.dismiss();
    if (replacing === null || this.#thread !== from || this.#script === null) return;
    const next = this.#started(this.#script, lease);
    this.#thread = next;
    for (const job of replacing.waiting.splice(0)) next.post({ job });
    next.hold(this.#posted.size > 0);
    replacing.end();
    const heap = this.#heapAtHandover;
    this.#options.log?.(
      "the code-store relay thread was replaced at the idle release" +
        (heap === null ? "" : `; its ${mib(heap)} MiB of heap in use went with it`),
    );
  }

  /** D22.6: the line of the batches since the last (`reportLine`), when there were any. */
  #report(): void {
    const line = reportLine(this.counts, this.#reported);
    this.#reported = snapshotOf(this.counts);
    if (line !== null) this.#options.log?.(line);
  }

  /** Hands `batch` to the thread; resolves once it is written, rejects when it never will be. */
  #post(
    batch: readonly Statement[],
    conn: number,
    epoch: number,
    epochNow: () => number,
  ): Promise<void> {
    const thread = this.#thread;
    if (thread === null || this.#closed || this.#dead) {
      this.counts.failed++;
      return Promise.reject(new Error("squeal: the daemon's code-store relay is closed"));
    }
    const { kind, splittable } = kinds.getStore() ?? { kind: "record", splittable: false };
    const n = ++this.#counter;
    const job: OwnedJob = {
      n,
      seq: batchSeq(this.#start, n),
      kind,
      splittable,
      statements: batch,
      conn,
      epoch,
    };
    return new Promise<void>((resolve, reject) => {
      this.#posted.set(n, { epoch, epochNow, resolve, reject });
      const replacing = this.#replacing;
      if (replacing !== null) {
        replacing.waiting.push(job);
        return;
      }
      thread.hold(true);
      thread.post({ job });
    });
  }

  #answer(answer: RelayAnswer, from: RelayWorker): void {
    if ("log" in answer) {
      this.#options.log?.(answer.log);
      return;
    }
    if ("handedOver" in answer) {
      this.#handedOver(answer.handedOver, from);
      return;
    }
    const posted = this.#posted.get(answer.n);
    this.#posted.delete(answer.n);
    if (this.#posted.size === 0) {
      from.hold(false);
      const thread = this.#thread;
      if (this.#replaceWanted && thread !== null && !this.#closed && !this.#dead) {
        void this.#replace(thread);
      }
    }
    this.#count(answer.settled);
    if (posted === undefined) return;
    const { settled } = answer;
    if (!("failed" in settled)) posted.resolve();
    // Its caller saw a failure since it was sent: this one follows from it, and is not told again.
    else if (posted.epochNow() > posted.epoch) posted.resolve();
    else posted.reject(failureOf(settled));
  }

  #count(settled: Settled): void {
    if ("failed" in settled) this.counts.failed++;
    else if (settled.by === "store") {
      this.counts.sent++;
      if (settled.marked) this.counts.superseded++;
    } else {
      this.counts.direct++;
      this.counts.fallback[settled.why]++;
    }
  }

  /** Every batch not settled is told it was not written. */
  #abandon(why: string): void {
    for (const [n, posted] of this.#posted) {
      this.#posted.delete(n);
      this.counts.failed++;
      posted.reject(new Error(`squeal: ${why}`));
    }
  }
}

function failureOf(settled: { readonly failed: string; readonly busy: boolean }): Error {
  return settled.busy
    ? locked(`a code-store batch could not be written: ${settled.failed}`)
    : new Error(`squeal: a code-store batch failed: ${settled.failed}`);
}

const cap = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms).unref());
const mib = (bytes: number) => Math.round(bytes / 2 ** 20);
