import { execFileSync } from "node:child_process";
import { mkdirSync, rmSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { inputsOfReadsHere, listingsBelowHere } from "../../src/core/ci/inputs.js";
import { initRepo, tempDir, writeFile } from "../hash/git-repo.js";

/*
 * Row 020-20: `inputsOfReads`, the one rule for the inputs of a run-time
 * read beyond its closure, which the daemon's record and the gate's
 * `--parts` both key by. The gate's `inputsOfReadsHere` lists a recursive
 * listing's directories from the files git does not ignore now, as the
 * daemon's keys list them.
 */

const cleanups: (() => void)[] = [];
afterEach(() => {
  for (const cleanup of cleanups.splice(0)) cleanup();
});

function repo(): string {
  const { path, cleanup } = tempDir("squeal-observed-inputs-");
  cleanups.push(cleanup);
  initRepo(path, {
    ".gitignore": "out/\nfixtures/ignored/\n",
    "data/x.txt": "x\n",
    "fixtures/tracked/a.txt": "a\n",
    "fixtures/deleted/b.txt": "b\n",
  });
  return path;
}

describe("listingsBelowHere (row 020-20)", () => {
  it("lists each directory below that holds a file git does not ignore, untracked too, a deleted one not", async () => {
    const root = repo();
    writeFile(root, "fixtures/untracked/c.txt", "c\n");
    writeFile(root, "fixtures/ignored/d.txt", "d\n");
    rmSync(join(root, "fixtures/deleted/b.txt"));

    const below = await listingsBelowHere(root, ["fixtures"]);

    expect(below("fixtures")).toEqual(["fixtures/", "fixtures/tracked/", "fixtures/untracked/"]);
  });

  it("asks git nothing when no listing is recursive", async () => {
    const below = await listingsBelowHere("/nowhere", []);
    expect(below("fixtures")).toEqual(["fixtures/"]);
  });
});

describe("inputsOfReadsHere (row 020-20)", () => {
  it("adds a link's target, a recursive listing's directories below, and leaves out the closure and the run's scratch", async () => {
    const root = repo();
    symlinkSync("data", join(root, "linked"));
    const observed = {
      paths: ["src/a.ts", "linked/x.txt", "out/run.json"],
      directories: ["fixtures"],
      recursive: ["fixtures"],
      written: ["out"],
    };

    const inputs = await inputsOfReadsHere(root, [{ closure: new Set(["src/a.ts"]), observed }]);

    expect([...(inputs[0] ?? [])].sort()).toEqual([
      "data/x.txt",
      "fixtures/",
      "fixtures/deleted/",
      "fixtures/tracked/",
      "linked/x.txt",
    ]);
  });
});

describe("inputsOfReads: tracked files the run rewrote (row 023-47)", () => {
  it("keys a tracked file the run read and rewrote, and leaves out an untracked or ignored one", async () => {
    const root = repo();
    writeFile(root, "data/x.txt", "changed\n");
    writeFile(root, "data/new.txt", "n\n");
    writeFile(root, "out/run.json", "{}\n");
    const observed = {
      paths: ["src/a.ts"],
      directories: [],
      rewritten: ["data/x.txt", "data/new.txt", "out/run.json", "fixtures/deleted/b.txt"],
    };
    rmSync(join(root, "fixtures/deleted/b.txt"));

    const inputs = await inputsOfReadsHere(root, [{ closure: new Set(["src/a.ts"]), observed }]);

    // a tracked file the run removed is still git's: its read moved, so nothing is kept
    expect([...(inputs[0] ?? [])].sort()).toEqual(["data/x.txt", "fixtures/deleted/b.txt"]);
  });

  it("keys a tracked file the run replaced with a directory, and no directory (review 0.1.598 B1)", async () => {
    const root = repo();
    rmSync(join(root, "data/x.txt"));
    mkdirSync(join(root, "data/x.txt"));
    mkdirSync(join(root, "out/scratch"), { recursive: true });
    mkdirSync(join(root, "made"));
    rmSync(join(root, "fixtures/deleted"), { recursive: true });
    // `fixtures/tracked` and the removed `fixtures/deleted` hold tracked files but are no file git tracks
    const observed = {
      paths: [],
      directories: [],
      rewritten: ["data/x.txt", "fixtures/deleted", "fixtures/tracked", "made", "out/scratch"],
    };
    const inputs = await inputsOfReadsHere(root, [{ closure: new Set(), observed }]);
    expect(inputs).toEqual([["data/x.txt"]]);
  });

  it("leaves out a rewritten file the closure holds", async () => {
    const root = repo();
    const observed = { paths: [], directories: [], rewritten: ["data/x.txt"] };
    const inputs = await inputsOfReadsHere(root, [
      { closure: new Set(["data/x.txt"]), observed },
      { closure: new Set(), observed: { paths: [], directories: [] } },
    ]);
    expect(inputs).toEqual([[], []]);
  });
});

/*
 * Row 018-108: `ci export` on a part set whose rewritten paths do not fit
 * one command line (172,820 paths, 18.8 MB, failed with `spawn E2BIG`).
 * Past `fitsPathspecs` git lists every file off the command line; the
 * answer is the one a few paths get.
 */
describe("more paths than one command line holds (row 018-108)", () => {
  /** 2.4 MB of paths below `data/`, none of them a file. */
  const many = Array.from({ length: 24_000 }, (_, i) => `data/${"n".repeat(90)}-${i}.txt`);

  it("keys the same tracked rewritten files from 2 MB of paths as from a few", async () => {
    const root = repo();
    writeFile(root, "data/[x].txt", "glob\n");
    execFileSync("git", ["add", "data/[x].txt"], { cwd: root });
    const few = ["data/x.txt", "data/*.txt", "data/[x].txt", "fixtures/tracked/a.txt"];
    const read = (rewritten: readonly string[]) =>
      inputsOfReadsHere(root, [
        { closure: new Set(), observed: { paths: [], directories: [], rewritten } },
        {
          closure: new Set(["data/x.txt"]),
          observed: { paths: [], directories: [], rewritten: few },
        },
      ]);
    expect(many.join("\0").length).toBeGreaterThan(2 * 1024 * 1024);

    const small = await read(few);
    const large = await read([...many.slice(0, 12_000), ...few, ...many.slice(12_000)]);

    // `data/*.txt` and `[x]` are no glob: each path matches only itself
    const sorted = (inputs: readonly (readonly string[])[]) => inputs.map((i) => [...i].sort());
    // `data/*.txt` and `[x]` are no glob: each path matches only itself
    expect(sorted(small)).toEqual([
      ["data/[x].txt", "data/x.txt", "fixtures/tracked/a.txt"],
      ["data/[x].txt", "fixtures/tracked/a.txt"],
    ]);
    expect(sorted(large)).toEqual(sorted(small));
  });

  it("lists the same directories below 2 MB of recursive listings as below a few", async () => {
    const root = repo();
    writeFile(root, "fixtures/untracked/c.txt", "c\n");
    rmSync(join(root, "fixtures/deleted/b.txt"));
    const few = await listingsBelowHere(root, ["fixtures", "data"]);
    const large = await listingsBelowHere(root, [...many, "fixtures", "data"]);
    for (const directory of ["fixtures", "data", "fixtures/tracked", ""]) {
      expect(large(directory)).toEqual(few(directory));
    }
    expect(large("fixtures")).toEqual(["fixtures/", "fixtures/tracked/", "fixtures/untracked/"]);
  });
});
