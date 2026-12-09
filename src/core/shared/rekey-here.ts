import { testFileId } from "../keys/reverse-index.js";
import type { ImportRecord } from "../store/imports.js";
import { decodeBundle, type ResultsBundle } from "../store/transfer-bundle.js";
import { keptExport } from "../store/transfer-kept.js";
import { rekeyingHere } from "../store/transfer-lists.js";
import type { Rekeying } from "../store/transfer-rekey.js";
import { importRekeys, rekeyedHere, rekeyListHash } from "../store/transfer-rekeys.js";
import type { AbsolutePath, RelativePath, WorktreeId } from "../types/common.js";
import type { ImportCounts } from "../types/daemon-writes.js";
import type { FileHash, TestFileRef } from "../types/keys.js";
import type { Policy } from "../types/policy.js";
import type { Store } from "../types/store.js";
import { importIdHere } from "./served.js";

/*
 * Spec 018 D11 and D14 as amended 2026-12-05 (row 018-79,
 * `research/import-shared-closure.md` option A): each worktree re-keys the
 * import of its start point for itself, over its own lists, and again when
 * one of them changes, from the export kept beside the import
 * (`transfer-kept.ts`). Another worktree's import of the same export spares
 * the fetch, never this worktree's re-key. This replaces row 018-70's
 * second import, which read the same shared lists again. An own import
 * whose kept export is gone (pruned past `KEPT_EXPORTS`) or not whole does
 * not serve: the reader fetches that export again (review 0.1.754 B2).
 */

/** The export blobs a re-key reads: each file's blob id at the export's commit. */
type Blobs = ReadonlyMap<RelativePath, FileHash> | null;

/** The import this worktree re-keys on a list change: its start point's. */
interface Current {
  readonly importId: string;
  readonly fileHash: string;
  readonly commit: string;
  readonly blobs: Blobs;
}

export interface RekeyHereOptions {
  readonly worktreeId: WorktreeId;
  readonly root: AbsolutePath;
  readonly store: Store;
  readonly policy: () => Policy;
  /** The list the worktree keys a file by (its daemon's key index); absent, the stored list (`storedClosure`). */
  readonly closure?: Rekeying["closure"];
  readonly log: (text: string) => void;
  /** Results were added or re-keyed: the daemon looks them up. */
  readonly imported: () => void;
  /** The held import's kept export went: the reader fetches its start point's export again, once. */
  readonly lost: () => void;
  /** The export commit's blobs, under the reader's stop. */
  readonly blobsAt: (commit: string) => Promise<Blobs>;
  /** Imports `bundle` under `importId`, re-keyed by `rekeying`, in the reader's slices. */
  readonly importInto: (
    bundle: ResultsBundle,
    fileHash: string,
    importId: string,
    rekeying: Rekeying,
  ) => Promise<ImportCounts>;
}

export class RekeyHere {
  #current: Current | null = null;
  /** Files whose list changed since their last re-key here, by `testFileId`. */
  readonly #changed = new Map<string, TestFileRef>();

  constructor(private readonly o: RekeyHereOptions) {}

  /** The re-key of this worktree over the export commit's `blobs`. */
  rekeying(blobs: Blobs): Rekeying {
    const { worktreeId, store } = this.o;
    return rekeyingHere(
      store,
      worktreeId,
      this.o.root,
      blobs,
      this.o.policy().inputs,
      this.o.closure,
    );
  }

  /** Takes note of changed lists; whether a re-key of them is due now (`pending`). */
  listsChanged(refs: readonly TestFileRef[]): boolean {
    for (const ref of refs) this.#changed.set(testFileId(ref), ref);
    return this.pending();
  }

  /** Whether a re-key waits: an import is held and a list changed since its last re-key (row 018-86). */
  pending(): boolean {
    return this.#current !== null && this.#changed.size > 0;
  }

  /** The start point moved: the import held for the last one is not re-keyed any more. */
  moved(): void {
    this.#current = null;
    this.#changed.clear();
  }

  /** The reader imported `bundle` for the start point under `importId`: it is the one re-keyed on a change. */
  took(importId: string, fileHash: string, commit: string, blobs: Blobs): void {
    this.#current = { importId, fileHash, commit, blobs };
  }

