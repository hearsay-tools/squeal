import { createHash } from "node:crypto";
import { squealVersion } from "../daemon/version.js";
import { KEY_FORMAT_VERSION } from "../keys/key-format.js";
import { exportImports, sourceLabel } from "../store/imports.js";
import { decodeBundle, type ResultsBundle } from "../store/transfer-bundle.js";
import {
  ImportStopped,
  importRefusal,
  importSliced,
  otherKeyFormat,
} from "../store/transfer-import.js";
import { keepExport } from "../store/transfer-kept.js";
import type { Rekeying } from "../store/transfer-rekey.js";
import type { AbsolutePath, WorktreeId } from "../types/common.js";
import type { ImportCounts } from "../types/daemon-writes.js";
import type { TestFileRef } from "../types/keys.js";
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
import { gaveUpNote, LookAgain, type Timer, unrefTimer } from "./look-again.js";
import { refOf, remoteExports } from "./refs.js";
import { readSquealMismatch, writeSquealMismatch } from "./refused.js";
import { RekeyHere } from "./rekey-here.js";
import { importIdHere } from "./served.js";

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
 * reader lists again on a timer. Row 018-79 (`rekey-here.ts`): the export
 * is kept beside its import; a worktree re-keys a held import for itself
 * from it, and re-keys a file again when its list here changes.
 */

/** The kill timer of the listing (`transport.md` Q3: 0.45 to 0.6 s to GitHub). */
export const LIST_TIMEOUT_MS = 5_000;
/** The kill timer of the fetch of about 2 MB (1.3 to 2.5 s to GitHub). */
export const FETCH_TIMEOUT_MS = 10_000;

/**
 * Row 018-86 (D14 as amended 2026-12-07): a burst of list changes re-keys
 * once, this long after its last change, and no later than
 * `REKEY_MAX_WAIT_MS` after its first. Each re-key decodes the whole kept
 * export (about 100 MB of JSON for 24,332 results on Squawk).
 */
export const REKEY_COALESCE_MS = 500;
export const REKEY_MAX_WAIT_MS = 2_000;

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
  /** Row 018-70: the timer of each look again (`unrefTimer`); row 018-86: of each coalesced re-key too. */
  readonly timer?: Timer;
  /** Row 018-86: `REKEY_COALESCE_MS`. */
  readonly rekeyCoalesceMs?: number;
  /** Row 018-86: `REKEY_MAX_WAIT_MS`. */
  readonly rekeyMaxWaitMs?: number;
  /**
   * Row 018-79: the list this worktree keys a test file by, its daemon's
   * key index's (`ClosureIndex.closure`). Absent: the stored list with
   * this worktree's declared inputs and the shared observed entries.
   */
  readonly closure?: Rekeying["closure"];
}

export interface SharedReader {
  /** Looks again, in the background: at start and after each stored batch. */
  nudge(): void;
  /**
   * Row 018-79: these test files' lists changed here; a held import of
   * the start point re-keys them, in the background. Only takes note.
   * Row 018-86: a burst re-keys once, on a trailing timer.
   */
  listsChanged(testFiles: readonly TestFileRef[]): void;
  /**
   * Resolves once no pass runs or is asked for; a look again on its timer
   * is not waited for. A re-key waiting on its timer starts at once.
   */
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
  /** Whether a pass is asked for: a nudge; a changed list asks only for its re-key. */
  #wantPass = false;
  /** Review 0.1.754 B2: the held import's kept export went; the next pass fetches the start point's again. */
  #refetch = false;
  /** Row 018-79: this worktree's own re-key of the held import. */
  readonly #rekey: RekeyHere;
  /** Row 018-28: the remote's advertised default branch, or the `HEAD` at which asking found none. */
  #asked: Upstream | { readonly missedAt: string } | null = null;
  /** The reader's one stop: each step checks it, and each git call it starts is killed by it. */
  readonly #stop = new AbortController();
  /** Row 018-70: the looks again while the start point's own export is missing. */
  readonly #looks: LookAgain;
  /** D29.1: what the first pass waits for; `null` once waited. */
  #first: Promise<void> | null;
  /** Row 018-86: cancels the timer of the coalesced re-key; `null` when none waits. */
  #rekeyTimer: (() => void) | null = null;
  /** Row 018-86: when the burst the timer waits for began. */
  #rekeyFirstAt: number | null = null;

