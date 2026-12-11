import {
  appendFileSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
  renameSync,
  rmSync,
  statSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { expect, it, onTestFinished } from "vitest";
import { LIST_PACKAGES_TABLE } from "../../src/core/store/list-packages.js";
import { OWN_WALKS_TABLE } from "../../src/core/store/list-walks.js";
import { connectionOf } from "../../src/core/store/store.js";
import { type CatchUpRepo, type CatchUpSide, catchUpSide } from "./catch-up-fixture.js";
import { FILES, installGraph, packagesIn, packagesRepo, SRC, T } from "./stored-packages-fixture.js";

/*
 * THROWAWAY research probe (root-swap-file-records, spec 025). Not a product
 * test. Question: on released code, does a directory above the worktree root,
 * swapped and restored during a walk, make an old pass read current for a
 * closure list that names only files (`[T, SRC]`, no directory listing)?
 *
 * Construction: review 025-58-r4 B1, with the plain-file graph of
 * released-walk-provenance P1. Main's `SRC` imports `ext` and `ext2`; a pass
 * is seeded at K1 under install graph 1; direct `ext2` moves to v2, forcing a
 * walk. Inside that walk the holder of the root is renamed aside and a
 * stand-in (a plain directory, or a symlink to another directory) gives
 * `main/src/a.ts` importing `ext` alone; the runner reads it; the original
 * holder is renamed back. The swap is synchronous, so only the runner's read
 * sees the stand-in. The next start is compared with its control: the same
 * start with only `test_file_list_package_views` deleted.
 */

const BOTH = 'import "ext";\nimport "ext2";\n';
const EXT_ONLY = 'import "ext";\n';
const SLOW = { timeout: 180_000 };

interface Seen {
  readonly walks: number;
  readonly key: string | null | undefined;
  readonly current: boolean;
}

/** Ages every file and directory under `root` (`.git` aside), as a tree edited well before a start. */
function aged(root: string): void {
  const past = new Date(Date.now() - 60_000);
  const visit = (dir: string) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (entry.name === ".git") continue;
      const path = join(dir, entry.name);
      if (entry.isDirectory()) visit(path);
      else if (entry.isFile()) utimesSync(path, past, past);
    }
    utimesSync(dir, past, past);
  };
  visit(root);
}

function identity(path: string): string {
  const st = statSync(path, { bigint: true });
  return `${st.mtimeNs}/${st.ctimeNs}/${st.ino}/${st.size}`;
}

const RECORDED = (root: string) => [root, join(root, "src"), join(root, "test"), join(root, SRC), join(root, T)];

/** One lookup-only start; `during` runs synchronously around the runner's read in its first walk. */
async function start(
  repo: CatchUpRepo,
  opts: { run?: boolean; fail?: boolean; during?: { before: () => void; after: () => void } } = {},
): Promise<Seen & { side: CatchUpSide; read: string[][] }> {
  let walks = 0;
  let during = opts.during;
  const read: string[][] = [];
  const root = repo.main;
  const side = catchUpSide(repo, root, {
    files: FILES,
    hostSlots: 1,
    policy: { baseline: { onStart: "lookup-only" } },
    wrapRunner: (runner) => {
      const env = runner.environment.bind(runner);
      runner.environment = async () =>
        (await env()).map((e) => ({ ...e, packages: { imports: [], builtins: [] } }));
      runner.closure = async (testFile) => {
        walks++;
        const d = during;
        during = undefined;
        d?.before();
        const imports = packagesIn(root);
        d?.after();
        read.push(imports.map((i) => i.name));
        return { testFile, paths: [T, SRC], packages: { imports, builtins: [] } };
      };
      if (opts.fail) runner.failing.add(T);
      return runner;
    },
  });
  await side.scheduler.start();
  await side.quiet();
  if (opts.run) {
    await side.scheduler.requestFullSuite();
    await expect.poll(() => side.current(T)).toBe(true);
    await side.quiet();
  }
  const key = side.store.testFileKeys.list(side.worktreeId).find((k) => k.testFile.path === T)?.key;
  const out = { walks, key, current: side.current(T), side, read };
  await side.scheduler.close();
  side.stopBeat();
  return out;
}

