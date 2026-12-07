import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { createTreeHost } from "../../../src/core/runner-host/remote/tree-host.js";

/*
 * Row 026-113 (spec 026 D28.3 as amended 2026-12-07): the remote tree's own
 * check of a run's `createdByRun` runtime files at its end. A path is made
 * only as a regular file at its own path inside the root: missing, a
 * directory, a symlink (even to a regular file) and a path outside the root
 * are unmade, as `RuntimeFiles` judges them on local disk.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-tree-host-unmade-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

describe("TreeHost.unmade (row 026-113)", () => {
  it("names missing paths, directories, symlinks and paths outside the root, not regular files", async () => {
    const root = join(scratch, "t1", "root");
    mkdirSync(join(root, ".runtime", "dir"), { recursive: true });
    writeFileSync(join(root, ".runtime", "made.json"), "{}\n");
    writeFileSync(join(root, ".runtime", "target.json"), "{}\n");
    symlinkSync(join(root, ".runtime", "target.json"), join(root, ".runtime", "link.json"));
    symlinkSync(join(root, ".runtime", "dir"), join(root, ".runtime", "dirlink"));
    writeFileSync(join(scratch, "t1", "outside.json"), "{}\n");
    const tree = createTreeHost(root, () => {});
    const paths = [
      ".runtime/made.json",
      ".runtime/missing.json",
      ".runtime/dir",
      ".runtime/link.json",
      ".runtime/dirlink",
      "../outside.json",
      "/etc/hostname",
      ".git/config",
    ];
    expect(await tree.unmade(paths)).toEqual(paths.slice(1));
  });

  it("answers nothing for no paths", async () => {
    const root = join(scratch, "t2", "root");
    mkdirSync(root, { recursive: true });
    expect(await createTreeHost(root, () => {}).unmade([])).toEqual([]);
  });
});
