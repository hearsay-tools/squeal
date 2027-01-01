import { describe, expect, it } from "vitest";
import { observe, VITEST_STATE } from "./helpers.js";

/** `body` as the test, in a worktree that holds `old/f`. What the report says is new. */
function made(body: readonly string[], files: Readonly<Record<string, string>> = {}) {
  const seen = observe({
    "old/f": "x",
    ...files,
    "main.mjs": [
      'import * as fs from "node:fs";',
      'import { execFileSync } from "node:child_process";',
      'import { promisify } from "node:util";',
      'import { createRequire } from "node:module";',
      'import { Worker } from "node:worker_threads";',
      "const require = createRequire(import.meta.url);",
      "const node = (code) => execFileSync(process.execPath, ['-e', code]);",
      ...body,
    ].join("\n"),
  });
  return seen.inputs[0]?.made;
}

// Row 032-1308: a run elsewhere can say of a folder that it was not there before, whatever its name.
describe("observedInputs: folders that the test's own `mkdir` made", { timeout: 60_000 }, () => {
  it.each([
    'fs.mkdirSync("new");',
    'fs.mkdirSync("new", { recursive: true });',
    'fs.mkdirSync("new", 0o755);',
    'await new Promise((r) => fs.mkdir("new", r));',
    'await new Promise((r) => fs.mkdir("new", { recursive: true }, r));',
    'await promisify(fs.mkdir)("new", { recursive: true });',
    // Row 032-1329: a promise too, however the test came by the call.
    'await fs.promises.mkdir("new");',
    'await fs.promises.mkdir("new", null);',
    'await fs.promises.mkdir("new", { recursive: true });',
    'await fs.promises.mkdir("new", { recursive: true }).then(() => 1);',
    'await (await import("node:fs/promises")).mkdir("new");',
    'const { mkdir } = await import("fs/promises"); await mkdir("new", { recursive: true });',
    'const { mkdir } = require("fs/promises"); await mkdir("new");',
    'const { mkdir } = require("node:fs").promises; await mkdir("new");',
    'const made = fs.promises.mkdir("new"); await new Promise((r) => setTimeout(r, 50)); await made;',
    // The test has its own `fs.mkdir`. This is another call.
    'fs.default.mkdir = () => {}; await fs.promises.mkdir("new");',
    // Two at once: one of them made it.
    'const o = { recursive: true }; await Promise.all([1, 2, 3].map(() => fs.promises.mkdir("new", o)));',
    'await Promise.allSettled([fs.promises.mkdir("new"), fs.promises.mkdir("new")]);',
    'const o = { recursive: true }; await Promise.all([1, 2].map(() => promisify(fs.mkdir)("new", o)));',
    // Looked for and not there, before anything else can have taken it away.
    'if (!fs.existsSync("new")) fs.mkdirSync("new");',
    // The run's own folder, once more.
    'fs.mkdirSync("new"); fs.rmSync("new", { recursive: true }); fs.mkdirSync("new");',
    // A process of the test that comes after it.
    "fs.mkdirSync('new'); node('fs.writeFileSync(\"new/g\", \"\")');",
    // One that came before and has nothing to do with it.
    "node('fs.readFileSync(\"old/f\")'); fs.mkdirSync('new');",
  ])("new: %s", (make) => {
    expect(made([make, 'fs.existsSync("new/f");'])).toEqual(["new"]);
  });

  // Row 032-1329: the recorder is the first that Node loads, so nobody has the call before it.
  it("one by a call that a file loaded before the test took apart", () => {
    const files = {
      "pre.cjs": 'globalThis.taken = require("node:fs/promises").mkdir;',
      "main.mjs":
        'await globalThis.taken("new"); process.getBuiltinModule("fs").existsSync("new/f");',
    };
    const seen = observe(files, "main.mjs", { inherited: "--require ./pre.cjs" });
    expect(seen.inputs[0]?.made).toEqual(["new"]);
  });

  it("each folder of a recursive one that was missing, and no other", () => {
    const body = [
      'fs.mkdirSync("old/a/b", { recursive: true });',
      'fs.mkdirSync("old/a/c/d", { recursive: true });',
      'fs.existsSync("old/a/b/f");',
      'fs.existsSync("old/a/c/d/f");',
    ];
    const all = ["old/a", "old/a/b", "old/a/c", "old/a/c/d"];
    expect(made(body)).toEqual(all);
    expect(
      made(body.map((line) => line.replace("fs.mkdirSync", "await fs.promises.mkdir"))),
    ).toEqual(all);
  });

  it.each([
    ["stood", 'fs.mkdirSync("old", { recursive: true });'],
    ["failed", 'try { fs.mkdirSync("old"); } catch {}'],
    ["failed, a promise", 'await fs.promises.mkdir("old").catch(() => {});'],
    ["failed, a callback", 'await new Promise((r) => fs.mkdir("old", () => r()));'],
    ["removed", 'fs.rmSync("old", { recursive: true }); fs.mkdirSync("old");'],
    [
      "removed after a read",
      'fs.readFileSync("old/f"); fs.rmSync("old", { recursive: true }); fs.mkdirSync("old");',
    ],
    [
      "removed, a promise",
      'await fs.promises.rm("old", { recursive: true }); await fs.promises.mkdir("old");',
    ],
    [
      "stood, and was removed after a first call",
      'const o = { recursive: true }; await fs.promises.mkdir("old", o); fs.rmSync("old", o); await fs.promises.mkdir("old", o);',
    ],
    [
      "stood for a first call, and was removed by a program",
      'const o = { recursive: true }; await fs.promises.mkdir("old", o); execFileSync("rm", ["-r", "old"]); await fs.promises.mkdir("old", o);',
    ],
    ["moved away", 'fs.renameSync("old", "gone"); fs.mkdirSync("old", { recursive: true });'],
    [
      "removed by a program after a look",
      'fs.readFileSync("old/f"); execFileSync("rm", ["-r", "old"]); fs.mkdirSync("old");',
    ],
    [
      "removed by a process of the test that read it",
      "node('fs.readFileSync(\"old/f\"); fs.rmSync(\"old\", { recursive: true })'); fs.mkdirSync('old');",
    ],
    ["made by a program", 'execFileSync("mkdir", ["old/new"]);'],
    ["made by a process of the test", "node('fs.mkdirSync(\"old/new\")');"],
    [
      "made by a thread of the test",
      "await new Promise((r) => new Worker(\"require('fs').promises.mkdir('old/new')\", { eval: true }).on(\"exit\", r));",
    ],
  ])("not one that %s", (_, make) => {
    const body = [make, 'fs.existsSync("old/none");', 'fs.existsSync("old/new/none");'];
    expect(made(body)).toBeUndefined();
  });

  // Only the options say if it can have been there, and a look at them is the test's.
  it.each([
    'fs.mkdirSync("new", { mode: 0o755 });',
    'fs.mkdirSync("new", {});',
    'await fs.promises.mkdir("new", {});',
    'await new Promise((r) => fs.mkdir("new", { recursive: false }, r));',
  ])("not told: %s", (make) => {
    expect(made([make, 'fs.existsSync("new/f");'])).toBeUndefined();
  });

  it("not one that a link leads to", () => {
    const body = ['fs.symlinkSync("old", "link");', 'fs.mkdirSync("link/new");'];
    expect(made([...body, 'fs.existsSync("link/new/f");'])).toBeUndefined();
  });

  // `..` goes up from where the link leads, so the name of the folder says another one.
  const calls = {
    sync: (p: string, o = "") => `fs.mkdirSync(${p}${o});`,
    callback: (p: string, o = "") => `await new Promise((r) => fs.mkdir(${p}${o}, r));`,
    promise: (p: string, o = "") => `await fs.promises.mkdir(${p}${o});`,
  };
  describe.each(Object.entries(calls))("a path with `..`, %s", (_, call) => {
    it.each([
      '"link/../old"',
      'Buffer.from("link/../old")',
      '"old/../link/../old"',
      '"./link/.././old"',
      "`${process.cwd()}/link/../old`",
    ])("not behind a link: %s", (p) => {
      for (const options of ["", ", { recursive: true }"]) {
        const body = [
          'fs.symlinkSync("tree/in", "link");',
          call(p, options),
          'if (!fs.statSync("tree/old").isDirectory()) throw new Error("not there");',
          'fs.existsSync("old/g");',
        ];
        expect(made(body, { "tree/in/f": "x" })).toBeUndefined();
      }
    });

    it("not by bytes that are no text", () => {
      const p = "Buffer.from([0x62, 0xff])";
      expect(made([call(p), 'fs.existsSync("b\\ufffd/f");'])).toBeUndefined();
    });

    it("by bytes with a `toString` of the test, which never runs", () => {
      const p = 'Object.assign(Buffer.from("new"), { toString: () => "old" })';
      expect(made([call(p), 'fs.existsSync("new/f");'])).toEqual(["new"]);
    });

    it.each(['"old/../new"', "`${process.cwd()}/old/../new`", '"old/./..//new"'])(
      "without a link it is as good as the short one: %s",
      (p) => {
        expect(made([call(p), 'fs.existsSync("new/f");'])).toEqual(["new"]);
      },
    );
  });

  it("not one that another test file of the run used too", () => {
    const run = (other: string) =>
      observe(
        {
          "main.mjs": [
            VITEST_STATE,
            'import * as fs from "node:fs";',
            "const { filepath } = globalThis.__vitest_worker__;",
            'fs.mkdirSync("t/new", { recursive: true });',
            'fs.existsSync("t/new/f");',
            'globalThis.__vitest_worker__.filepath = filepath.replace("test.ts", "other.ts");',
            other,
          ].join("\n"),
        },
        "main.mjs",
        { viaVitest: true },
      ).inputs[0]?.made;
    expect(run("")).toEqual(["t", "t/new"]);
    // Beside it, in a folder that both use.
    expect(run('fs.writeFileSync("t/g", "");')).toEqual(["t/new"]);
    expect(run('fs.writeFileSync("t/new/f", "");')).toBeUndefined();
    expect(run('fs.readdirSync("t/new");')).toBeUndefined();
  });

  it("the call gives what it gives without the recorder", () => {
    const main = [
      'import * as fs from "node:fs";',
      "const said = [];",
      'const failed = (e) => e.code + " " + e.message;',
      "const cb = (...args) => new Promise((r) => fs.mkdir(...args, (...a) => r(a.map((v) => (v instanceof Error ? failed(v) : v)))));",
      'said.push(fs.mkdirSync("a/b", { recursive: true }), fs.mkdirSync("a/b", { recursive: true }), fs.mkdirSync("c"));',
      'try { fs.mkdirSync("c"); } catch (e) { said.push(failed(e)); }',
      "try { fs.mkdirSync(); } catch (e) { said.push(failed(e)); }",
      'said.push(await cb("d/e", { recursive: true }), await cb("d"), await cb("f"));',
      'said.push(await fs.promises.mkdir("g/h", { recursive: true }), await fs.promises.mkdir("g").catch(failed));',
      'try { fs.mkdir("i"); } catch (e) { said.push(failed(e)); }',
      "process.stdout.write(JSON.stringify(said).replaceAll(process.cwd(), ''));",
    ].join("\n");
    const files = { "main.mjs": main };
    expect(observe(files).stdout).toBe(observe(files, "main.mjs", { off: true }).stdout);
  });

  // Each `log` ends as without the recorder: the order, the errors nobody handles, the reads.
  it.each([
    ...[
      ["a path that is none, by its text", '"bad\\0/../new"'],
      ["a path that is none, in bytes", 'Buffer.from("bad\\0/../new")'],
      ["a mode with code of its own", '"new", { mode: { valueOf: () => log.push("valueOf") } }'],
      ["a mode that is no number", '"new", { mode: 1n }'],
      [
        "options that inherit from others",
        '"new", Object.create({ get recursive() { log.push("getter"); return 1; } })',
      ],
      ["options that inherit from a proxy", '"new", Object.create(new Proxy({}, traps))'],
      [
        "options that inherit from a proxy further up",
        '"new", Object.create(Object.create(new Proxy({}, traps)))',
      ],
    ].map(([what, args]) => [
      what as string,
      `const traps = new Proxy({}, { get: (_, trap) => { log.push(trap); } }); fs.promises.mkdir(${args}).catch((e) => log.push(e.code)); tick();`,
    ]),
    [
      "a mode that is none",
      'fs.promises.mkdir("new", { mode: -1 }).catch((e) => log.push(e.code)); tick();',
    ],
    [
      "options that are none",
      'fs.promises.mkdir("new", { recursive: 1 }).catch((e) => log.push(e.code)); tick();',
    ],
    ["a failure that nobody awaits", 'fs.promises.mkdir("old");'],
    ["a failure in a new folder that nobody awaits", 'fs.promises.mkdir("new/a");'],
    [
      "a failure in a new folder",
      'await fs.promises.mkdir("new/a").catch((e) => log.push({ ...e }, e.message, String(e)));',
    ],
    ["a function for options", 'log.push(await fs.promises.mkdir("new", () => log.push("run")));'],
    [
      "a number for options",
      'log.push(await fs.promises.mkdir("new", 0o700), fs.statSync("new").mode);',
    ],
    [
      "a mock of both calls",
      "for (const o of [fs.default, fs.promises]) { const real = o.mkdir; o.mkdir = (...a) => { log.push('mock'); return real.apply(o, a); }; }" +
        " await fs.promises.mkdir('new'); await fs.promises.mkdir('new').catch(failed);",
    ],
    [
      "the kind of the promise",
      'const p = fs.promises.mkdir("new"); log.push(p instanceof Promise, p.constructor === Promise); await p;',
    ],
    ["a failure that is awaited", 'await fs.promises.mkdir("old").catch((e) => log.push(e.code));'],
    [
      "a success",
      'log.push(await fs.promises.mkdir("a/b", { recursive: true })); fs.existsSync("a/b/f");',
    ],
    ["the reads of its options", "for (const call of CALLS) await call(counted());"],
    ["options that answer once", "for (const call of CALLS) await call(once());"],
    [
      "options that see each look",
      "const seen = (what) => (o, name) => (log.push(what, String(name)), Reflect[what](o, name));" +
        " const traps = Object.fromEntries(['get', 'has', 'getOwnPropertyDescriptor'].map((t) => [t, seen(t)]));" +
        " for (const call of CALLS) await call(new Proxy({ recursive: true }, traps));",
    ],
    [
      "options of a class",
      "class Options { get recursive() { log.push('recursive'); return true; } }; for (const call of CALLS) await call(new Options());",
    ],
  ])("the test sees no difference: %s", (_, body) => {
    const main = [
      'import * as fs from "node:fs";',
      'import { promisify } from "node:util";',
      "const log = [];",
      'const tick = () => queueMicrotask(() => log.push("tick"));',
      'process.on("unhandledRejection", (e) => log.push("unhandled " + e.code));',
      "const failed = (e) => log.push(e.code);",
      "let n = 0;",
      "const CALLS = [",
      "  (o) => { try { log.push(fs.mkdirSync('s' + n++ + '/d', o)); } catch (e) { failed(e); } },",
      "  (o) => fs.promises.mkdir('p' + n++ + '/d', o).then((v) => log.push(v), failed),",
      "  (o) => promisify(fs.mkdir)('y' + n++ + '/d', o).then((v) => log.push(v), failed),",
      "  (o) => new Promise((r) => { try { fs.mkdir('c' + n++ + '/d', o, (e, v) => r(log.push(e?.code ?? v))); } catch (e) { r(failed(e)); } }),",
      "];",
      'const counted = () => ({ get recursive() { log.push("recursive"); return true; }, get mode() { log.push("mode"); } });',
      "const once = () => { let first = true; return { get recursive() { const was = first; first = false; return was; } }; };",
      body,
      "await new Promise((r) => setTimeout(r, 50));",
      "process.stdout.write(JSON.stringify(log).replaceAll(process.cwd(), ''));",
    ].join("\n");
    const files = { "main.mjs": main, "old/f": "" };
    const plain = observe(files, "main.mjs", { off: true }).stdout;
    expect(plain).not.toBe("[]");
    expect(observe(files).stdout).toBe(plain);
  });
});