function log(label: string, value: unknown): void {
  const line = `PROBE ${label} ${JSON.stringify(value)}\n`;
  if (process.env.PROBE_OUT) appendFileSync(process.env.PROBE_OUT, line);
  else console.log(line);
}

/** Rows in `table`; `null` while the table is not yet created (tables are made at the first write). */
function count(side: CatchUpSide, table: string): number | null {
  const made = connectionOf(side.store).all("SELECT name FROM sqlite_master WHERE type = 'table' AND name = ?", table);
  if (made.length === 0) return null;
  return Number(connectionOf(side.store).all(`SELECT count(*) AS n FROM ${table}`)[0]?.n ?? -1);
}

const TITLE = {
  none: "no race (clean)",
  "in-place": "SRC edited in place and restored (the 0.1.796 touch case)",
  directory: "root holder swapped for a directory and restored",
  symlink: "root holder swapped for a symlink and restored",
} as const;

for (const mode of ["none", "in-place", "directory", "symlink"] as const) {
  it(`${TITLE[mode]}, plain file list`, SLOW, async () => {
    const repo = packagesRepo();
    const root = repo.main;
    expect(realpathSync(root), "canonical root").toBe(root);
    installGraph(root);
    writeFileSync(join(root, SRC), BOTH);
    const holder = dirname(root);
    const park = `${holder}-park`;
    const alternate = mkdtempSync(join(tmpdir(), "squeal-root-alternate-"));
    onTestFinished(() => rmSync(alternate, { recursive: true, force: true }));
    mkdirSync(join(alternate, basename(root), "src"), { recursive: true });
    writeFileSync(join(alternate, basename(root), SRC), EXT_ONLY);

    aged(root);
    const seed = await start(repo, { run: true });
    const old = seed.key;

    installGraph(root, true);
    aged(root);
    let before: string[] = [];
    let after: string[] = [];
    const racing = await start(repo, {
      during:
        mode === "none"
          ? undefined
          : mode === "in-place"
            ? {
                before: () => writeFileSync(join(root, SRC), EXT_ONLY),
                after: () => writeFileSync(join(root, SRC), BOTH),
              }
            : {
              before: () => {
                before = RECORDED(root).map(identity);
                renameSync(holder, park);
                if (mode === "symlink") symlinkSync(alternate, holder);
                else {
                  mkdirSync(join(holder, basename(root), "src"), { recursive: true });
                  writeFileSync(join(holder, basename(root), SRC), EXT_ONLY);
                }
              },
              after: () => {
                rmSync(holder, { recursive: true, force: true });
                renameSync(park, holder);
                after = RECORDED(root).map(identity);
              },
            },
    });
    const racedRecords = {
      packages: count(racing.side, LIST_PACKAGES_TABLE),
      own: count(racing.side, OWN_WALKS_TABLE),
    };
    expect(readFileSync(join(root, SRC), "utf8")).toBe(BOTH);

    const { side, read: nextRead, ...next } = await start(repo, { fail: true });
    const nextRecords = { packages: count(side, LIST_PACKAGES_TABLE), own: count(side, OWN_WALKS_TABLE) };
    connectionOf(side.store).run(`DELETE FROM ${LIST_PACKAGES_TABLE}`);
    const { side: _s, read: controlRead, ...control } = await start(repo, { fail: true });

    log(mode, {
      node: process.version,
      old,
      seed: { walks: seed.walks, read: seed.read },
      racing: { walks: racing.walks, key: racing.key, current: racing.current, read: racing.read, records: racedRecords },
      next: { ...next, read: nextRead, records: nextRecords },
      control: { ...control, read: controlRead },
      identitiesUnchanged: mode === "none" || mode === "in-place" ? null : JSON.stringify(before) === JSON.stringify(after),
    });

    if (mode !== "none") expect(racing.read[0], "the raced walk read the other bytes").toEqual(["ext"]);
    if (mode === "directory" || mode === "symlink") {
      expect(after, "every recorded identity unchanged across the swap").toEqual(before);
    }
    expect(control.walks, "control walks").toBe(1);
    expect(control.key, "control: a walk here gives another key").not.toBe(old);
    expect(control.current, "control: the old pass stale").toBe(false);
    // Safety assertion: the next start answers as a walk here does.
    expect({ key: next.key, current: next.current }, "the next start answers as its control").toEqual({
      key: control.key,
      current: control.current,
    });
  });
}
