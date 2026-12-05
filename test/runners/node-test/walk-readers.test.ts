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
    // Impact: the same test files and seconds per path; the route is the walk's chain now.
    type Named = {
      path: string;
      testFiles: number;
      routes: { kind: string; tests: { path: string }[] }[];
    };
    const routes = (json: { named: Named[] }) =>
      json.named.map((n) => ({
        path: n.path,
        testFiles: n.testFiles,
        tests: n.routes.flatMap((r) => r.tests.map((t) => t.path)),
      }));
    expect(routes(after.impact.json)).toEqual(routes(before.impact.json));
    const kinds = (json: { named: Named[] }) => json.named.map((n) => n.routes.map((r) => r.kind));
    expect(kinds(before.impact.json)).toEqual([["import"], ["import"], ["import"]]);
    expect(kinds(after.impact.json)).toEqual([["direct"], ["transitive"], ["direct"]]);
    const routeLines = (text: string) =>
      text
        .split("\n")
        .filter((line) => /^ {2}(import|direct|transitive)|^ {4}chain:/.test(line))
        // A run's seconds vary with the machine.
        .map((line) => line.replace(/[\d.]+ s;/, "N s;"));
    expect(routeLines(before.impact.text)).toEqual([
      "  import: 1 test file, N s; called: unknown",
      "  import: 1 test file, N s; called: unknown",
      "  import: 1 test file, N s; called: unknown",
    ]);
    expect(routeLines(after.impact.text)).toEqual([
      `  direct through ${TEST}: 1 test file, N s; called: unknown`,
      `    chain: ${TEST} → ${A}`,
      `  transitive through ${A}: 1 test file, N s; called: unknown`,
      `    chain: ${TEST} → ${A} → ${B}`,
      `  direct through ${TEST}: 1 test file, N s; called: unknown`,
      `    chain: ${TEST} → ${D}`,
    ]);
  });
});
