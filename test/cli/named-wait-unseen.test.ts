import { lstatSync, mkdirSync, utimesSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, expect, it } from "vitest";
import { printNamed } from "../../src/cli/named-print.js";
import type { DaemonSync, SyncState } from "../../src/cli/status-sync.js";
import { namedText } from "../../src/cli/status-wait-lines.js";
import { namedCode, waitForNamed } from "../../src/cli/status-wait-paths.js";
import { blobHash } from "../../src/core/hash/blob.js";
import { recordRefinedApplied } from "../../src/core/scheduler/refined.js";
import type { RelativePath, RevisionNumber } from "../../src/core/types/common.js";
import { B, NOW, repoWith } from "./status-wait-fixture.js";

/*
 * Row 011-444 (#336): an edit to a named test file made while the daemon
 * starts, or before a serving daemon records it, was not observed before
 * the deadline, and the wait listed the revision's old pass under
 * `Current`. A named wait compares each named file on disk with the bytes
 * Squeal recorded (`file_hashes`) and never lists an edited one as current.
 */

const OLD = "it('passes', () => {});\n";
const NEW = "it('passes', () => { throw new Error('x'); });\n";

/**
 * B passed at revision 4 with `OLD` recorded; on disk `onDisk`. `startedAt`:
 * when the live daemon started, after revision 4 (starting) or before it.
 */
function repo(onDisk: string, startedAt: number) {
  const made = repoWith([], [B]);
  const { store } = made;
  const id = made.repo.mainId;
  const root = made.repo.main;
  const worktree = store.worktrees.get(id);
  if (worktree?.daemon == null) throw new Error("no daemon record");
  store.worktrees.upsert({ ...worktree, daemon: { ...worktree.daemon, startedAt } });
  recordRefinedApplied(store, id, 4);
  const at = join(root, B);
  mkdirSync(dirname(at), { recursive: true });
  writeFileSync(at, OLD);
  const stat = lstatSync(at);
  store.fileHashes.upsertMany(id, [
    {
      path: B as RelativePath,
      mtimeMs: stat.mtimeMs,
      ctimeMs: stat.ctimeMs,
      size: stat.size,
      inode: stat.ino,
      hash: blobHash(Buffer.from(OLD), "sha1"),
    },
  ]);
  // The edit after Squeal recorded the file: other bytes, a later stat.
  if (onDisk !== OLD) writeFileSync(at, onDisk);
  return root;
}

const PENDING = (): DaemonSync => ({
  current: (): SyncState => ({ state: "pending" }),
  stop: () => {},
});

const SYNCED = (): DaemonSync => ({
  current: (): SyncState => ({ state: "synced", revision: 4 as RevisionNumber, incarnation: null }),
  stop: () => {},
});

const wait = (root: string, sync: () => DaemonSync) =>
  waitForNamed(root as never, [B], {
    timeoutMs: 200,
    pollMs: 20,
    settleMs: 0,
    now: () => NOW,
    sync,
    ask: async () => [],
    promote: () => {},
  });

async function json(read: ReturnType<typeof wait>) {
  let out = "";
  const io = { stdout: (t: string) => (out += t), stderr: () => {}, env: {} };
  const code = await printNamed(read, { json: true }, io, () => NOW);
  return { code, selection: JSON.parse(out).selection };
}

async function text(root: string, sync: () => DaemonSync) {
  const got = await wait(root, sync);
  if (got.outcome === "unavailable") throw new Error("unavailable");
  return { got, text: namedText(got, NOW) };
}

describe("a named wait never lists a stored pass for a file edited since (row 011-444)", () => {
  it("while the daemon is starting: edited, not tested yet, exit 3, never Current", async () => {
    const root = repo(NEW, NOW - 60_000);
    const { got, text: out } = await text(root, PENDING);
    expect(got.outcome).toBe("timeout");
    expect(namedCode(got)).toBe(3);
    expect(out).not.toMatch(/Current/);
    expect(out).toContain(
      `Edited, not tested yet (1):\n  ${B}: edited since revision 4, not tested yet (Squeal is still starting); run the same command again`,
    );
    expect(out).toContain(
      `Named test files have no verdict: the deadline passed after ${(got.waitedMs / 1_000).toFixed(1)} s: 1 named file edited since revision 4, not tested yet (Squeal is still starting): ${B}`,
    );
    const { code, selection } = await json(wait(root, PENDING));
    expect(code).toBe(3);
    expect(selection.result).toBe("none");
    expect(selection.testFiles).toEqual([
      expect.objectContaining({
        path: B,
        state: "unseen-edit",
        since: 4,
        reason: "edited since revision 4, not tested yet (Squeal is still starting)",
      }),
    ]);
    expect(selection.testFiles[0].verdict).toBeUndefined();
  });

  it("while a serving daemon has not synced: the reason says so", async () => {
    const root = repo(NEW, 1);
    const { got, text: out } = await text(root, PENDING);
    expect(namedCode(got)).toBe(3);
    expect(out).not.toMatch(/Current/);
    expect(out).toContain("not tested yet (Squeal has not recorded the edit yet)");
    const { selection } = await json(wait(root, PENDING));
    expect(selection.testFiles[0].state).toBe("unseen-edit");
  });

  it("a synced read with the edit unseen decides nothing: no stored pass as the verdict", async () => {
    const root = repo(NEW, 1);
    const { got, text: out } = await text(root, SYNCED);
    expect(got.outcome).toBe("timeout");
    expect(namedCode(got)).toBe(3);
    expect(out).not.toMatch(/Current/);
  });

  it("an unedited file keeps its stored pass", async () => {
    const root = repo(OLD, 1);
    const { got, text: out } = await text(root, SYNCED);
    expect(got.outcome).toBe("settled");
    expect(namedCode(got)).toBe(0);
    expect(got.unseen).toBeUndefined();
    expect(out).toContain(
      "Named test files at revision 4: no known failures; 1 test file, each with a current result",
    );
  });

  it("a file touched with the same bytes is not an edit", async () => {
    const root = repo(OLD, 1);
    utimesSync(join(root, B), new Date(NOW), new Date(NOW));
    const { got } = await text(root, SYNCED);
    expect(got.outcome).toBe("settled");
    expect(namedCode(got)).toBe(0);
  });
});
