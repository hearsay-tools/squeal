import { describe, expect, it } from "vitest";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { waitForNamed } from "../../src/cli/status-wait-paths.js";
import { KeptSelected } from "../../src/cli/wait/kept-selected.js";
import { readTransaction } from "../../src/core/store/store.js";
import { ensureWriteMarkers } from "../../src/core/store/write-markers.js";
import type { RevisionNumber } from "../../src/core/types/common.js";
import type { Store } from "../../src/core/types/store.js";
import { readSelected } from "../../src/core/verdict/reads.js";
import { seedStore } from "../status/helpers.js";
import { A, B, finish, NOW, ref, repoWith } from "./status-wait-fixture.js";

/*
 * Row 025-48 (option C): a named wait's selected files' states and key rows
 * are kept while the worktree's states marker stands, and read again on any
 * move, an untrusted marker or another selection. Each reading equals the
 * one `readSelected` makes from the store as it is.
 */

const FILES = [ref(A), ref(B)];

/** A second connection to the repository's store, as the CLI's own read opens it, counting its state reads. */
function reader(repo: ReturnType<typeof repoWith>["repo"]) {
  const store = seedStore(repo);
  const lists: string[] = [];
  let before: (() => void) | null = null;
  const list = store.knownStates.list.bind(store.knownStates);
  store.knownStates.list = (worktreeId, files) => {
    lists.push(files === undefined ? "whole" : `files:${files.length}`);
    before?.();
    before = null;
    return list(worktreeId, files);
  };
  const keys = store.testFileKeys.list.bind(store.testFileKeys);
  store.testFileKeys.list = (worktreeId, files) => {
    lists.push(files === undefined ? "keys whole" : `keys:${files.length}`);
    return keys(worktreeId, files);
  };
  return {
    store,
    lists,
    /** Runs `write` after the next read's marker read, just before its states read. */
    beforeStates: (write: () => void) => {
      before = write;
    },
  };
}

function readBoth(store: Store, id: string, kept: KeptSelected, files = FILES) {
  return readTransaction(store, () => ({
    kept: kept.read(store, id as never, files, false),
    fresh: readSelected(store, id as never, files, false),
  }));
}

describe("a named wait keeps its selected rows while the states marker stands (row 025-48)", () => {
  it("a second read under an unchanged marker reads no states, and equals a fresh read", () => {
    const { repo, store } = repoWith([A], [B]);
    ensureWriteMarkers(store);
    const r = reader(repo);
    const kept = new KeptSelected();

    const first = readTransaction(r.store, () => kept.read(r.store, repo.mainId, FILES, false));
    expect(r.lists).toEqual(["files:2", "keys:2"]);
    r.lists.length = 0;
    const second = readTransaction(r.store, () => kept.read(r.store, repo.mainId, FILES, false));
    expect(r.lists, "nothing was written: no state or key row read").toEqual([]);
    expect(second).toEqual(first);
  });

  it("a state write between two reads reaches the next reading", () => {
    const { repo, store } = repoWith([A], [B]);
    ensureWriteMarkers(store);
    const r = reader(repo);
    const kept = new KeptSelected();
    const before = readBoth(r.store, repo.mainId, kept);
    expect(before.kept).toMatchObject(before.fresh);

    finish(store, repo.mainId, A);
    const after = readBoth(r.store, repo.mainId, kept);

    expect(after.kept).toMatchObject(after.fresh);
    expect(after.kept.files[0]?.checks).not.toEqual(before.kept.files[0]?.checks);
  });

  it("a write between the marker read and the states read reaches the read after", () => {
    const { repo, store } = repoWith([A], [B]);
    ensureWriteMarkers(store);
    const r = reader(repo);
    const kept = new KeptSelected();
    const start = readBoth(r.store, repo.mainId, kept);
    // Moves the marker, so the next read reads again; its write lands inside that read.
    finish(store, repo.mainId, B);
    r.beforeStates(() => finish(store, repo.mainId, A));

    const during = readBoth(r.store, repo.mainId, kept);
    expect(during.kept, "the read's own transaction does not see it").toMatchObject(during.fresh);
    expect(during.kept.files[0]?.checks).toEqual(start.kept.files[0]?.checks);

    const after = readBoth(r.store, repo.mainId, kept);
    expect(after.kept, "the next read does").toMatchObject(after.fresh);
    expect(after.kept.files[0]?.checks).not.toEqual(start.kept.files[0]?.checks);
  });

  it("reads again for another selection, and every time without a trusted marker", () => {
    const { repo, store } = repoWith([A], [B]);
    ensureWriteMarkers(store);
    const r = reader(repo);
    const kept = new KeptSelected();
    readBoth(r.store, repo.mainId, kept);
    r.lists.length = 0;
    const one = [ref(A)];
    readTransaction(r.store, () => kept.read(r.store, repo.mainId, one, false));
    expect(r.lists, "another selection").toEqual(["files:1", "keys:1"]);

    const plain = repoWith([A], [B]);
    const untrusted = reader(plain.repo);
    const each = new KeptSelected();
    for (let n = 0; n < 2; n++) {
      readTransaction(untrusted.store, () =>
        each.read(untrusted.store, plain.repo.mainId, FILES, false),
      );
    }
    expect(untrusted.lists, "no triggers: read in full each time").toEqual([
      "files:2",
      "keys:2",
      "files:2",
      "keys:2",
    ]);
  });

  it("a pending named wait's verdict sees a state written while it waits, the marker armed", async () => {
    const { repo, store } = repoWith([A], [B]);
    ensureWriteMarkers(store);
    const synced = (): DaemonSync => ({
      current: (): SyncState => ({
        state: "synced",
        revision: 4 as RevisionNumber,
        incarnation: null,
      }),
      stop: () => {},
    });
    let promoted = 0;

    const got = await waitForNamed(repo.main, [A, B], {
      timeoutMs: 5_000,
      pollMs: 5,
      settleMs: 0,
      now: () => NOW,
      sync: synced,
      // At the first decided read, inside its transaction: A's run ends, a state write.
      promote: () => {
        promoted++;
        finish(store, repo.mainId, A);
      },
      ask: async () => [],
    });

    if (got.outcome === "unavailable") throw new Error("unavailable");
    expect(promoted).toBe(1);
    expect(got.outcome, "the next read saw the write, not the kept rows").toBe("settled");
    expect(got.verdict.byClass.pending).toBe(0);
  });
});
