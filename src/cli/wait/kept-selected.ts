import { testFileId } from "../../core/keys/reverse-index.js";
import { type WorktreeStates, worktreeStatesOf } from "../../core/state/file-class.js";
import { readHeaderOf } from "../../core/state/header.js";
import { statesMark } from "../../core/store/write-markers.js";
import type { WorktreeId } from "../../core/types/common.js";
import type { TestFileRef } from "../../core/types/keys.js";
import type { Store } from "../../core/types/store.js";
import type { TestFileKeyRecord } from "../../core/types/store-records.js";
import type { Reading } from "../../core/types/verdict.js";
import { readingOf } from "../../core/verdict/reads.js";

/*
 * Row 025-48 (findings `research/status-wait-cpu.md`, option C): a named
 * wait's poll read the selected files' known states and key rows every
 * read (`readSelected`), about 12,000 states a second for a source path
 * that selects 1,500 test files. It now keeps the last ones it read with
 * the worktree's states marker they were read at (`statesMark`), as the
 * edit wait keeps every state (`every-state.ts`), and reads them again when
 * the marker moved, when it cannot be trusted, or when the selection is
 * not the one kept.
 *
 * The marker proves every write the kept rows depend on: the database's
 * triggers move it on every insert, update and delete of the worktree's
 * `known_states` and `test_file_keys` rows, whoever writes. The states'
 * check identities come from `checks`, whose identity columns are never
 * updated or deleted. The marker is read first, in the read's transaction,
 * so a write after it moves the marker the next read compares.
 *
 * The header and the reading are made every read, from the kept rows, as
 * `readSelected` makes them.
 */

interface Kept {
  readonly mark: string;
  /** The selected files' ids, in order, the rows were read for. */
  readonly files: string;
  readonly states: WorktreeStates;
  readonly keys: readonly TestFileKeyRecord[];
}

/** A named wait's selected rows, kept across its polls while the states marker stands. */
export class KeptSelected {
  private kept: Kept | undefined;

  /** `readSelected(store, worktreeId, files, fixed)`, from the rows kept when they still hold. */
  read(
    store: Store,
    worktreeId: WorktreeId,
    files: readonly TestFileRef[],
    fixed: boolean,
  ): Reading {
    const mark = statesMark(store, worktreeId);
    const ids = files.map(testFileId).join("\n");
    const kept =
      mark !== null && this.kept?.mark === mark && this.kept.files === ids ? this.kept : undefined;
    const states = kept?.states ?? worktreeStatesOf(store.knownStates.list(worktreeId, files));
    const keys = kept?.keys ?? store.testFileKeys.list(worktreeId, files);
    const header = readHeaderOf(store, worktreeId, states, keys);
    this.kept = mark === null ? undefined : { mark, files: ids, states, keys };
    return readingOf(store, worktreeId, { states, keys, header }, files, fixed);
  }
}
