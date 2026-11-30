import { lstatSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { printNamed } from "../../src/cli/named-print.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { namedCode, waitForNamed } from "../../src/cli/status-wait-paths.js";
import { blobHash } from "../../src/core/hash/blob.js";
import { CLOSURE_METHOD } from "../../src/core/keys/closure.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import type { RelativePath, RevisionNumber } from "../../src/core/types/common.js";
import { armMarkers } from "./closure-trust.js";
import { A, B, NOW, ref, repoWith } from "./status-wait-fixture.js";

/*
 * Review 0.1.678 B1 (row 011-444, #336): a named source path edited since
 * Squeal recorded it leaves its readers' stored passes not current. The edit
 * and its readers carry into the selection JSON; the readers never read as
 * current passes, in text or JSON; a selected file the edit cannot be tied
 * to by any recorded reader is not asserted current either; exit 3. Files
 * that do not read the edited source keep their results.
 */

const SOURCE = "src/source.ts";
const OLD = "export const value = 1;\n";
const NEW = "export const value = 999;\n";
const STARTING = "Squeal is still starting";
const UNSYNCED = "Squeal has not recorded the edit yet";

/**
 * A and B passed at revision 4; `SOURCE` recorded with `OLD`, on disk
 * `onDisk`. With `readers`, B's stored closure holds `SOURCE`. `startedAt`:
 * when the live daemon started, after revision 4 (starting) or before it.
 */
function repo(onDisk: string, startedAt: number, readers = true) {
  const made = repoWith([], [A, B]);
  const { store } = made;
  const id = made.repo.mainId;
  const root = made.repo.main;
  const worktree = store.worktrees.get(id);
  if (worktree?.daemon == null) throw new Error("no daemon record");
  store.worktrees.upsert({ ...worktree, daemon: { ...worktree.daemon, startedAt } });
  recordRefinedApplied(store, id, 4);
  armMarkers(store);
  store.transaction(() => {
    for (const path of [A, B]) {
      const paths = path === B && readers ? [B, SOURCE] : [path];
      store.testFiles.put({
        testFile: ref(path),
        closure: {
          testFile: ref(path),
          paths: paths.sort() as never,
          complete: false,
          method: CLOSURE_METHOD,
        },
        updatedAt: NOW,
        updatedBy: id,
      });
    }
  });
  for (const path of [A, B, SOURCE]) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), path === SOURCE ? OLD : "it('passes', () => {});\n");
  }
  const stat = lstatSync(join(root, SOURCE));
  store.fileHashes.upsertMany(id, [
    {
      path: SOURCE as RelativePath,
      mtimeMs: stat.mtimeMs,
      ctimeMs: stat.ctimeMs,
      size: stat.size,
      inode: stat.ino,
      hash: blobHash(Buffer.from(OLD), "sha1"),
    },
  ]);
  // The edit after Squeal recorded the source: other bytes, a later stat.
  if (onDisk !== OLD) writeFileSync(join(root, SOURCE), onDisk);
  return root;
}

const PENDING = (): DaemonSync => ({
  current: (): SyncState => ({ state: "pending" }),
  stop: () => {},
});

/** A daemon whose pass is stored at revision 4, naming B as `SOURCE`'s one reader. */
const SYNCED = (): DaemonSync => ({
  current: (): SyncState => ({
    state: "synced",
    revision: 4 as RevisionNumber,
    incarnation: null,
    readers: new Map([[SOURCE as RelativePath, [ref(B)]]]),
  }),
  stop: () => {},
});

const wait = (root: string, paths: readonly string[], sync: () => DaemonSync) =>
  waitForNamed(root as never, paths, {
    timeoutMs: 100,
    pollMs: 20,
    settleMs: 0,
    now: () => NOW,
    sync,
    ask: async () => [],
    promote: () => {},
  });

async function both(root: string, paths: readonly string[], sync: () => DaemonSync) {
  const got = await wait(root, paths, sync);
  if (got.outcome === "unavailable") throw new Error("unavailable");
  let out = "";
  const io = { stdout: (t: string) => (out += t), stderr: () => {}, env: {} };
  const code = await printNamed(wait(root, paths, sync), { json: true }, io, () => NOW);
  return { got, text: namedText(got, NOW), code, selection: JSON.parse(out).selection };
}

