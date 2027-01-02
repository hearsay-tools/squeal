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
    // As many digits, but of no time of this run, and a new folder around one that has it.
    ['fs.mkdirSync("out/in/1700000000000");', undefined],
    ["fs.mkdirSync(`out/new/${now}`, { recursive: true });", undefined],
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

  // A worker that lives on begins each run with a reset (Jest's), and a test can keep a name in it.
  it("not with the time of an earlier run of the same process", () => {
    const again =
      'const reset = globalThis[Symbol.for("squeal.observeReset")]; while (Date.now() === now); reset(); const at = Date.now(); while (Date.now() === at);';
    const old = run(`${again} const d = \`out/in/\${now}\`; fs.mkdirSync(d);`);
    expect(old.row?.made).toEqual([old.d]);
    expect(old.row?.temporary).toBeUndefined();
    const own = run(`${again} const d = \`out/in/\${Date.now()}\`; fs.mkdirSync(d);`);
    expect(own.row?.temporary).toEqual([own.d]);
  });

  // Another run in the same second, minute or hour has the same name.
  it("not with a time rounded to the second, also if the second begins within the run", () => {
    const { row } = run(
      "const end = Math.ceil(Date.now() / 1000) * 1000; while (Date.now() <= end); const d = `out/in/${end}`; fs.mkdirSync(d);",
    );
    expect(row?.made).toHaveLength(1);
    expect(row?.temporary).toBeUndefined();
  });

  // Jest runs `globalSetup` in the process of the tests, and that can keep a time for the next run.
  it("not with a time from before the last call of this process for no test or another one", () => {
    const wait = "const at = Date.now(); while (Date.now() === at);";
    const seen = (stamp: string, before: string) =>
      observe(
        {
          "main.mjs": `import fs from "node:fs"; globalThis.__vitest_worker__ = {}; const t = process.env.VITEST_FILE; const set = (file) => { globalThis.__vitest_worker__.filepath = file; }; ${before} ${wait} set(t); const d = "out/in/" + ${stamp}; fs.mkdirSync(d); fs.writeFileSync(d + "/f", "x"); fs.existsSync(d + "/f"); process.stdout.write(d);`,
          "out/in/old": "x",
        },
        "main.mjs",
        { viaVitest: true },
      );
    const keep = 'const now = Date.now(); fs.writeFileSync("stamp", String(now));';
    for (const before of [keep, `set(t.replace("test.ts", "first.ts")); ${keep}`]) {
      expect(seen("now", before).inputs[0]?.temporary, before).toBeUndefined();
      const own = seen("Date.now()", before);
      expect(own.inputs[0]?.temporary, before).toEqual([own.stdout]);
    }
  });

  // What the test did there before can have left what it finds now.
  it.each([
    "fs.writeFileSync(d, now.toString()); fs.rmSync(d); fs.mkdirSync(d);",
    "fs.writeFileSync(d, now.toString()); fs.rmSync(d); fs.mkdirSync(`${d}/a`, { recursive: true });",
    "fs.writeFileSync(d, now.toString()); fs.rmSync(d); await fs.promises.mkdir(`${d}/a`, { recursive: true });",
  ])("not one that the test had changed before: %s", (body) => {
    const { row } = run(`const d = \`out/in/\${now}\`; ${body}`);
    expect(row?.temporary).toBeUndefined();
    expect(row?.unshown).toBeUndefined();
  });
});