  constructor(private readonly o: SharedReaderOptions) {
    this.#looks = new LookAgain(o.timer ?? unrefTimer, () => this.nudge());
    this.#first = o.firstPassAfter ?? null;
    this.#rekey = new RekeyHere({
      worktreeId: o.worktreeId,
      root: o.root,
      store: o.store,
      policy: o.policy,
      ...(o.closure === undefined ? {} : { closure: o.closure }),
      log: o.log,
      imported: o.imported,
      lost: () => {
        this.#refetch = true;
        this.#wantPass = true;
        this.#again = true;
      },
      blobsAt: (commit) => this.#live((signal) => blobsAt(o.root, commit, signal)),
      importInto: (bundle, fileHash, importId, rekeying) =>
        this.#import(bundle, fileHash, importId, rekeying),
    });
  }

  nudge(): void {
    this.#wantPass = true;
    this.#cancelRekey();
    this.#kick();
  }

  listsChanged(testFiles: readonly TestFileRef[]): void {
    if (!this.#rekey.listsChanged(testFiles)) return;
    if (this.#stop.signal.aborted || this.o.policy().shared.ref === null) return;
    // A loop in flight re-keys right after its pass, or arms the timer as it ends.
    if (this.#running !== null) return;
    this.#scheduleRekey();
  }

  /**
   * Row 018-86: out of keying's call, a burst of changes re-keys together,
   * `REKEY_COALESCE_MS` after its last change, capped at `REKEY_MAX_WAIT_MS`
   * after its first, in place of a decode of the whole kept export per change.
   */
  #scheduleRekey(): void {
    const now = this.o.now();
    this.#rekeyFirstAt ??= now;
    const elapsed = Math.max(0, now - this.#rekeyFirstAt);
    const coalesceMs = Math.max(0, this.o.rekeyCoalesceMs ?? REKEY_COALESCE_MS);
    const maxWaitMs = Math.max(0, this.o.rekeyMaxWaitMs ?? REKEY_MAX_WAIT_MS);
    const delay = Math.min(coalesceMs, Math.max(0, maxWaitMs - elapsed));
    this.#rekeyTimer?.();
    this.#rekeyTimer = null;
    // Once: a timer that calls back at once (a test's), or after its cancel, does nothing more.
    let done = false;
    const cancel = (this.o.timer ?? unrefTimer)(delay, () => {
      if (done) return;
      done = true;
      this.#rekeyTimer = null;
      this.#rekeyFirstAt = null;
      this.#kick();
    });
    if (done) return;
    this.#rekeyTimer = () => {
      done = true;
      cancel();
    };
  }

  /** Row 018-86: no coalesced re-key waits any more. */
  #cancelRekey(): void {
    this.#rekeyTimer?.();
    this.#rekeyTimer = null;
    this.#rekeyFirstAt = null;
  }

  #kick(): void {
    if (this.#stop.signal.aborted || this.o.policy().shared.ref === null) return;
    if (this.#running !== null) {
      this.#again = true;
      return;
    }
    this.#running = this.#loop().finally(() => {
      this.#running = null;
      // Row 018-86: a change told after the loop's last re-key waits for the timer, not a loop at once.
      if (
        !this.#stop.signal.aborted &&
        this.o.policy().shared.ref !== null &&
        this.#rekey.pending()
      ) {
        this.#scheduleRekey();
      }
    });
  }

  async idle(): Promise<void> {
    while (true) {
      if (this.#rekeyTimer !== null) {
        this.#cancelRekey();
        this.#kick();
      }
      if (this.#running === null) return;
      await this.#running;
    }
  }

  close(): void {
    this.#stop.abort();
    this.#looks.stop();
    this.#cancelRekey();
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
      const pass = this.#wantPass;
      this.#wantPass = false;
      try {
        if (pass) await this.#pass();
        await this.#rekey.relisted();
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
    const refetch = this.#refetch;
    this.#refetch = false;
    if (key === this.#start && !again && !refetch) return;
    if (key !== this.#start) {
      this.#looks.stop();
      this.#rekey.moved();
    }
    this.#start = key;
    // Review 0.1.588 B1: a look again whose timer fired after the window lists nothing.
    const look = { prefix, start, key, again };
    if (again && this.#expired(look, upstream.remote)) return;
    await this.#fromCandidates(look, upstream);
  }

  /**
   * The exports of the start point's first-parent line, nearest first: the
   * nearest held one, re-keyed here (row 018-79), and every nearer one the
   * remote lists, or the held one too when it is not kept here.
   */
  async #fromCandidates(look: Look, upstream: Upstream): Promise<void> {
    const candidates = await this.#live((signal) => firstParents(this.o.root, look.start, signal));
    const imports = exportImports(this.o.store);
    const commits = new Set(imports.map((i) => i.header.commit));
    const nearestHeld = candidates.findIndex((c) => commits.has(c));
    const reach = nearestHeld === -1 ? candidates.length : nearestHeld;
    // D21: a refusal holds only while its export is nearer than every held
    // import on this line; a held import nearer to the start point, from
    // this worktree or another one sharing the store, is the one in use.
    const refused = readSquealMismatch(this.o.store, this.o.worktreeId);
    if (refused !== null && !candidates.slice(0, reach).includes(refused.commit)) {
      writeSquealMismatch(this.o.store, this.o.worktreeId, null);
    }
    // Row 018-79: the nearest held export, re-keyed here from the kept file; fetched when not kept.
    const held = nearestHeld === -1 ? null : (candidates[nearestHeld] as string);
    const taken = held !== null && (await this.#rekey.fromHeld(held, imports));
    const last = held === null || taken ? reach : nearestHeld + 1;
    // Row 018-70: a look again asks only for the start point's own export.
    const tried = candidates.slice(0, look.again ? Math.min(last, 1) : last);
    if (tried.length > 0) await this.#fromRemote(look, upstream, tried);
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
    // Row 018-79: kept beside the import, so a worktree re-keys it later without a fetch.
    const kept = keepExport(this.o.store, fileHash, bytes);
    if (kept !== null) this.o.log(`CI results: ${kept}`);
    const blobs = await this.#live((signal) => blobsAt(this.o.root, commit, signal));
    const { store, worktreeId } = this.o;
    const importId = importIdHere(store, worktreeId, fileHash);
    const counts = await this.#import(bundle, fileHash, importId, this.#rekey.rekeying(blobs));
    this.#rekey.took(importId, fileHash, commit, blobs);
    this.o.log(`CI results: imported ${counts.results} results from ${sourceLabel(bundle.header)}`);
    this.o.imported();
  }

  /** Imports `bundle` into the store under `importId`, re-keyed here where D11 proves it. */
  async #import(
    bundle: ResultsBundle,
    fileHash: string,
    importId: string,
    rekeying: Rekeying,
  ): Promise<ImportCounts> {
    const { store, worktreeId } = this.o;
    this.o.step?.(IMPORT_STEP, true);
    try {
      // D21: an export of this Squeal's key format ends a refusal for another.
      writeSquealMismatch(store, worktreeId, null);
      // Spec 021 D3 (row 021-20): in slices, each tried again on a busy store; the import's
      // record is written last, so one stopped between slices is fetched and imported again.
      return await importSliced(store, bundle, {
        importId,
        fileHash,
        now: this.o.now(),
        clock: this.o.now,
        rekeying,
        stopped: () => this.#stop.signal.aborted,
      });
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
