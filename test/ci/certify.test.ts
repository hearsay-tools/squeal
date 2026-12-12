import {
  lstatSync,
  mkdtempSync,
  realpathSync,
  renameSync,
  rmSync,
  symlinkSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import {
  certifyAtEnd,
  clockStepped,
  hashFileSigned,
  NO_END,
  SETTLED_MS,
  signatureOf,
  testSettledMs,
} from "../../src/core/ci/certify.js";
import { readRecorded, signedPaths } from "../../src/core/ci/inputs.js";
import { blobHash } from "../../src/core/hash/blob.js";
import type { AbsolutePath } from "../../src/core/types/common.js";
import { endNow } from "./end-now.js";

/*
 * Row 018-107 (review 0.1.803 B3, the human's option (ii), 2026-12-11): a
 * hooked read of a regular file is its signature and the time of the read;
 * `ci record` certifies it after the command only when the file's signature
 * then is the same and the file was settled at the read (no change within
 * `SETTLED_MS` before it). Anything else cancels the path (D31 touched).
 */

const temps: string[] = [];
afterEach(() => {
  for (const dir of temps.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function root(files: Record<string, string>): AbsolutePath {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "squeal-ci-certify-")));
  temps.push(dir);
  for (const [path, text] of Object.entries(files)) writeFileSync(join(dir, path), text);
  return dir as AbsolutePath;
}

const blob = (text: string) => blobHash(Buffer.from(text), "sha1");

/** The value the hook writes for a read of `path` in `dir` at `at`. */
function readAt(dir: string, path: string, at: number): string {
  return `s:${signatureOf(lstatSync(join(dir, path)))}@${at}`;
}

/** The time the hook would read `path` at, `ms` after its last change. */
function changedAgo(dir: string, path: string, ms: number): number {
  const { mtimeMs, ctimeMs } = lstatSync(join(dir, path));
  return Math.max(mtimeMs, ctimeMs) + ms;
}

describe("certifyAtEnd", () => {
  it("certifies a read of a settled file unchanged at the end as its end hash", () => {
    const dir = root({ "a.txt": "a" });
    const certify = certifyAtEnd({ end: endNow(dir) });
    expect(certify("a.txt", readAt(dir, "a.txt", changedAgo(dir, "a.txt", SETTLED_MS + 1)))).toBe(
      blob("a"),
    );
  });

  it("cancels a read within SETTLED_MS of the file's last change, at the default of 2 s", () => {
    expect(SETTLED_MS).toBe(2000);
    const dir = root({ "a.txt": "a" });
    const certify = certifyAtEnd({ end: endNow(dir) });
    expect(
      certify("a.txt", readAt(dir, "a.txt", changedAgo(dir, "a.txt", SETTLED_MS - 1))),
    ).toBeUndefined();
    expect(certify("a.txt", readAt(dir, "a.txt", changedAgo(dir, "a.txt", 0)))).toBeUndefined();
    // A change time later than the modification time counts too: a rename, a chmod.
    utimesSync(join(dir, "a.txt"), new Date(0), new Date(0));
    const at = changedAgo(dir, "a.txt", 10);
    expect(certify("a.txt", readAt(dir, "a.txt", at))).toBeUndefined();
  });

  it("cancels a read whose file changed after it, was replaced, or is gone or no file at the end", async () => {
    const dir = root({ "a.txt": "a", "b.txt": "b", "c.txt": "c", "d.txt": "d", "e.txt": "e" });
    const reads = Object.fromEntries(
      ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"].map((path) => [
        path,
        readAt(dir, path, changedAgo(dir, path, SETTLED_MS + 1)),
      ]),
    );
    // Past the file times' granularity: within it, a write can keep the signature, which
    // is what `SETTLED_MS` stands for.
    await new Promise((resolve) => setTimeout(resolve, 50));
    // The same size, a later time.
    writeFileSync(join(dir, "a.txt"), "A");
    // Another file renamed over it: the same content, another inode.
    writeFileSync(join(dir, "b.new"), "b");
    renameSync(join(dir, "b.new"), join(dir, "b.txt"));
    rmSync(join(dir, "c.txt"));
    rmSync(join(dir, "d.txt"));
    symlinkSync("e.txt", join(dir, "d.txt"));
    rmSync(join(dir, "e.txt"));
    writeFileSync(join(dir, "e.txt"), "e");
    const certify = certifyAtEnd({ end: endNow(dir) });
    for (const [path, value] of Object.entries(reads)) {
      expect(certify(path, value), path).toBeUndefined();
    }
  });

  it("takes each path's end from its end read, and cancels a path with none (review 0.1.803-r2 B6)", () => {
    const dir = root({ "a.txt": "a", "b.txt": "b" });
    const a = readAt(dir, "a.txt", changedAgo(dir, "a.txt", SETTLED_MS + 1));
    const b = readAt(dir, "b.txt", changedAgo(dir, "b.txt", SETTLED_MS + 1));
    const signature = a.slice(2, a.lastIndexOf("@"));
    const ends = new Map([["a.txt", { hash: "f".repeat(40), signature }]]);
    // It reads nothing itself: `b.txt`, as it is on disk, has no end read.
    const certify = certifyAtEnd({ end: (path) => ends.get(path) });
    expect(certify("a.txt", a)).toBe("f".repeat(40));
    expect(certify("b.txt", b)).toBeUndefined();
    const other = new Map([["a.txt", { hash: blob("a"), signature: `${signature}0` }]]);
    expect(certifyAtEnd({ end: (path) => other.get(path) })("a.txt", a)).toBeUndefined();
  });

  it("cancels every read when the wall clock moved apart from elapsed time, and a read outside the run (review 0.1.803-r2 N3)", () => {
    const dir = root({ "a.txt": "a" });
    const time = changedAgo(dir, "a.txt", SETTLED_MS + 1);
    const read = readAt(dir, "a.txt", time);
    const from = { wall: time - 10_000, mono: 1_000 };
    const run = (wall: number, mono: number) => ({ from, to: { wall, mono } });
    const certify = (within: ReturnType<typeof run>) =>
      certifyAtEnd({ end: endNow(dir), run: within })("a.txt", read);
    // 20 s on both clocks; then the wall clock set 2 s and a little on, or back.
    expect(certify(run(time + 10_000, 21_000))).toBe(blob("a"));
    expect(clockStepped(from, { wall: time + 10_000 + SETTLED_MS, mono: 21_000 })).toBe(false);
    expect(certify(run(time + 10_000 + SETTLED_MS + 1, 21_000))).toBeUndefined();
    expect(certify(run(time + 10_000 - SETTLED_MS - 1, 21_000))).toBeUndefined();
    // A read stamped before the command started, or after its end step.
    expect(
      certify({ from: { wall: time + 1, mono: 0 }, to: { wall: time + 20_001, mono: 20_000 } }),
    ).toBeUndefined();
    expect(
      certify({ from: { wall: time - 20_001, mono: 0 }, to: { wall: time - 1, mono: 20_000 } }),
    ).toBeUndefined();
  });

  it("passes a hash or an absence through, and cancels a value it cannot parse", () => {
    const dir = root({});
    const certify = certifyAtEnd({ end: endNow(dir) });
    expect(certify("a.txt", blob("a"))).toBe(blob("a"));
    expect(certify("a.txt", null)).toBeNull();
    expect(certify("a.txt", "s:garbage")).toBeUndefined();
    expect(NO_END("a.txt", "s:1:2:3:4:5@6")).toBeUndefined();
    expect(NO_END("a.txt", blob("a"))).toBe(blob("a"));
    expect(NO_END("a.txt", null)).toBeNull();
  });

  it("takes a test's SETTLED_MS from SQUEAL_TEST_SETTLED_MS, a number only", () => {
    expect(testSettledMs({ SQUEAL_TEST_SETTLED_MS: "-Infinity" })).toBe(-Infinity);
    expect(testSettledMs({ SQUEAL_TEST_SETTLED_MS: "50" })).toBe(50);
    expect(testSettledMs({ SQUEAL_TEST_SETTLED_MS: "soon" })).toBeUndefined();
    expect(testSettledMs({ SQUEAL_TEST_SETTLED_MS: "" })).toBeUndefined();
    expect(testSettledMs({})).toBeUndefined();
  });
});

