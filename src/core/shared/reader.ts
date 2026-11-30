import { createHash } from "node:crypto";
import { squealVersion } from "../daemon/version.js";
import { KEY_FORMAT_VERSION } from "../keys/key-format.js";
import { isRefined } from "../scheduler/refined.js";
import { listImports, sourceLabel } from "../store/imports.js";
import { decodeBundle, type ResultsBundle } from "../store/transfer-bundle.js";
import {
  ImportStopped,
  importRefusal,
  importSliced,
  otherKeyFormat,
} from "../store/transfer-import.js";
import type { Rekeying } from "../store/transfer-rekey.js";
import type { AbsolutePath, WorktreeId } from "../types/common.js";
import type { Policy } from "../types/policy.js";
import type { Store } from "../types/store.js";
import {
  advertisedUpstream,
  firstParents,
  onFirstParentLine,
  startPoint,
  type Upstream,
  upstreamOf,
} from "./choose.js";
import { fetchExport } from "./fetch.js";
import { failureOf, networkEnv } from "./git.js";
import { blobsAt, HEAD_TIMEOUT_MS, headOf } from "./local.js";
import {
  closuresStored,
  gaveUpNote,
  LookAgain,
  REFINED_POLL_MS,
  type Timer,
  unrefTimer,
} from "./look-again.js";
import { refOf, remoteExports } from "./refs.js";
import { readSquealMismatch, writeSquealMismatch } from "./refused.js";
import { importIdHere, triedHere } from "./served.js";

/*
 * Spec 018 D14: with `shared.ref` set, the daemon imports CI's export of the
 * worktree's nearest main commit, in the background, at start and when that
 * commit changes. One export per start point, no gap filling from older
 * ones (`transport.md` Q4). A miss or an error only means local runs; a
 * failed or slow fetch is one status note (D15). Network I/O only here.
 *
 * Row 018-20 R1: each nudge computes the start point again from local git,
 * since a `git fetch` moves it while `HEAD` stays; and one stop ends every
 * step, so no git starts after `close()`. Row 018-23: the stop kills every
 * git the reader starts, the `HEAD` read and the commit's listing too.
 * Row 018-28: a clone without `refs/remotes/origin/HEAD`, or whose one names
 * a branch the clone does not hold (R2), takes the default branch the remote
 * advertises, under the listing's kill timer. Row 018-34 (D21): an export
 * of another key format leaves one record for status (`refused.ts`), which
 * the next import clears, not a note per refused ref. Row 018-44: a held
 * export whose imports do not serve this worktree is imported again for it
 * (`served.ts`); one that serves it reaches no remote. Row 018-70
 * (`look-again.ts`): while the start point's own export is missing, the
 * reader lists again on a timer, and an import into a revision whose
 * closure lists are not stored yet is made again once they are.
 */

/** The kill timer of the listing (`transport.md` Q3: 0.45 to 0.6 s to GitHub). */
export const LIST_TIMEOUT_MS = 5_000;
/** The kill timer of the fetch of about 2 MB (1.3 to 2.5 s to GitHub). */
export const FETCH_TIMEOUT_MS = 10_000;

/** The step the socket names while the main thread imports (row 011-302). */
export const IMPORT_STEP = "importing CI results";

export interface SharedReaderOptions {
  readonly root: AbsolutePath;
  readonly worktreeId: WorktreeId;
  /** The repository's shared store. */
  readonly store: Store;
  readonly policy: () => Policy;
  readonly now: () => number;
  /** A status note: a failed or slow fetch, or an export refused for another reason than its key format (D21). */
  readonly note: (text: string) => void;
  readonly log: (text: string) => void;
  /** Results were added: the daemon looks them up (as `squeal import` tells it). */
  readonly imported: () => void;
  /** The main thread's import, for the socket to name meanwhile. */
  readonly step?: (operation: string, running: boolean) => void;
  /**
   * Spec 026 D29.1 (row 026-68): awaited before the first pass, so an
   * import keys into the environments a dormant listing records
   * (`Scheduler.dormantListingSettled`). Absent: the first pass starts at
   * once. The reader's stop ends the wait.
   */
  readonly firstPassAfter?: Promise<void>;
  readonly listTimeoutMs?: number;
  readonly fetchTimeoutMs?: number;
  /** The kill timer of `HEAD` read through git (`HEAD_TIMEOUT_MS`). */
  readonly headTimeoutMs?: number;
  /** Row 018-70: the timer of each look again (`unrefTimer`). */
  readonly timer?: Timer;
  /** Row 018-70: how often an import looks whether its revision is refined (`REFINED_POLL_MS`). */
  readonly refinedPollMs?: number;
}