  /**
   * The nearest held export of the start point, `commit`, the store's
   * imports of it among `imports`: when this worktree re-keyed one of them
   * in its present environments, its files whose list moved since are
   * re-keyed; else, when its export is kept, it is imported from there for
   * this worktree. False: neither, so the reader fetches it; also when this
   * worktree's own import has no whole kept export (review 0.1.754 B2).
   */
  async fromHeld(commit: string, imports: readonly ImportRecord[]): Promise<boolean> {
    const { store, worktreeId } = this.o;
    const held = imports.filter((i) => i.header.commit === commit);
    const mine = new Set(
      rekeyedHere(
        store,
        worktreeId,
        held.map((i) => i.id),
      ),
    );
    // An import of the reader's own id in this worktree's environments, or `squeal import`'s.
    const own = held.find(
      (i) =>
        mine.has(i.id) &&
        (i.id === importIdHere(store, worktreeId, i.fileHash) || i.id === i.fileHash.slice(0, 16)),
    );
    if (own !== undefined && keptExport(store, own.fileHash) === null) {
      this.o.log(
        `CI results: the export at ${commit.slice(0, 8)} is not kept whole any more; fetching it again`,
      );
    } else if (own !== undefined) {
      this.took(own.id, own.fileHash, commit, await this.o.blobsAt(commit));
      for (const row of importRekeys(store, worktreeId, own.id)) {
        this.#changed.set(testFileId(row), { project: row.project, path: row.path });
      }
      return true;
    }
    for (const record of held) {
      if (record.fileHash === own?.fileHash) continue;
      const bytes = keptExport(store, record.fileHash);
      const bundle = bytes === null ? null : decodeBundle(bytes);
      if (bundle === null || typeof bundle === "string") continue;
      const blobs = await this.o.blobsAt(commit);
      const importId = importIdHere(store, worktreeId, record.fileHash);
      const counts = await this.o.importInto(
        bundle,
        record.fileHash,
        importId,
        this.rekeying(blobs),
      );
      this.took(importId, record.fileHash, commit, blobs);
      this.o.log(
        `CI results: re-keyed ${counts.rekeyed} of ${bundle.testFiles.length} files of the kept export at ${commit.slice(0, 8)} for this worktree; ${counts.results} results added`,
      );
      this.o.imported();
      return true;
    }
    return false;
  }

  /**
   * Re-keys, from the kept export, each changed file of the held import
   * whose list here is not the one its last re-key here compared. A file
   * with no list here yet waits for its first one, which is a change too.
   */
  async relisted(): Promise<void> {
    const current = this.#current;
    if (current === null || this.#changed.size === 0) return;
    const { store, worktreeId } = this.o;
    const changed = new Map(this.#changed);
    this.#changed.clear();
    const rekeying = this.rekeying(current.blobs);
    const compared = new Map(
      importRekeys(store, worktreeId, current.importId).map((r) => [testFileId(r), r.list]),
    );
    // A file keyed by no list yet (a dormant start) keeps its row until it has one.
    const due = new Set(
      [...changed].flatMap(([id, ref]) => {
        const list = compared.has(id) ? rekeying.closure(ref) : undefined;
        return list !== undefined && compared.get(id) !== rekeyListHash(list) ? [id] : [];
      }),
    );
    if (due.size === 0) return;
    const bytes = keptExport(store, current.fileHash);
    const bundle = bytes === null ? null : decodeBundle(bytes);
    if (bundle === null || typeof bundle === "string") {
      // Review 0.1.754 B2: no import is held to re-key until the export is fetched again.
      this.o.log(
        `CI results: the export at ${current.commit.slice(0, 8)} is not kept whole any more; fetching it again`,
      );
      this.moved();
      this.o.lost();
      return;
    }
    const testFiles = bundle.testFiles.filter((f) => due.has(testFileId(f)));
    const results = bundle.results.filter((r) =>
      due.has(testFileId({ project: r.project, path: r.testPath })),
    );
    const part = { ...bundle, testFiles, results, observedStartup: [] };
    const counts = await this.o.importInto(part, current.fileHash, current.importId, rekeying);
    this.o.log(
      `CI results: re-keyed ${counts.rekeyed} of ${testFiles.length} files whose list changed here, from the export at ${current.commit.slice(0, 8)}`,
    );
    if (counts.rekeyed > 0) this.o.imported();
  }
}
