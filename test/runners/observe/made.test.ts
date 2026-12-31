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
    'await fs.promises.mkdir("new");',
    'await fs.promises.mkdir("new", { recursive: true });',
    'await new Promise((r) => fs.mkdir("new", r));',
    'await new Promise((r) => fs.mkdir("new", { recursive: true }, r));',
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
});
