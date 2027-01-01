import { mkdtempSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vitest";
import { WorktreePaths } from "../../../src/core/fs/worktree-paths.js";
import { ConfigRecorder } from "../../../src/runners/vitest/config-reads.js";
import { ConfigStamps } from "../../../src/runners/vitest/config-stamps.js";
import type { Loaded } from "../../../src/runners/vitest/env-loaded.js";

const readers = { config: new ConfigRecorder(), setup: new ConfigRecorder() };

// Model the two sides of createVitest with a clock beyond the filesystem's
// tick, except where we explicitly place the first possible read on a write.
it("a later instance cannot certify a different or uncertain earlier process read", async () => {
  const root = mkdtempSync(join(tmpdir(), "env-start-"));
  const paths = new WorktreePaths(root);
  const file = join(root, ".env");
  const names = new Set([file]);
  const later = () => Date.now() + 5000;
  const take = () => ConfigStamps.take(paths, [], later);
  const create = async (previous?: Loaded, since = later()) =>
    (await take()).loaded(root, names, { since, previous, loaded: new Map(), readers });
  try {
    const absent = await create();
    expect(absent.get(file)).toBeNull();
    writeFileSync(file, "MODE=A");
    expect(await create(absent)).toEqual(new Map());
    const uncertain = await create(undefined, statSync(file).mtimeMs);
    expect(uncertain).toEqual(new Map());
    expect(await create(uncertain)).toEqual(new Map());
    const first = await create();
    expect(first.has(file)).toBe(true);
    expect(await create(first)).toEqual(first);
    const before = await take();
    writeFileSync(file, "MODE=B");
    const changed = await create(first);
    expect(changed).toEqual(new Map());
    writeFileSync(`${file}.tmp`, "MODE=A");
    renameSync(`${file}.tmp`, file);
    expect(await create(changed)).toEqual(new Map());
    const start = { since: later(), previous: first, loaded: new Map(), readers };
    expect(await before.loaded(root, names, start)).toEqual(new Map());
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
});
