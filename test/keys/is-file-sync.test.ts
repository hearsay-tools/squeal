import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { isFileSync, readIfFile } from "../../src/core/keys/files.js";
import type { AbsolutePath } from "../../src/core/types/common.js";

/*
 * Row 011-487, review 011-487-0.1.756 B1: the start's trust rule reads a path
 * the stat cache has not hashed with `isFileSync`, which must agree with the
 * key's own reader, `readIfFile`, on what is a file.
 */
describe("isFileSync agrees with readIfFile", () => {
  const dirs: string[] = [];
  afterEach(() => {
    for (const dir of dirs.splice(0)) rmSync(dir, { recursive: true, force: true });
  });

  const cases: readonly {
    name: string;
    make: (dir: string) => void;
    file: boolean;
    path?: string;
  }[] = [
    { name: "a file", make: (dir) => writeFileSync(join(dir, "x.js"), "x"), file: true },
    { name: "a missing path", make: () => {}, file: false },
    { name: "an empty directory", make: (dir) => mkdirSync(join(dir, "x.js")), file: false },
    {
      name: "a path below a file",
      make: (dir) => writeFileSync(join(dir, "f"), "x"),
      file: false,
      path: "f/x.js",
    },
    {
      name: "a link to a file",
      make: (dir) => {
        writeFileSync(join(dir, "target"), "x");
        symlinkSync(join(dir, "target"), join(dir, "x.js"));
      },
      file: true,
    },
    {
      name: "a link to a directory",
      make: (dir) => {
        mkdirSync(join(dir, "target"));
        symlinkSync(join(dir, "target"), join(dir, "x.js"));
      },
      file: false,
    },
  ];

  it.each(cases)("$name", async ({ make, file, path = "x.js" }) => {
    const dir = mkdtempSync(join(tmpdir(), "is-file-sync-"));
    dirs.push(dir);
    make(dir);
    const at = join(dir, path) as AbsolutePath;
    expect(isFileSync(at)).toBe(file);
    expect((await readIfFile(at)) !== null).toBe(file);
  });
});
