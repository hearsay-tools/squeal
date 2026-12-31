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

  it("each folder of a recursive one that was missing, and no other", () => {
    const body = [
      'fs.mkdirSync("old/a/b", { recursive: true });',
      'fs.mkdirSync("old/a/c/d", { recursive: true });',
      'fs.existsSync("old/a/b/f");',
      'fs.existsSync("old/a/c/d/f");',
    ];
    expect(made(body)).toEqual(["old/a", "old/a/b", "old/a/c", "old/a/c/d"]);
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
  ])("not one that %s", (_, make) => {
    const body = [make, 'fs.existsSync("old/none");', 'fs.existsSync("old/new/none");'];
    expect(made(body)).toBeUndefined();
  });

  // Only the options say if it can have been there, and a look at them is the test's. So is a
  // promise: nothing shows its end without a trace in the test.
  it.each([
    'fs.mkdirSync("new", { mode: 0o755 });',
    'fs.mkdirSync("new", {});',
    'await fs.promises.mkdir("new");',
    'await fs.promises.mkdir("new", { recursive: true });',
    'await new Promise((r) => fs.mkdir("new", { recursive: false }, r));',
  ])("not told: %s", (make) => {
    expect(made([make, 'fs.existsSync("new/f");'])).toBeUndefined();
  });

  it("not one that a link leads to", () => {
    const body = ['fs.symlinkSync("old", "link");', 'fs.mkdirSync("link/new");'];
    expect(made([...body, 'fs.existsSync("link/new/f");'])).toBeUndefined();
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
    [
      "a mode that is none",
      'fs.promises.mkdir("new", { mode: -1 }).catch((e) => log.push(e.code)); tick();',
    ],
    [
      "options that are none",
      'fs.promises.mkdir("new", { recursive: 1 }).catch((e) => log.push(e.code)); tick();',
    ],
    ["a failure that nobody awaits", 'fs.promises.mkdir("old");'],
    ["a failure that is awaited", 'await fs.promises.mkdir("old").catch((e) => log.push(e.code));'],
    [
      "a success",
      'log.push(await fs.promises.mkdir("a/b", { recursive: true })); fs.existsSync("a/b/f");',
    ],
    ["the reads of its options", "for (const call of CALLS) await call(counted());"],
    ["options that answer once", "for (const call of CALLS) await call(once());"],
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
