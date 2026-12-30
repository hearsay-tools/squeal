import { describe, expect, it } from "vitest";
import { observe, VITEST_STATE } from "./helpers.js";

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

// Row 032-1220: without it a run on another machine cannot say that it made up this name.
describe("observedInputs: a made-up folder that is only written and read back", {
  timeout: 60_000,
}, () => {
  it.each(['fs.mkdtempSync("s-")', "`s-${randomUUID()}`"])("%s", (name) => {
    const seen = observe({
      "main.mjs": [
        'import * as fs from "node:fs";',
        'import { randomUUID } from "node:crypto";',
        `const d = ${name};`,
        'for (const dir of [d, "made"]) {',
        "  fs.mkdirSync(dir, { recursive: true });",
        '  fs.writeFileSync(`${dir}/f`, "x");',
        "  fs.readFileSync(`${dir}/f`);",
        "}",
        "fs.rmSync(d, { recursive: true });",
        "process.stdout.write(d);",
      ].join("\n"),
    });
    const [row] = seen.inputs;
    expect(row?.rewritten).toEqual(expect.arrayContaining(["made/f", `${seen.stdout}/f`]));
    expect(row?.paths).not.toContain(`${seen.stdout}/f`);
    expect(row?.temporary).toEqual([seen.stdout]);
  });
});

describe("observedInputs: names that hold a value of `randomUUID`", { timeout: 60_000 }, () => {
  const run = (make: string) =>
    observe({
      "main.mjs": [
        'import * as fs from "node:fs";',
        'import * as own from "node:crypto";',
        'import { randomUUID } from "node:crypto";',
        `const id = ${make};`,
        "const d = `t/a-${id}`;",
        "fs.mkdirSync(`${d}/b`, { recursive: true });",
        "fs.existsSync(`${d}/b/c`);",
        "fs.existsSync(`none-${id}`);",
        'fs.existsSync("t/12345678-9abc-4def-8123-456789abcdef/c");',
        "process.stdout.write(id);",
      ].join("\n"),
    });

  it.each([
    "randomUUID()",
    "own.randomUUID()",
    "crypto.randomUUID()",
    "globalThis.crypto.randomUUID().toUpperCase()",
    "randomUUID({ disableEntropyCache: true }).slice(0, 8)",
    'randomUUID().replaceAll("-", "")',
  ])("%s", (make) => {
    const seen = run(make);
    const [row] = seen.inputs;
    const d = `t/a-${seen.stdout}`;
    expect(row?.paths).toEqual(expect.arrayContaining([`${d}/b/c`, `none-${seen.stdout}`]));
    expect(row?.temporary).toEqual([`none-${seen.stdout}`, d].sort());
  });

  it.each([
    "String(Date.now())",
    '"12345678-9abc-4def-8123-456789abcdef"',
    "randomUUID().slice(0, 7)",
    'own.randomBytes(8).toString("hex")',
  ])("not %s", (make) => {
    expect(run(make).inputs[0]?.temporary).toBeUndefined();
  });

  // Row 032-1220: one worker runs both, and the second reads what the first made.
  it("not a value that another test file of the same worker got", () => {
    const seen = observe(
      {
        "main.mjs": [
          VITEST_STATE,
          'import * as fs from "node:fs";',
          'import { randomUUID } from "node:crypto";',
          "const { filepath } = globalThis.__vitest_worker__;",
          'globalThis.__vitest_worker__.filepath = filepath.replace("test.ts", "first.ts");',
          "const first = `t/a-${randomUUID()}`;",
          "fs.mkdirSync(first, { recursive: true });",
          'fs.writeFileSync(`${first}/f`, "x");',
          "globalThis.__vitest_worker__.filepath = filepath;",
          "const own = `t/b-${randomUUID()}`;",
          "for (const dir of [first, own]) fs.existsSync(`${dir}/f`);",
          "process.stdout.write(`${first} ${own}`);",
        ].join("\n"),
      },
      "main.mjs",
      { viaVitest: true },
    );
    const [first, own] = seen.stdout.split(" ");
    const [row] = seen.inputs;
    expect(row?.paths).toEqual(expect.arrayContaining([`${first}/f`, `${own}/f`]));
    expect(row?.temporary).toEqual([own]);
  });

  it("not a value that a test put in its place", () => {
    const fixed = '"12345678-9abc-4def-8123-456789abcdef"';
    const make = `(own.default.randomUUID = () => ${fixed}, own.default.randomUUID())`;
    expect(run(make).inputs[0]?.temporary).toBeUndefined();
  });
});
