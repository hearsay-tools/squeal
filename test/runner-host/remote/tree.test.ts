import { execFileSync } from "node:child_process";
import {
  chmodSync,
  cpSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  symlinkSync,
  unlinkSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it } from "vitest";
import { RACY_WINDOW_MS } from "../../../src/core/hash/stat-cache.js";
import {
  readEntry,
  treeEntries,
  treePaths,
  treePathsFor,
  treePathspecs,
  writesFor,
} from "../../../src/core/runner-host/remote/tree.js";
import { createTreeHost } from "../../../src/core/runner-host/remote/tree-host.js";
import { treeBlob, unpackFiles } from "../../../src/core/runner-host/remote/tree-wire.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";

/*
 * Row 021-25 (`boat-trial.md` D6): the tree went to the remote as base64 in
 * JSON, a third larger than its bytes. Each write's file bytes now ride
 * gzip-compressed, then base64, in one field; the host unpacks them by the
 * files' sizes and refuses a write whose bytes do not add up.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-remote-tree-"));
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

let n = 0;
function root(files: Readonly<Record<string, string>>): string {
  const dir = join(scratch, `r${++n}`);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(join(dir, path, ".."), { recursive: true });
    writeFileSync(join(dir, path), text);
  }
  return dir;
}

const source = (i: number) =>
  `export function f${i}(a: number): number {\n  return a + ${i};\n}\n`.repeat(200);

describe("the tree on the wire (row 021-25)", () => {
  it("sends a write's files gzip-compressed, smaller than their bytes, and the host gets them back", async () => {
    const files = Object.fromEntries([0, 1, 2].map((i) => [`src/f${i}.ts`, source(i)]));
    const dir = root(files);
    const paths = Object.keys(files);
    const [write, ...more] = await writesFor(dir, [...paths, "gone.ts"], new Set(paths));
    expect(more).toEqual([]);
    if (write === undefined) throw new Error("no write");
    const packed = Buffer.from(write.gzip, "base64");
    // gzip's framing: its magic bytes, then deflate.
    expect([...packed.subarray(0, 3)]).toEqual([0x1f, 0x8b, 8]);
    const raw = Object.values(files).reduce((sum, text) => sum + Buffer.byteLength(text), 0);
    expect(write.gzip.length).toBeLessThan(raw / 10);
    expect(write.removed).toEqual(["gone.ts"]);
    expect(write.files.map((file) => [file.path, file.size])).toEqual(
      paths.map((path) => [path, Buffer.byteLength(files[path] ?? "")]),
    );
    const unpacked = await unpackFiles(write);
    expect(unpacked.map(({ file, bytes }) => [file.path, bytes.toString("utf8")])).toEqual(
      Object.entries(files),
    );
    expect(unpacked.every(({ file, bytes }) => treeBlob(bytes) === file.blob)).toBe(true);
  });

  it("carries empty files and links, and a write of removals alone has no bytes", async () => {
    const dir = root({ "empty.txt": "" });
    const [write] = await writesFor(dir, ["empty.txt"], new Set(["empty.txt"]));
    expect(write?.files).toEqual([{ path: "empty.txt", blob: treeBlob(Buffer.alloc(0)), size: 0 }]);
    expect((await unpackFiles(write ?? { files: [], gzip: "" }))[0]?.bytes.byteLength).toBe(0);
    expect(await writesFor(dir, ["gone"], new Set())).toEqual([
      { files: [], gzip: "", removed: ["gone"] },
    ]);
  });

  it("splits writes by their bytes before compression", async () => {
    const dir = root({ a: "a".repeat(600), b: "b".repeat(600), c: "c".repeat(600) });
    const writes = await writesFor(dir, ["a", "b", "c"], new Set(["a", "b", "c"]), 1_000);
    expect(writes.map((write) => write.files.map((file) => file.path))).toEqual([
      ["a"],
      ["b"],
      ["c"],
    ]);
  });

  it("refuses a write whose bytes are not as long as its files say", async () => {
    const dir = root({ a: "abc" });
    const [write] = await writesFor(dir, ["a"], new Set(["a"]));
    if (write === undefined) throw new Error("no write");
    const longer = { ...write, files: write.files.map((file) => ({ ...file, size: 4 })) };
    await expect(unpackFiles(longer)).rejects.toThrow(/holds 3 bytes, its files 4/);
    const shorter = { ...write, files: write.files.map((file) => ({ ...file, size: 2 })) };
    await expect(unpackFiles(shorter)).rejects.toThrow(/do not unpack/);
    await expect(unpackFiles({ ...write, gzip: "bm90IGd6aXA=" })).rejects.toThrow(/do not unpack/);
  });

  // Review 0.1.454 S1: sizes that still add up, and blobs that still match, are refused.
  it("refuses negative, fractional and unsafe sizes, and bytes in a write without files", async () => {
    const dir = root({ a: "a", b: "b" });
    const [write] = await writesFor(dir, ["a", "b"], new Set(["a", "b"]));
    if (write === undefined) throw new Error("no write");
    const sized = (...sizes: number[]) => ({
      ...write,
      files: write.files.map((file, i) => ({ ...file, size: sizes[i] ?? 0 })),
    });
    expect((await unpackFiles(sized(1, 1))).map(({ bytes }) => bytes.toString())).toEqual([
      "a",
      "b",
    ]);
    await expect(unpackFiles(sized(-1, 3))).rejects.toThrow(/size of "a" is no byte count: -1/);
    await expect(unpackFiles(sized(1.5, 0.5))).rejects.toThrow(/size of "a" is no byte count: 1.5/);
    await expect(unpackFiles(sized(1, 2 ** 53))).rejects.toThrow(/size of "b" is no byte count/);
    await expect(unpackFiles(sized(Number.NaN, 2))).rejects.toThrow(/no byte count: NaN/);
    const max = Number.MAX_SAFE_INTEGER;
    await expect(unpackFiles(sized(max, max))).rejects.toThrow(/add up past a byte count/);
    await expect(unpackFiles({ files: [], gzip: write.gzip })).rejects.toThrow(
      /a write without files carries bytes/,
    );
    expect(await unpackFiles({ files: [], gzip: "" })).toEqual([]);
  });
});

describe("fast clean-index treeEntries and narrow treePathsFor", () => {
  it("matches full disk reads across clean, executable, symlink, dirty, untracked and deleted files", async () => {
    const dir = root({
      ".gitignore": ".env\n",
      ".env": "SECRET=1\n",
      "src/clean.ts": "export const c = 1;\n",
      "src/dirty.ts": "export const d = 1;\n",
      "src/gone.ts": "export const g = 1;\n",
      "src/[id].ts": "export const id = 1;\n",
      "bin/run": "#!/bin/sh\necho ok\n",
    }) as AbsolutePath;
    chmodSync(join(dir, "bin/run"), 0o755);
    symlinkSync("src/clean.ts", join(dir, "alias.ts"));
    const git = (...args: string[]) =>
      execFileSync("git", ["-C", dir, "-c", "user.name=t", "-c", "user.email=t@t", ...args]);
    git("init", "-q");
    git("add", ".");
    git("commit", "-q", "-m", "init");

    writeFileSync(join(dir, "src/dirty.ts"), "export const d = 2;\n");
    writeFileSync(join(dir, "src/new.ts"), "export const n = 1;\n");
    unlinkSync(join(dir, "src/gone.ts"));

    const fast = await treeEntries(dir);
    const manual = [];
    for (const path of await treePaths(dir)) {
      const r = await readEntry(dir, path);
      if (r !== null) manual.push(r.entry);
    }
    expect(fast).toEqual(manual);

    // Narrow lookup handles tracked, untracked, ignored, deleted, and literal bracket paths.
    const narrow = await treePathsFor(dir, [
      "src/clean.ts",
      "src/new.ts",
      "src/[id].ts",
      ".env",
      "src/gone.ts",
      "nope.ts",
    ]);
    expect([...narrow].sort()).toEqual([
      "src/[id].ts",
      "src/clean.ts",
      "src/gone.ts",
      "src/new.ts",
    ]);
  });

  // Review 0.1.630 B1: untracked or gitignored .gitattributes must not serve normalized index bytes.
  it("reads disk bytes when an untracked or ignored .gitattributes converts a clean file", async () => {
    const dir = root({ "a.txt": "line\n" }) as AbsolutePath;
    const git = (...args: string[]) =>
      execFileSync("git", ["-C", dir, "-c", "user.name=t", "-c", "user.email=t@t", ...args]);
    git("init", "-q");
    git("add", "a.txt");
    git("commit", "-q", "-m", "init");

    // Untracked .gitattributes converting line endings; refresh index so git status is clean.
    writeFileSync(join(dir, ".gitattributes"), "*.txt text eol=crlf\n");
    writeFileSync(join(dir, "a.txt"), "line\r\n");
    git("add", "a.txt");
    const oldTime = new Date(Date.now() - RACY_WINDOW_MS - 60_000);
    utimesSync(join(dir, "a.txt"), oldTime, oldTime);

    const disk = await readEntry(dir, "a.txt");
    const entries = await treeEntries(dir);
    expect(entries.find((e) => e.path === "a.txt")).toEqual(disk?.entry);
    expect(entries.find((e) => e.path === "a.txt")?.blob).toBe(treeBlob(Buffer.from("line\r\n")));

    // Ignored .gitattributes must also bypass the index shortcut.
    writeFileSync(join(dir, ".gitignore"), ".gitattributes\n");
    const entriesIgnored = await treeEntries(dir);
    expect(entriesIgnored.find((e) => e.path === "a.txt")).toEqual(disk?.entry);
  });

  // Review 0.1.630 B2: disk type and executable bits win under core.filemode=false and core.symlinks=false.
  it("preserves disk executable bits and file type under core.filemode=false and core.symlinks=false through .git materialization", async () => {
    const dir = root({ a: "hello\n" }) as AbsolutePath;
    symlinkSync("a", join(dir, "link"));
    const git = (...args: string[]) =>
      execFileSync("git", ["-C", dir, "-c", "user.name=t", "-c", "user.email=t@t", ...args]);
    git("init", "-q");
    git("add", ".");
    git("commit", "-q", "-m", "init");
    git("config", "core.filemode", "false");
    git("config", "core.symlinks", "false");

    chmodSync(join(dir, "a"), 0o755);
    unlinkSync(join(dir, "link"));
    writeFileSync(join(dir, "link"), "a");
    const oldTime = new Date(Date.now() - RACY_WINDOW_MS - 60_000);
    utimesSync(join(dir, "a"), oldTime, oldTime);
    utimesSync(join(dir, "link"), oldTime, oldTime);

    const entries = await treeEntries(dir);
    const manualA = await readEntry(dir, "a");
    const manualLink = await readEntry(dir, "link");
    expect(entries.find((e) => e.path === "a")).toEqual(manualA?.entry);
    expect(entries.find((e) => e.path === "a")?.mode).toBe("x");
    expect(entries.find((e) => e.path === "link")).toEqual(manualLink?.entry);
    expect(entries.find((e) => e.path === "link")?.mode).toBeUndefined();

    // Round-trip through remote tree host with .git present: remote must match disk type and +x.
    const remoteBase = join(scratch, `remote-${++n}`) as AbsolutePath;
    const remoteRoot = join(remoteBase, "root") as AbsolutePath;
    mkdirSync(remoteRoot, { recursive: true });
    cpSync(join(dir, ".git"), join(remoteRoot, ".git"), { recursive: true });
    const host = createTreeHost(remoteRoot, () => {});
    const reply = await host.tree(entries);
    expect(reply.missing).toEqual([]);
    expect(
      await host.differing({
        a: manualA?.entry.blob ?? null,
        link: manualLink?.entry.blob ?? null,
      }),
    ).toEqual([]);

    const remoteA = lstatSync(join(remoteRoot, "a"));
    const remoteLink = lstatSync(join(remoteRoot, "link"));
    expect((remoteA.mode & 0o111) !== 0).toBe(true);
    expect(remoteLink.isSymbolicLink()).toBe(false);
    expect(remoteLink.isFile()).toBe(true);
  });
});

// Row 018-111: `treePathsFor` capped its pathspecs at 256 paths but not at their bytes.
describe("treePathsFor past one command line's bytes (row 018-111)", () => {
  it("passes pathspecs up to the byte bound and lists the whole tree past it", () => {
    // `:(literal)` and 245 bytes, plus a separator: 256 counted, 64 of them 16 KiB.
    const paths = (count: number, last = 245) =>
      Array.from({ length: count }, (_, i) =>
        i === count - 1
          ? `${"x".repeat(last - 5)}${String(i).padStart(5, "0")}`
          : `${"y".repeat(240)}${String(i).padStart(5, "0")}`,
      );
    expect(treePathspecs(paths(64))?.length).toBe(64);
    expect(treePathspecs(paths(64, 246))).toBeNull();
    expect(treePathspecs(Array.from({ length: 256 }, (_, i) => `f${i}`))?.length).toBe(256);
    expect(treePathspecs(Array.from({ length: 257 }, (_, i) => `f${i}`))).toBeNull();
    expect(treePathspecs(["a", "a", "../out", "/abs"])).toEqual([":(literal)a"]);
  });

  it("answers each asked path alike with a few paths and past the byte bound", async () => {
    const dir = root({
      ".gitignore": ".env\n",
      ".env": "SECRET=1\n",
      "src/clean.ts": "export const c = 1;\n",
      "src/[id].ts": "export const id = 1;\n",
      "src/zażółć.ts": "export const z = 1;\n",
    }) as AbsolutePath;
    const git = (...args: string[]) =>
      execFileSync("git", ["-C", dir, "-c", "user.name=t", "-c", "user.email=t@t", ...args]);
    git("init", "-q");
    git("add", ".");
    git("commit", "-q", "-m", "init");
    writeFileSync(join(dir, "src/new.ts"), "export const n = 1;\n");
    const asked = ["src/clean.ts", "src/new.ts", "src/[id].ts", "src/zażółć.ts", ".env", "nope.ts"];
    const padding = Array.from({ length: 100 }, (_, i) => `m/${"w".repeat(200)}${i}.ts`);
    expect(treePathspecs([...asked, ...padding])).toBeNull();
    const answer = async (paths: string[]) => {
      const tree = await treePathsFor(dir, paths);
      return asked.filter((path) => tree.has(path));
    };
    const few = await answer(asked);
    expect(few).toEqual(["src/clean.ts", "src/new.ts", "src/[id].ts", "src/zażółć.ts"]);
    expect(await answer([...asked, ...padding])).toEqual(few);
  });
});
