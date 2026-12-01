import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { handOver, holds, readOwner } from "../../../src/core/runner-host/remote/tree-owner.js";

/*
 * Spec 026 row 026-96 (remote-tree-owner.md): `owner.json` holds both the
 * worktree id and a random mark written once per hand-over. Another owner's
 * attach writes a taking record before sweeping and the final record after,
 * so the last owner's hold ends before the sweep begins and an interrupted
 * hand-over sweeps again.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-tree-owner-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const A = "aaaa0000aaaa0000";
const B = "bbbb1111bbbb1111";
const MARK_HEX = /^[0-9a-f]{16}$/;

let n = 0;
function makeTree() {
  const state = join(scratch, `t${++n}`);
  const root = join(state, "root");
  mkdirSync(root, { recursive: true });
  return { state, root, ownerPath: join(state, "owner.json") };
}

describe("tree-owner hold and hand-over (row 026-96)", () => {
  it("writes a taking record before sweeping and the final record with the same mark after", async () => {
    const t = makeTree();
    const a = await handOver(t.root, { worktreeId: A }, new Set(["src/a.ts"]), () => false);
    expect(a.switched).toBe(false);
    expect(a.deleted).toBe(0);
    expect(a.hold.worktreeId).toBe(A);
    expect(a.hold.mark).toMatch(MARK_HEX);
    expect(holds(t.root, a.hold)).toBe(true);

    // Put a run directory so `empty(runs/)` calls `live` during B's sweep.
    mkdirSync(join(t.state, "runs/999999999-ended"), { recursive: true });
    let sawHoldDuringSweep: boolean | null = null;
    let sawOwnerDuringSweep: string | null | undefined;
    let sawRawDuringSweep: Record<string, unknown> | null = null;

    const b = await handOver(t.root, { worktreeId: B }, new Set(["src/a.ts"]), () => {
      sawHoldDuringSweep = holds(t.root, a.hold);
      sawOwnerDuringSweep = readOwner(t.ownerPath);
      sawRawDuringSweep = JSON.parse(readFileSync(t.ownerPath, "utf8")) as Record<string, unknown>;
      return false;
    });

    expect(sawHoldDuringSweep).toBe(false);
    expect(sawOwnerDuringSweep).toBeNull();
    expect(sawRawDuringSweep).toEqual({ worktreeId: "", taking: B, mark: b.hold.mark });
    expect(b.switched).toBe(true);
    expect(b.hold.worktreeId).toBe(B);
    expect(b.hold.mark).toMatch(MARK_HEX);
    expect(b.hold.mark).not.toBe(a.hold.mark);
    expect(holds(t.root, b.hold)).toBe(true);
    expect(holds(t.root, a.hold)).toBe(false);
    expect(JSON.parse(readFileSync(t.ownerPath, "utf8"))).toEqual({
      worktreeId: B,
      mark: b.hold.mark,
    });
  });

  it("sweeps again when a taking record was left behind, even for the same claimant", async () => {
    const t = makeTree();
    writeFileSync(
      t.ownerPath,
      `${JSON.stringify({ worktreeId: "", taking: B, mark: "0123456789abcdef" })}\n`,
    );
    mkdirSync(join(t.root, "src"), { recursive: true });
    writeFileSync(join(t.root, "src/leftover.ts"), "stale\n");
    writeFileSync(join(t.root, "src/keep.ts"), "keep\n");

    expect(readOwner(t.ownerPath)).toBeNull();
    const b = await handOver(t.root, { worktreeId: B }, new Set(["src/keep.ts"]), () => false);
    expect(b.switched).toBe(true);
    expect(b.deleted).toBe(1);
    expect(existsSync(join(t.root, "src/leftover.ts"))).toBe(false);
    expect(existsSync(join(t.root, "src/keep.ts"))).toBe(true);
    expect(b.hold.worktreeId).toBe(B);
    expect(b.hold.mark).toMatch(MARK_HEX);
    expect(holds(t.root, b.hold)).toBe(true);
  });

  it("marks an older owner record that lacks a mark without removing anything", async () => {
    const t = makeTree();
    writeFileSync(t.ownerPath, `${JSON.stringify({ worktreeId: A })}\n`);
    mkdirSync(join(t.root, "test"), { recursive: true });
    writeFileSync(join(t.root, "test/stray.test.ts"), "keep\n");

    const a = await handOver(t.root, { worktreeId: A }, new Set(), () => false);
    expect(a.switched).toBe(false);
    expect(a.deleted).toBe(0);
    expect(existsSync(join(t.root, "test/stray.test.ts"))).toBe(true);
    expect(a.hold.worktreeId).toBe(A);
    expect(a.hold.mark).toMatch(MARK_HEX);
    expect(holds(t.root, a.hold)).toBe(true);
    expect(JSON.parse(readFileSync(t.ownerPath, "utf8"))).toEqual({
      worktreeId: A,
      mark: a.hold.mark,
    });
  });

  it("returns the existing mark for the same owner without rewriting or sweeping", async () => {
    const t = makeTree();
    const first = await handOver(t.root, { worktreeId: A }, new Set(), () => false);
    const second = await handOver(t.root, { worktreeId: A }, new Set(), () => false);
    expect(second.switched).toBe(false);
    expect(second.deleted).toBe(0);
    expect(second.hold).toEqual(first.hold);
    expect(holds(t.root, first.hold)).toBe(true);
    expect(holds(t.root, second.hold)).toBe(true);
  });

  it("invalidates the first A's hold after A -> B -> A", async () => {
    const t = makeTree();
    const a1 = await handOver(t.root, { worktreeId: A }, new Set(), () => false);
    const b = await handOver(t.root, { worktreeId: B }, new Set(), () => false);
    const a2 = await handOver(t.root, { worktreeId: A }, new Set(), () => false);

    expect(a2.switched).toBe(true);
    expect(a2.hold.mark).not.toBe(a1.hold.mark);
    expect(holds(t.root, a1.hold)).toBe(false);
    expect(holds(t.root, b.hold)).toBe(false);
    expect(holds(t.root, a2.hold)).toBe(true);
  });

  it("answers false from holds when owner.json is missing or unreadable", () => {
    const t = makeTree();
    const hold = { worktreeId: A, mark: "0123456789abcdef" };
    expect(holds(t.root, hold)).toBe(false);
    writeFileSync(t.ownerPath, "{not json");
    expect(holds(t.root, hold)).toBe(false);
    // An empty directory at owner.json is unreadable as a file.
    rmSync(t.ownerPath);
    mkdirSync(join(dirname(t.root), "owner.json"));
    expect(holds(t.root, hold)).toBe(false);
  });
  /*
   * Review 0.1.721: attaches of one tree take turns (`owner.lock`). Without
   * the turn, two hosts of one worktree that attached at once each wrote a
   * mark of its own, and the host whose mark lost was refused.
   */
  it("gives two attaches of one worktree at once the same hold: a new tree, an older release's record, another owner's tree", async () => {
    const both = (root: string) =>
      Promise.all([
        handOver(root, { worktreeId: A }, new Set(["src/a.ts"]), () => false),
        handOver(root, { worktreeId: A }, new Set(["src/a.ts"]), () => false),
      ]);
    const fresh = makeTree();
    const older = makeTree();
    writeFileSync(older.ownerPath, `${JSON.stringify({ worktreeId: A })}\n`);
    const taken = makeTree();
    const b = await handOver(taken.root, { worktreeId: B }, new Set(), () => false);
    for (const t of [fresh, older, taken]) {
      const [first, second] = await both(t.root);
      expect(second.hold).toEqual(first.hold);
      expect(holds(t.root, first.hold)).toBe(true);
      expect(existsSync(join(t.state, "owner.lock"))).toBe(false);
    }
    expect(holds(taken.root, b.hold)).toBe(false);
  });

  it("sweeps once when two attaches of one worktree take another owner's tree at once", async () => {
    const t = makeTree();
    await handOver(t.root, { worktreeId: B }, new Set(), () => false);
    const [first, second] = await Promise.all([
      handOver(t.root, { worktreeId: A }, new Set(), () => false),
      handOver(t.root, { worktreeId: A }, new Set(), () => false),
    ]);
    expect([first.switched, second.switched].sort()).toEqual([false, true]);
  });
});
