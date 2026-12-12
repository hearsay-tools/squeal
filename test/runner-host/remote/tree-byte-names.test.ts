import { mkdirSync, utimesSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { commandLineBytes } from "../../../src/core/fs/command-line.js";
import { RACY_WINDOW_MS } from "../../../src/core/hash/stat-cache.js";
import {
  treeEntries,
  treePaths,
  treePathsFor,
  treePathspecs,
  writesFor,
} from "../../../src/core/runner-host/remote/tree.js";
import { treeBlob, unpackFiles } from "../../../src/core/runner-host/remote/tree-wire.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import { git, initRepo, tempDir } from "../../hash/git-repo.js";

/*
 * Review 0.1.806 B1 (row 018-111): past `treePathspecs` (256 paths, or
 * 16 KiB of pathspecs) `treePathsFor` listed the whole tree and decoded
 * git's names as UTF-8 before it matched them. A tracked `bad-<ff>.txt`
 * decoded to the ignored `bad-�.txt`, which then counted as part of
 * the tree, and `writesFor` sent that ignored file's bytes to the runner
 * host. Names stay bytes until they are matched: each asked path's answer,
 * and the writes, are the same on both sides of both caps.
 * Linux only: macOS and Windows refuse a name that is no UTF-8.
 */

const IGNORED = "bad-�.txt";
const SECRET = "ignored fixture bytes\n";

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

/**
 * Tracked: `.gitignore` (ignores `bad-�.txt`), `bad-<ff>.txt`,
 * `src/zażółć.ts`, `日本/テスト.ts`. Untracked: the ignored `bad-�.txt`
 * and `new-ż.ts`.
 */
function repo(): AbsolutePath {
  const { path: root, cleanup } = tempDir("squeal-tree-bytes-");
  cleanups.push(cleanup);
  initRepo(root, {
    ".gitignore": `${IGNORED}\n`,
    "src/zażółć.ts": "export const z = 1;\n",
    "日本/テスト.ts": "export const t = 1;\n",
  });
  writeFileSync(
    Buffer.concat([Buffer.from(`${root}/bad-`), Buffer.from([0xff]), Buffer.from(".txt")]),
    "raw\n",
  );
  git(root, ["add", "--all"]);
  git(root, ["commit", "-qm", "bytes"]);
  writeFileSync(join(root, IGNORED), SECRET);
  writeFileSync(join(root, "new-ż.ts"), "export const n = 1;\n");
  mkdirSync(join(root, "empty"));
  return root as AbsolutePath;
}

/** The asked paths: the ignored one, valid multi-byte ones, a directory and a missing file. */
const ASKED = [IGNORED, "src/zażółć.ts", "new-ż.ts", "日本/テスト.ts", "src", "gone.ts"];
const MEMBERS = ["src/zażółć.ts", "new-ż.ts", "日本/テスト.ts"];

/** `ASKED` and 59 missing multi-byte names whose pathspecs add up to exactly `total` bytes. */
function bytesAsked(total: number): string[] {
  const spec = (path: string) => commandLineBytes(`:(literal)${path}`);
  let left = total - ASKED.reduce((sum, path) => sum + spec(path), 0);
  const count = 59;
  const padding = Array.from({ length: count }, (_, i) => {
    const share = Math.floor(left / (count - i));
    left -= share;
    const head = `d${i}-`;
    const fill = share - spec(head);
    return head + "ż".repeat(Math.floor(fill / 2)) + "a".repeat(fill % 2);
  });
  const asked = [...ASKED, ...padding];
  expect(asked.reduce((sum, path) => sum + spec(path), 0)).toBe(total);
  return asked;
}

const SIZES: Record<string, () => string[]> = {
  few: () => ASKED,
  "16,384 bytes": () => bytesAsked(16_384),
  "16,385 bytes": () => bytesAsked(16_385),
  "256 paths": () => [...ASKED, ...Array.from({ length: 256 - ASKED.length }, (_, i) => `m/${i}`)],
  "257 paths": () => [...ASKED, ...Array.from({ length: 257 - ASKED.length }, (_, i) => `m/${i}`)],
};

describe.skipIf(process.platform !== "linux")("treePathsFor by bytes (review 0.1.806 B1)", () => {
  it("crosses both caps where the sizes say", () => {
    expect(
      Object.entries(SIZES).map(([size, asked]) => [size, treePathspecs(asked()) === null]),
    ).toEqual([
      ["few", false],
      ["16,384 bytes", false],
      ["16,385 bytes", true],
      ["256 paths", false],
      ["257 paths", true],
    ]);
  });

  it("answers each asked path alike on both sides of both caps", async () => {
    const root = repo();
    for (const [size, asked] of Object.entries(SIZES)) {
      const tree = await treePathsFor(root, asked());
      expect({ size, members: ASKED.filter((path) => tree.has(path)) }).toEqual({
        size,
        members: MEMBERS,
      });
    }
  });

  it("never writes the ignored file, and removes it, on both sides of both caps", async () => {
    const root = repo();
    for (const [size, make] of Object.entries(SIZES)) {
      const asked = make();
      const writes = await writesFor(root, asked, await treePathsFor(root, asked));
      const files = (await Promise.all(writes.map(unpackFiles))).flat();
      expect({
        size,
        files: files.map((f) => f.file.path).sort(),
        secret: files.some((f) => f.bytes.toString("utf8") === SECRET),
        removed: writes
          .flatMap((w) => w.removed)
          .filter((path) => ASKED.includes(path))
          .sort(),
      }).toEqual({
        size,
        files: [...MEMBERS].sort(),
        secret: false,
        removed: [IGNORED, "gone.ts", "src"].sort(),
      });
    }
  });

  // The whole tree's first sync (`treeEntries`) listed through the same decoding.
  it("leaves a name no UTF-8 reads out of the whole tree, so the ignored file is never an entry", async () => {
    const root = repo();
    const paths = await treePaths(root);
    expect(paths).not.toContain(IGNORED);
    const entries = await treeEntries(root);
    expect(entries.map((e) => e.path)).not.toContain(IGNORED);
    expect(entries.some((e) => e.blob === treeBlob(Buffer.from(SECRET)))).toBe(false);
  });

  it("never lends a raw name's index blob to the valid path it decodes to", async () => {
    const root = repo();
    // Not ignored now: the valid `bad-\uFFFD.txt` is an untracked file of the tree, old enough
    // for the clean-index path, beside the clean tracked `bad-<ff>.txt` holding `raw\n`.
    writeFileSync(join(root, ".gitignore"), "");
    git(root, ["commit", "-qam", "unignore"]);
    const old = new Date(Date.now() - RACY_WINDOW_MS - 60_000);
    utimesSync(join(root, IGNORED), old, old);
    const entry = (await treeEntries(root)).find((e) => e.path === IGNORED);
    expect(entry?.blob).toBe(treeBlob(Buffer.from(SECRET)));
  });
});