export interface SharedReader {
  /** Looks again, in the background: at start and after each stored batch. */
  nudge(): void;
  /** Resolves once no pass runs or is asked for; a look again on its timer is not waited for. */
  idle(): Promise<void>;
  /** Kills every git in flight; no git, fetch or import starts after. */
  close(): void;
}

export function createSharedReader(options: SharedReaderOptions): SharedReader {
  return new Reader(options);
}

/** One pass's start point: `key` is `shared.ref` and the start point; `again`, a look again's pass. */
interface Look {
  readonly prefix: string;
  readonly start: string;
  readonly key: string;
  readonly again: boolean;
}

/** Thrown by a step of a pass once the reader is closed; the loop ends quietly. */
const STOPPED = Symbol("stopped");

class Reader implements SharedReader {
  /** The `shared.ref` and start point last handled: one export per start point. */
  #start: string | null = null;
  #running: Promise<void> | null = null;
  #again = false;
  /** Row 018-28: the remote's advertised default branch, or the `HEAD` at which asking found none. */
  #asked: Upstream | { readonly missedAt: string } | null = null;
  /** The reader's one stop: each step checks it, and each git call it starts is killed by it. */
  readonly #stop = new AbortController();
  /** Row 018-70: the looks again while the start point's own export is missing. */
  readonly #looks: LookAgain;
  /** D29.1: what the first pass waits for; `null` once waited. */
  #first: Promise<void> | null;

  constructor(private readonly o: SharedReaderOptions) {
    this.#looks = new LookAgain(o.timer ?? unrefTimer, () => this.nudge());
    this.#first = o.firstPassAfter ?? null;
  }

