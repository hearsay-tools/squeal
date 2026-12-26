import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

// Row 032-784: a folder with a made-up name is told apart from one that the next run makes again.
describe("observedInputs: folders that `mkdtemp` named", { timeout: 60_000 }, () => {
  it.each([
    'const d = fs.mkdtempSync("s-");',
    'const d = await fs.promises.mkdtemp("s-");',
    'const d = await new Promise((r) => fs.mkdtemp("s-", (_, dir) => r(dir)));',
  ])("%s", (make) => {
    const seen = observe({
      "main.mjs": [
        'import * as fs from "node:fs";',
        make,
        'fs.existsSync(d + "/a");',
        'fs.mkdirSync("made");',
        'fs.existsSync("made/a");',
        "process.stdout.write(d);",
      ].join("\n"),
    });
    const [row] = seen.inputs;
    expect(row?.paths).toEqual(expect.arrayContaining(["made/a", `${seen.stdout}/a`]));
    expect(row?.written).toEqual(["made", seen.stdout].sort());
    expect(row?.temporary).toEqual([seen.stdout]);
  });
});
