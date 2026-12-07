import { writeFileSync } from "node:fs";
import { describe, expect, it, onTestFinished } from "vitest";
import type { CliIo } from "../../../src/cli/main.js";
import { selectNamedFiles } from "../../../src/cli/named-selection.js";
import { impactCommand } from "../../../src/cli/reach.js";
import { StoredWalks } from "../../../src/cli/stored-walks.js";
import { directImportersOf } from "../../../src/cli/wait/promotion.js";
import { startDaemon } from "../../../src/core/daemon/daemon.js";
import { connectionOf } from "../../../src/core/store/store.js";
import type { AbsolutePath, WorktreeId } from "../../../src/core/types/common.js";
import { createFixtureRepo, SLOW, waitFor, withStore } from "../../daemon/helpers.js";
import { runMissingConfig } from "../../helpers/baseline.js";

/*
 * Row 011-490 (coordinator ac734b45, condition 2): node:test now stores its
 * walk, which `squeal impact`, a named selection and a wait's promotion read
 * beside Vitest's. One node:test project under a real daemon; each reader's
 * answer with the walk stored (now) and without it (as before the row, when
 * node:test stored none). The notes, `tasks/011-490/notes.md`, name each
 * difference.
 */

const lines = (...text: string[]) => `${text.join("\n")}\n`;
const PROJECT = "package";
const TEST = "nt/test/t.test.mjs";
const A = "nt/src/a.mjs";
const B = "nt/src/b.mjs";
const D = "nt/src/d.mjs";

const FILES = {
  "squeal.config.json": runMissingConfig(
    JSON.stringify({
      nodeTest: [{ name: PROJECT, cwd: "nt", include: ["test/*.test.mjs"], argv: [] }],
    }),
  ),
  "nt/package.json": `${JSON.stringify({ name: "nt", private: true, type: "module" })}\n`,
  [A]: lines('import { b } from "./b.mjs";', "export const a = () => b + 1;"),
  [B]: lines("export const b = 1;"),
  [D]: lines("export const d = 3;"),
  [TEST]: lines(
    'import assert from "node:assert/strict";',
    'import test from "node:test";',
    'import { a } from "../src/a.mjs";',
    'test("a", async () => {',
    '  const { d } = await import("../src/d.mjs");',
    "  assert.equal(a() + d, 5);",
    "});",
  ),
};

async function impact(root: string, env: NodeJS.ProcessEnv, args: string[]) {
  let stdout = "";
  const io: CliIo = {
    stdout: (text) => {
      stdout += text;
    },
    stderr: () => {},
    cwd: root,
    env,
  };
  expect(await impactCommand(args, io)).toBe(0);
  return stdout;
}

describe("the readers of a node:test walk (row 011-490)", SLOW, () => {
  it("find the same files as before the walk was stored, or more", async () => {
    const repo = createFixtureRepo({ files: FILES });
    onTestFinished(repo.cleanup);
    const daemon = await startDaemon({ root: repo.root, env: repo.env });
    if ("reason" in daemon) throw new Error(daemon.message);
    let stopped = false;
    onTestFinished(async () => {
      if (!stopped) await daemon.stop("stop-requested");
    });
    await daemon.ready;
    await waitFor(
      () =>
        withStore(repo, (store) => {
          const row = store.testFileKeys
            .list(repo.worktreeId)
            .find((r) => r.testFile.project === PROJECT);
          return row !== undefined && row.key !== null && row.pending === null;
        }),
      120_000,
      "the node:test file run",
    );
    await daemon.stop("stop-requested");
    stopped = true;

    const answers = async () => {
      const read = withStore(repo, (store) => {
        const id = repo.worktreeId as WorktreeId;
        const root = repo.root as AbsolutePath;
        const named = (path: string) =>
          selectNamedFiles(store, id, root, root, [path]).files.map((ref) => ref.path);
        const importers = directImportersOf(store, id, new StoredWalks());
        return {
          named: { a: named(A), b: named(B), d: named(D) },
          promoted: {
            a: importers("nt/src/a.mjs").map((ref) => ref.path),
            b: importers("nt/src/b.mjs").map((ref) => ref.path),
            d: importers("nt/src/d.mjs").map((ref) => ref.path),
          },
        };
      });
      return {
        ...read,
        impact: {
          text: await impact(repo.root, repo.env, [A, B, D]),
          json: JSON.parse(await impact(repo.root, repo.env, [A, B, D, "--json"])),
        },
      };
    };

    const after = await answers();
    const walks = withStore(repo, (store) =>
      connectionOf(store).run("DELETE FROM test_file_imports WHERE project = ?", PROJECT),
    );
    expect(walks, "the node:test walk was stored").toBe(1);
    const before = await answers();

    // The answers for the notes: `WALK_READERS_OUT=<file>` writes them.
    const out = process.env.WALK_READERS_OUT;
    if (out !== undefined) writeFileSync(out, JSON.stringify({ before, after }, null, 2));
    expect(after.named).toEqual(before.named);
    expect(before.promoted).toEqual({ a: [], b: [], d: [] });
    expect(after.promoted).toEqual({ a: [TEST], b: [], d: [TEST] });
    // Impact: the same test files and mechanisms per path; with the walk, its edges are exact cuts (row 015-135).
    type Named = {
      path: string;
      testFiles: number;
      tests: { path: string; mechanisms: string[] }[];
      cuts: { kind: string; from: string; to: string | null }[];
    };
    const reach = (json: { named: Named[] }) =>
      json.named.map((n) => ({
        path: n.path,
        testFiles: n.testFiles,
        tests: n.tests.map((t) => [t.path, t.mechanisms]),
      }));
    expect(reach(after.impact.json)).toEqual(reach(before.impact.json));
    expect(reach(after.impact.json).map((n) => n.tests)).toEqual([
      [[TEST, ["import"]]],
      [[TEST, ["import"]]],
      [[TEST, ["import"]]],
    ]);
    const edges = (json: { named: Named[] }) =>
      json.named.map((n) =>
        n.cuts.filter((c) => c.kind === "import-edge").map((c) => `${c.from} -> ${c.to}`),
      );
    expect(edges(before.impact.json)).toEqual([[], [], []]);
    expect(edges(after.impact.json)).toEqual([
      [`${TEST} -> ${A}`],
      expect.arrayContaining([`${TEST} -> ${A}`, `${A} -> ${B}`]),
      [`${TEST} -> ${D}`],
    ]);
    const cutLines = (text: string) =>
      text
        .split("\n")
        .filter((line) => /^ {4}import edge /.test(line))
        // A run's seconds vary with the machine.
        .map((line) => line.replace(/saves [\d.]+ s per edit.*/, "saves N s per edit"));
    expect(cutLines(before.impact.text)).toEqual([]);
    expect(cutLines(after.impact.text)).toEqual(
      expect.arrayContaining([
        `    import edge ${TEST} -> ${A}: saves N s per edit`,
        `    import edge ${A} -> ${B}: saves N s per edit`,
        `    import edge ${TEST} -> ${D}: saves N s per edit`,
      ]),
    );
  });
});
