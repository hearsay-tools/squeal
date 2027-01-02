import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

const IMPORTS =
  'import fs from "node:fs"; import { execFileSync } from "node:child_process"; import { randomUUID } from "node:crypto"; const now = Date.now();';
const run = (body: string) => {
  const seen = observe(
    {
      "main.mjs": `${IMPORTS} ${body} fs.existsSync(d + "/f"); process.stdout.write(d);`,
      "out/in/old": "x",
      "src/a": "1",
    },
    "main.mjs",
    { links: { link: "out/in" } },
  );
  return { row: seen.inputs[0], d: seen.stdout };
};

// Row 032-1424: no later run asks for a name that holds the millisecond in which this one made it.
describe("observedInputs: a new folder with the time of this run in its name", {
  timeout: 60_000,
}, () => {
  it.each([
    "const d = `out/in/run-${now}`; fs.mkdirSync(d);",
    "const d = `out/in/${process.pid}-${now}-x`; fs.mkdirSync(d, { recursive: true });",
    // With a number before it or after it.
    "const d = `out/in/${process.pid}${now}`; fs.mkdirSync(d);",
    "const d = `out/in/${now}0001`; fs.mkdirSync(d);",
    "const d = `out/in/run-${now}`; await fs.promises.mkdir(d);",
    "const d = `out/in/run-${now}`; await fs.promises.mkdir(d, { recursive: true });",
    "const d = `out/in/run-${now}`; await new Promise((r) => fs.mkdir(d, { recursive: true }, r));",
    'fs.mkdirSync("out/in", { recursive: true }); const d = `out/in/run-${now}`; fs.mkdirSync(d);',
  ])("%s", (body) => {
    const { row, d } = run(body);
    expect(row?.temporary).toEqual([d]);
    expect(row?.unshown).toBe(true);
  });

  it("has all that lies in it", () => {
    const { row, d } = run(
      "const d = `out/in/${now}/a/b`; fs.mkdirSync(d, { recursive: true }); fs.writeFileSync(`${d}/g`, d); fs.readdirSync(d);",
    );
    expect(row?.temporary).toEqual([d.slice(0, -4)]);
    expect(row?.unshown).toBe(true);
  });

  it.each([
    // The next run can make each of these again.
    'const d = "out/in/run-1"; fs.mkdirSync(d);',
    "const d = `out/in/${process.pid}`; fs.mkdirSync(d);",
    "const d = `out/in/${Math.floor(now / 1000)}`; fs.mkdirSync(d);",
    'const d = "out/in/1700000000000"; fs.mkdirSync(d);',
    "const d = `out/in/${now - 100_000}`; fs.mkdirSync(d);",
    "const d = `out/in/${now + 100_000}`; fs.mkdirSync(d);",
    "const d = `out/in/${new Date(now).toISOString()}`; fs.mkdirSync(d);",
    // It is no folder that this run surely made.
    "const d = `out/in/run-${now}`; fs.mkdirSync(d, { mode: 0o700 });",
    "const d = `out/in/${now}${'x'.repeat(300)}`; try { fs.mkdirSync(d); } catch {}",
    "const d = `out/in/${now}`;",
    "const d = `out/in/${now}`; fs.writeFileSync(d, now.toString());",
    'const d = `out/in/${now}`; execFileSync("mkdir", [d]); fs.mkdirSync(d, { recursive: true });',
    // The next run finds the folder around it.
    "const d = `out/new/${now}`; fs.mkdirSync(d, { recursive: true });",
    'fs.mkdirSync("out/new"); const d = `out/new/${now}`; fs.mkdirSync(d); fs.rmSync("out/new", { recursive: true }); fs.mkdirSync("out/new");',
  ])("not %s", (body) => {
    expect(run(body).row?.unshown).toBeUndefined();
  });

  const make =
    'const d = `out/in/run-${now}`; fs.mkdirSync(d, { recursive: true }); fs.writeFileSync(`${d}/f`, "x");';
  it.each([
    ['fs.readdirSync("out/in");', undefined],
    ['fs.readdirSync("out", { recursive: true });', undefined],
    ['fs.readdirSync(".", { recursive: true });', undefined],
    ['fs.readdirSync("link");', undefined],
    ['fs.statSync("out/in");', undefined],
    ['fs.globSync("out/in/*");', undefined],
    ['fs.cpSync("out/in", "copy", { recursive: true });', undefined],
    ['fs.symlinkSync("in", "out/latest");', undefined],
    ['fs.writeFileSync("out/latest.txt", now.toString());', undefined],
    ['fs.mkdirSync("out/in/fixed");', undefined],
    ["fs.writeFileSync(`out/in/${now}.log`, '');", undefined],
    ['execFileSync("true");', undefined],
    // With another folder that it leaves, whose name says nothing of this run.
    ['fs.mkdtempSync("out/in/t-"); fs.mkdirSync("out/in/b");', undefined],
    ['fs.existsSync("out/in"); fs.readFileSync("src/a"); fs.readdirSync("src");', true],
    ["fs.readdirSync(d); fs.statSync(d); fs.mkdirSync(d + '/a/b', { recursive: true });", true],
    ['fs.mkdtempSync("out/in/t-"); fs.mkdirSync(`out/in/${randomUUID()}`);', true],
    ["fs.mkdirSync(`out/in/next-${now}`);", true],
  ])("beside it %s", (body, unshown) => {
    for (const both of [
      `${make} ${body}`,
      `const d = \`out/in/run-\${now}\`; ${body} ${make.slice(make.indexOf("fs."))}`,
    ]) {
      if (both.startsWith("const d = `out/in/run-${now}`; fs.readdirSync(d)")) continue;
      expect(run(both).row?.unshown, both).toBe(unshown);
    }
  });
});
