import { rmSync } from "node:fs";
import { testFileId } from "../../keys/reverse-index.js";
import type { CheckKey, TestFileRef } from "../../types/keys.js";
import type { CoveredFile } from "./types.js";

/** Row 015-130: how many recorded runs the writer remembers, the oldest forgotten first. */
export const RECORDED_RUNS_LIMIT = 256;

/**
 * Row 015-130: the key the scheduler stored each test file of a recent run
 * under, as it told the writer once the run's record committed
 * (`CoverageWriter.runRecorded`), by run and `testFileId`; `null`, it
 * stored none. A payload may come before or after its run's record, so the
 * last `RECORDED_RUNS_LIMIT` runs are kept, in the order told.
 */
export class RecordedRuns {
  readonly #runs = new Map<string, ReadonlyMap<string, CheckKey | null>>();
  readonly #limit: number;

  constructor(limit = RECORDED_RUNS_LIMIT) {
    this.#limit = limit;
  }

  /** Remembers run `runId`'s stored keys, forgetting the oldest run beyond the limit. */
  record(runId: string, storedKeys: ReadonlyMap<string, CheckKey | null>): void {
    this.#runs.delete(runId);
    this.#runs.set(runId, storedKeys);
    for (const oldest of this.#runs.keys()) {
      if (this.#runs.size <= this.#limit) break;
      this.#runs.delete(oldest);
    }
  }

  /** The key `testFile`'s results of run `runId` were stored under; `undefined` when not told. */
  storedKey(runId: string, testFile: TestFileRef): CheckKey | null | undefined {
    return this.#runs.get(runId)?.get(testFileId(testFile));
  }

  /** How many runs are remembered. */
  get size(): number {
    return this.#runs.size;
  }
}

/** Deletes a payload and its children's directory (spec 020 D12), if any. */
export function removePayload(file: CoveredFile | undefined): void {
  if (file === undefined) return;
  rmSync(file.payload, { recursive: true, force: true });
  if (file.children !== undefined) rmSync(file.children.dir, { recursive: true, force: true });
}