/** `selection.testFiles`' entry of `path`. */
const entry = (selection: { testFiles: { path: string }[] }, path: string) =>
  selection.testFiles.find((f) => f.path === path);

describe("an unseen source edit leaves its readers not current (review 0.1.678 B1)", () => {
  for (const [label, startedAt, why] of [
    ["while the daemon is starting", NOW - 60_000, STARTING],
    ["while a serving daemon has not synced", 1, UNSYNCED],
  ] as const) {
    it(`${label}: the source and its reader in text and JSON, never Current, exit 3`, async () => {
      const root = repo(NEW, startedAt);
      const { got, text, code, selection } = await both(root, [SOURCE], PENDING);
      expect(namedCode(got)).toBe(3);
      expect(code).toBe(3);
      expect(text).not.toMatch(/Current/);
      expect(text).toContain(
        `Edited, not tested yet (1):\n` +
          `  ${SOURCE}: edited since revision 4, not tested yet (${why}); run the same command again\n` +
          `    read by 1 test file, whose result from before the edit is not current: ${B}\n`,
      );
      expect(selection.result).toBe("none");
      expect(selection.unseen).toEqual([
        {
          path: SOURCE,
          since: 4,
          why: startedAt === 1 ? "not synced" : "starting",
          reason: `edited since revision 4, not tested yet (${why})`,
          readers: [B],
        },
      ]);
      expect(entry(selection, B)).toEqual(
        expect.objectContaining({
          state: "unseen-edit",
          since: 4,
          edited: [SOURCE],
          reason: `reads ${SOURCE}, edited since revision 4, not tested yet (${why})`,
        }),
      );
      expect(entry(selection, B)).not.toHaveProperty("verdict");
      expect(JSON.stringify(selection)).not.toMatch(/"state": ?"current"/);
    });
  }

  it("an unedited source keeps its reader's stored pass (control)", async () => {
    const root = repo(OLD, 1);
    const { got, text, code, selection } = await both(root, [SOURCE], SYNCED);
    expect(got.outcome).toBe("settled");
    expect(code).toBe(0);
    expect(text).not.toMatch(/Edited/);
    expect(selection).not.toHaveProperty("unseen");
    expect(entry(selection, B)).toEqual(
      expect.objectContaining({ state: "current", verdict: "pass" }),
    );
  });

  it("a mixed selection: the named test file that does not read the source stays current", async () => {
    const root = repo(NEW, NOW - 60_000);
    const { text, code, selection } = await both(root, [A, SOURCE], PENDING);
    expect(code).toBe(3);
    expect(text).toContain(`Current (1):\n  1 pass: ${A}`);
    expect(text).toContain(
      `    read by 1 test file, whose result from before the edit is not current: ${B}`,
    );
    expect(entry(selection, A)).toEqual(
      expect.objectContaining({ state: "current", verdict: "pass" }),
    );
    expect(entry(selection, A)).not.toHaveProperty("edited");
    expect(entry(selection, B)).toEqual(
      expect.objectContaining({ state: "unseen-edit", edited: [SOURCE] }),
    );
  });

  it("no recorded reader: no selected file is asserted current, and none reads as edited itself", async () => {
    const root = repo(NEW, NOW - 60_000, false);
    const { text, code, selection } = await both(root, [A, SOURCE], PENDING);
    expect(code).toBe(3);
    expect(text).not.toMatch(/Current/);
    expect(text).toContain(
      `    no recorded test file reads it, so the selected test file may: its result from before the edit is not current: ${A}`,
    );
    expect(selection.unseen).toEqual([
      expect.objectContaining({ path: SOURCE, readers: [A], uncertain: true }),
    ]);
    expect(entry(selection, A)).toEqual(
      expect.objectContaining({
        state: "unseen-edit",
        edited: [SOURCE],
        reason: `may read ${SOURCE}, edited since revision 4, not tested yet (${STARTING})`,
      }),
    );
  });
});