  nudge(): void {
    if (this.#stop.signal.aborted || this.o.policy().shared.ref === null) return;
    if (this.#running !== null) {
      this.#again = true;
      return;
    }
    this.#running = this.#loop().finally(() => {
      this.#running = null;
    });
  }

  async idle(): Promise<void> {
    while (this.#running !== null) await this.#running;
  }

  close(): void {
    this.#stop.abort();
    this.#looks.stop();
  }

  async #loop(): Promise<void> {
    if (this.#first !== null) {
      const first = this.#first;
      // A rejection is no reason to keep CI's results out: the pass runs as without a wait.
      await this.#live((signal) =>
        untilAborted(
          first.catch(() => {}),
          signal,
        ),
      ).catch(() => {});
      this.#first = null;
      if (this.#stop.signal.aborted) return;
    }
    do {
      this.#again = false;
      try {
        await this.#pass();
      } catch (error) {
        if (error === STOPPED) return;
        this.o.log(`CI results: ${error instanceof Error ? error.message : String(error)}`);
      }
    } while (this.#again && !this.#stop.signal.aborted);
  }

  /** One awaited step of a pass: none starts after the stop, and none goes on past it. */
  async #live<T>(work: (signal: AbortSignal) => Promise<T>): Promise<T> {
    const { signal } = this.#stop;
    if (signal.aborted) throw STOPPED;
    const value = await work(signal);
    if (signal.aborted) throw STOPPED;
    return value;
  }

  async #pass(): Promise<void> {
    const prefix = this.o.policy().shared.ref;
    const { root } = this.o;
    if (prefix === null) return;
    const timeoutMs = this.o.headTimeoutMs ?? HEAD_TIMEOUT_MS;
    const head = await this.#live((signal) => headOf(root, { timeoutMs, signal }));
    if (head === null) return;
    const upstream =
      (await this.#live((signal) => upstreamOf(root, signal))) ?? (await this.#advertised(head));
    if (upstream === null) {
      if (this.#start !== "no upstream") {
        this.#start = "no upstream";
        this.o.note(
          "CI results: shared.ref is set, but no remote names its default branch; run `git remote set-head origin --auto`",
        );
      }
      return;
    }
    // The start point, not HEAD, decides: `git fetch` moves it while HEAD stays.
    const start = await this.#live((signal) => startPoint(root, head, upstream, signal));
    if (start === null) return;
    const key = `${prefix} ${start}`;
    const again = this.#looks.takeDue(key);
    if (key === this.#start && !again) return;
    if (key !== this.#start) this.#looks.stop();
    this.#start = key;
    // Review 0.1.588 B1: a look again whose timer fired after the window lists nothing.
    if (again && this.#expired({ prefix, start, key, again }, upstream.remote)) return;

    const candidates = await this.#live((signal) => firstParents(root, start, signal));
    const imports = listImports(this.o.store);
    const held = new Set(imports.map((i) => i.header.commit));
    const nearestHeld = candidates.findIndex((c) => held.has(c));
    const reach = nearestHeld === -1 ? candidates.length : nearestHeld;
    // D21: a refusal holds only while its export is nearer than every held
    // import on this line; a held import nearer to the start point, from
    // this worktree or another one sharing the store, is the one in use.
    const refused = readSquealMismatch(this.o.store, this.o.worktreeId);
    if (refused !== null && !candidates.slice(0, reach).includes(refused.commit)) {
      writeSquealMismatch(this.o.store, this.o.worktreeId, null);
    }
    // Row 018-44: the nearest held export too, when its imports do not serve this worktree.
    const last = triedHere(this.o.store, this.o.worktreeId, imports, candidates, nearestHeld);
    // Row 018-70: a look again asks only for the start point's own export.
    const tried = candidates.slice(0, again ? Math.min(last, 1) : last);
    if (tried.length > 0) await this.#fromRemote({ prefix, start, key, again }, upstream, tried);
  }

  /** Lists the remote, then takes the nearest export of `tried` it lists. */
  async #fromRemote(look: Look, upstream: Upstream, tried: readonly string[]): Promise<void> {
    const { root } = this.o;
    const { prefix, start } = look;
    const env = await this.#live((signal) => networkEnv(root, signal));
    // Review 0.1.588 B1: the local steps take time too; the window decides again at the listing.
    if (look.again && this.#expired(look, upstream.remote)) return;
    const listMs = this.o.listTimeoutMs ?? LIST_TIMEOUT_MS;
    const listed = await this.#live((signal) =>
      remoteExports(root, upstream.remote, prefix, { timeoutMs: listMs, env, signal }),
    );
    if ("timedOut" in listed) {
      if (!look.again) {
        this.o.note(
          `CI results: could not list ${prefix} on ${upstream.remote} (${failureOf(listed, listMs)}); tests run here as before`,
        );
      }
      this.#missed(look, upstream.remote);
      return;
    }
    // Row 018-70: an older export may stand in until the start point's own one is listed.
    if (!listed.has(start)) this.#missed(look, upstream.remote);
    for (const commit of tried) {
      const oid = listed.get(commit);
      if (oid === undefined) continue;
      const ref = refOf(prefix, commit);
      const onLine = await this.#live((signal) =>
        onFirstParentLine(root, upstream.branch, commit, signal),
      );
      if (!onLine) {
        this.o.note(
          `CI results: refused ${ref}: its commit is not on ${upstream.branch}'s first-parent line`,
        );
        continue;
      }
      await this.#take(upstream.remote, ref, commit, oid, env);
      return;
    }
  }

  /** Review 0.1.588 B1: whether the look's window ended before now; its one note then. */
  #expired(look: Look, remote: string): boolean {
    if (!this.#looks.expired(look.key, this.o.now())) return false;
    const { forSeconds } = this.o.policy().shared.lookAgain;
    this.o.note(gaveUpNote(refOf(look.prefix, look.start), remote, forSeconds));
    return true;
  }

  /** Row 018-70: the start point's own export was not listed; one note when the window ends. */
  #missed(look: Look, remote: string): void {
    const { lookAgain } = this.o.policy().shared;
    if (this.#looks.missed(look.key, this.o.now(), !look.again, lookAgain) === "gave up") {
      this.o.note(gaveUpNote(refOf(look.prefix, look.start), remote, lookAgain.forSeconds));
    }
  }

  /**
   * Row 018-28: the default branch the remote advertises, when no local
   * `refs/remotes/<remote>/HEAD` names one. Found once for the reader's
   * life; a miss is asked again only once `HEAD` moved, so a batch reaches
   * no remote for it.
   */
  async #advertised(head: string): Promise<Upstream | null> {
    const asked = this.#asked;
    if (asked !== null && "remote" in asked) return asked;
    if (asked !== null && asked.missedAt === head) return null;
    const { root } = this.o;
    const env = await this.#live((signal) => networkEnv(root, signal));
    const timeoutMs = this.o.listTimeoutMs ?? LIST_TIMEOUT_MS;
    const found = await this.#live((signal) =>
      advertisedUpstream(root, { timeoutMs, env, signal }),
    );
    this.#asked = found ?? { missedAt: head };
    return found;
  }

  /** Fetches, checks and imports the export of `commit`. */
  async #take(
    remote: string,
    ref: string,
    commit: string,
    oid: string,
    env: Readonly<Record<string, string>>,
  ): Promise<void> {
    const timeoutMs = this.o.fetchTimeoutMs ?? FETCH_TIMEOUT_MS;
    const bytes = await this.#live((signal) =>
      fetchExport(this.o.root, remote, ref, oid, { timeoutMs, env, signal }),
    );
    if (!Buffer.isBuffer(bytes)) {
      const what = bytes.timedOut ? "took too long and was stopped" : `failed (${bytes.failed})`;
      this.o.note(`CI results: fetching ${ref} from ${remote} ${what}; tests run here as before`);
      return;
    }
    const bundle = decodeBundle(bytes);
    if (typeof bundle === "string" || bundle.header.commit !== commit) {
      const why =
        typeof bundle === "string"
          ? bundle
          : `its header names commit ${bundle.header.commit ?? "none"}`;
      this.o.note(`CI results: refused ${ref}: ${why}`);
      return;
    }
    const refusal = importRefusal(bundle);
    if (refusal !== null) {
      this.#refused(ref, commit, bundle, refusal);
      return;
    }
    const fileHash = createHash("sha256").update(bytes).digest("hex");
    const blobs = await this.#live((signal) => blobsAt(this.o.root, commit, signal));
    const { store, worktreeId } = this.o;
    const revision = store.revisions.latest(worktreeId)?.number ?? 0;
    const refined = isRefined(store, worktreeId, revision);
    const added = await this.#import(bundle, fileHash, blobs);
    this.o.log(`CI results: imported ${added} results from ${sourceLabel(bundle.header)}`);
    this.o.imported();
    if (refined) return;
    // Row 018-70 (`look-again.ts`, option 2): the revision that moved the start point had not
    // stored its closure lists, so a file whose closure gained a path kept CI's key. Once they
    // are stored, the same export is imported again and re-keys over them.
    const pollMs = this.o.refinedPollMs ?? REFINED_POLL_MS;
    await this.#live((signal) => closuresStored(store, worktreeId, revision, { pollMs, signal }));
    const more = await this.#import(bundle, fileHash, blobs);
    this.o.log(
      `CI results: imported ${more} more results from ${sourceLabel(bundle.header)} over revision ${revision}'s closure lists`,
    );
    if (more > 0) this.o.imported();
  }

  /** Imports `bundle` into the store, re-keyed here where D11 proves it: the results added. */
  async #import(
    bundle: ResultsBundle,
    fileHash: string,
    blobs: Rekeying["blobs"],
  ): Promise<number> {
    const { store, worktreeId } = this.o;
    this.o.step?.(IMPORT_STEP, true);
    try {
      // D21: an export of this Squeal's key format ends a refusal for another.
      writeSquealMismatch(store, worktreeId, null);
      // Spec 021 D3 (row 021-20): in slices, each tried again on a busy store; the import's
      // record is written last, so one stopped between slices is fetched and imported again.
      const counts = await importSliced(store, bundle, {
        importId: importIdHere(store, worktreeId, fileHash),
        fileHash,
        now: this.o.now(),
        clock: this.o.now,
        rekeying: { worktreeId, blobs },
        stopped: () => this.#stop.signal.aborted,
      });
      return counts.results;
    } catch (error) {
      // A busy store: the next nudge tries this start point again.
      this.#start = null;
      if (error instanceof ImportStopped) throw STOPPED;
      throw error;
    } finally {
      this.o.step?.(IMPORT_STEP, false);
    }
  }

  /**
   * Spec 018 D21 (row 018-34): an export of another key format is one record
   * of both Squeal releases, which status names in plain words, in place of a
   * note per refused ref; the log keeps the formats. A busy store: the next
   * nudge tries this start point again, as an import does.
   */
  #refused(ref: string, commit: string, bundle: ResultsBundle, refusal: string): void {
    const ci = otherKeyFormat(bundle);
    if (ci === null) {
      this.o.note(`CI results: refused ${ref}: ${refusal}`);
      return;
    }
    this.o.log(`CI results: refused ${ref}: ${refusal}`);
    const here = { version: squealVersion(), keyFormat: KEY_FORMAT_VERSION };
    try {
      writeSquealMismatch(this.o.store, this.o.worktreeId, { ci, here, commit, at: this.o.now() });
    } catch (error) {
      this.#start = null;
      throw error;
    }
  }
}

/** `wait`, or sooner once `signal` aborts. */
function untilAborted(wait: Promise<void>, signal: AbortSignal): Promise<void> {
  if (signal.aborted) return Promise.resolve();
  return new Promise((resolve) => {
    const done = (): void => {
      signal.removeEventListener("abort", done);
      resolve();
    };
    signal.addEventListener("abort", done, { once: true });
    void wait.then(done);
  });
}
