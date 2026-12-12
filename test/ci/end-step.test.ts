import { lstatSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { type Instant, SETTLED_MS, signatureOf } from "../../src/core/ci/certify.js";
import { certifyEnd, type EndStep } from "../../src/core/ci/end-step.js";
import type { Endpoints } from "../../src/core/ci/endpoints.js";
import { blobHash } from "../../src/core/hash/blob.js";
import type { AbsolutePath } from "../../src/core/types/common.js";

/*
 * Row 018-107 (review 0.1.803-r2 B6, N3, N4): `ci record`'s end step takes
 * the end read of each signed path the second endpoint hashes did not, in
 * its limited owner, and none once an end gave up; any path without an end
 * read cancels. `record-exit-reads.test.ts` holds a read that never ends.
 */

const temps: string[] = [];
afterEach(() => {
  for (const dir of temps.splice(0)) rmSync(dir, { recursive: true, force: true });
});

function root(files: Record<string, string>): AbsolutePath {
  const dir = realpathSync(mkdtempSync(join(tmpdir(), "squeal-ci-end-step-")));
  temps.push(dir);
  for (const [path, text] of Object.entries(files)) writeFileSync(join(dir, path), text);
  return dir as AbsolutePath;
}

const blob = (text: string) => blobHash(Buffer.from(text), "sha1");

/** A settled read of `path` as the hook writes it. */
function settledRead(dir: string, path: string): string {
  const stat = lstatSync(join(dir, path));
  return `s:${signatureOf(stat)}@${Math.max(stat.mtimeMs, stat.ctimeMs) + SETTLED_MS + 1}`;
}

/** The step's clocks: the command ran 1 s on both, the wall clock from before the reads. */
function clocks(dir: string, path: string, apart = 0): Pick<EndStep, "from" | "now"> {
  const stat = lstatSync(join(dir, path));
  const wall = Math.max(stat.mtimeMs, stat.ctimeMs);
  const to: Instant = { wall: wall + SETTLED_MS + 1_000 + apart, mono: SETTLED_MS + 1_000 };
  return { from: { wall, mono: 0 }, now: () => to };
}

const endpoints = (ends: Endpoints["ends"]): Endpoints => ({
  stable: {},
  unstable: [],
  ms: 0,
  ends,
});

function step(dir: AbsolutePath, over: Partial<EndStep>): EndStep {
  return {
    root: dir,
    format: "sha1",
    signed: ["a.txt"],
    endpoints: endpoints(new Map()),
    options: {},
    env: {},
    ...clocks(dir, "a.txt"),
    ...over,
  };
}

describe("ci record's end step", () => {
  it("reads each signed path the endpoint hashes did not, and certifies it", async () => {
    const dir = root({ "a.txt": "a", "b.txt": "b" });
    const a = settledRead(dir, "a.txt");
    const b = settledRead(dir, "b.txt");
    const taken = new Map([
      ["b.txt", { hash: "f".repeat(40), signature: b.slice(2, b.lastIndexOf("@")) }],
    ]);
    const end = await certifyEnd(
      step(dir, { signed: ["a.txt", "b.txt"], endpoints: endpoints(taken) }),
    );
    expect(end.notes).toEqual([]);
    expect(end.certify("a.txt", a)).toBe(blob("a"));
    expect(end.certify("b.txt", b)).toBe("f".repeat(40));
  });

  it("reads the signed paths when HEAD moved, and none once an end gave up", async () => {
    const dir = root({ "a.txt": "a" });
    const a = settledRead(dir, "a.txt");
    const moved = await certifyEnd(
      step(dir, { endpoints: "HEAD moved during the command (x to y)" }),
    );
    expect(moved.certify("a.txt", a)).toBe(blob("a"));
    const read: string[] = [];
    const hashFile = async (path: string) => {
      read.push(path);
      return null;
    };
    for (const reason of [
      "hashing the checkout passed its limit of 10.0 s (3 of 5 paths)",
      "hashing the checkout failed (EIO)",
    ]) {
      const gaveUp = await certifyEnd(step(dir, { endpoints: reason, options: { hashFile } }));
      expect(gaveUp.certify("a.txt", a), reason).toBeUndefined();
      expect(gaveUp.notes).toEqual([]);
    }
    expect(read).toEqual([]);
  });

  it("cancels every path it has no end read of once its reads pass the limit or fail, with a note", async () => {
    const dir = root({ "a.txt": "a" });
    const a = settledRead(dir, "a.txt");
    const never = () => new Promise<null>(() => {});
    const limit = { floorMs: 50, multiple: 1 };
    const stalled = await certifyEnd(step(dir, { options: { hashFile: never, limit } }));
    expect(stalled.certify("a.txt", a)).toBeUndefined();
    expect(stalled.notes).toEqual([
      expect.stringMatching(/^no end reads: hashing the checkout passed its limit of 0\.1 s/),
    ]);
    const failing = async (): Promise<null> => {
      throw new Error("EIO");
    };
    const failed = await certifyEnd(step(dir, { options: { hashFile: failing } }));
    expect(failed.certify("a.txt", a)).toBeUndefined();
    expect(failed.notes).toEqual(["no end reads: hashing the checkout failed (EIO)"]);
  });

  it("cancels every read, with a note, when the wall clock moved apart from elapsed time (review 0.1.803-r2 N3)", async () => {
    const dir = root({ "a.txt": "a" });
    const a = settledRead(dir, "a.txt");
    const stepped = await certifyEnd(step(dir, clocks(dir, "a.txt", -(SETTLED_MS + 500))));
    expect(stepped.certify("a.txt", a)).toBeUndefined();
    expect(stepped.notes).toEqual([
      "the system clock moved 2.5 s apart from elapsed time during the command, so no file read is certified by its times",
    ]);
    const within = await certifyEnd(step(dir, clocks(dir, "a.txt", SETTLED_MS)));
    expect(within.certify("a.txt", a)).toBe(blob("a"));
  });

  it("names a test settle time below the default in a note, once (review 0.1.803-r2 N4)", async () => {
    const dir = root({ "a.txt": "a" });
    const notes = async (value: string | undefined) =>
      (
        await certifyEnd(
          step(dir, { env: value === undefined ? {} : { SQUEAL_TEST_SETTLED_MS: value } }),
        )
      ).notes;
    expect(await notes("-Infinity")).toEqual([
      "SQUEAL_TEST_SETTLED_MS=-Infinity is set, which is for Squeal's own tests: it takes a file read as unchanged sooner than 2000 ms after the file last changed; unset it in CI",
    ]);
    expect(await notes("50")).toHaveLength(1);
    for (const value of [undefined, "", "soon", "2000", "5000"]) {
      expect(await notes(value), String(value)).toEqual([]);
    }
  });
});