describe("the end reads", () => {
  it("read a regular file's hash and signature through one descriptor, and only hashFile's hash for any other path", async () => {
    const dir = root({ "a.txt": "a" });
    symlinkSync("a.txt", join(dir, "link"));
    const signature = signatureOf(lstatSync(join(dir, "a.txt")));
    expect(await hashFileSigned(join(dir, "a.txt") as AbsolutePath, "sha1")).toEqual({
      hash: blob("a"),
      signature,
    });
    // `hashFile`'s hash for a link, none and a directory, with no signature.
    expect(await hashFileSigned(join(dir, "link") as AbsolutePath, "sha1")).toEqual({
      hash: blob("a.txt"),
      signature: null,
    });
    expect(await hashFileSigned(join(dir, "none") as AbsolutePath, "sha1")).toEqual({
      hash: null,
      signature: null,
    });
    expect(await hashFileSigned(dir, "sha1")).toEqual({ hash: null, signature: null });
  });
});

describe("readRecorded with certification", () => {
  it("keeps a path whose reads all certify to one content, and cancels the others", async () => {
    const dir = root({ "a.txt": "a", "b.txt": "b", "c.txt": "c", "d.txt": "d" });
    const settled = (path: string, ms = SETTLED_MS + 1) =>
      readAt(dir, path, changedAgo(dir, path, ms));
    const evidence = realpathSync(mkdtempSync(join(tmpdir(), "squeal-ci-certify-lines-")));
    temps.push(evidence);
    const lines = [
      // Two reads of one signature, and the same content through a descriptor.
      { e: { "a.txt": settled("a.txt") } },
      { e: { "a.txt": settled("a.txt", SETTLED_MS + 5), "b.txt": settled("b.txt") } },
      { e: { "a.txt": blob("a") } },
      // A descriptor's read of other content than the end's.
      { e: { "b.txt": blob("B") } },
      // A read of a file not yet settled, beside a settled one.
      { e: { "c.txt": settled("c.txt", 1) } },
      { e: { "c.txt": settled("c.txt") } },
      { e: { "d.txt": settled("d.txt") } },
    ];
    writeFileSync(
      join(evidence, "1-0.ndjson"),
      lines.map((line) => `${JSON.stringify(line)}\n`).join(""),
    );
    // Past the file times' granularity, as in the test above: a rewrite within it can keep the
    // signature, which is what the settled rule stands for.
    await new Promise((resolve) => setTimeout(resolve, 50));
    writeFileSync(join(dir, "d.txt"), "D");
    const recorded = readRecorded(evidence as AbsolutePath, certifyAtEnd({ end: endNow(dir) }));
    expect(recorded.evidence).toEqual({ "a.txt": blob("a") });
    expect(recorded.touched).toEqual(["b.txt", "c.txt", "d.txt"]);
    // With no end, every signature cancels; the descriptor's hashes alone stay.
    const none = readRecorded(evidence as AbsolutePath);
    expect(none.evidence).toEqual({});
    expect(none.touched).toEqual(["a.txt", "b.txt", "c.txt", "d.txt"]);
    // The paths `ci record` reads at the end: those with a signature.
    expect(signedPaths(evidence as AbsolutePath)).toEqual(["a.txt", "b.txt", "c.txt", "d.txt"]);
  });
});
