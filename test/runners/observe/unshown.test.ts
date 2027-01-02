import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

// Row 032-1424: a listing of a folder that the run also wrote is in no field. A test that leaves a
// folder from `mkdtemp` there finds it in the next run.
describe("observedInputs: made-up folders beside which the test saw nothing unsaid", {
  timeout: 60_000,
}, () => {
  const make = 'const d = fs.mkdtempSync("out/in/t-"); fs.writeFileSync(`${d}/f`, "x");';
  const again = 'fs.mkdirSync("out/in", { recursive: true });';
  const above = 'fs.mkdirSync("out", { recursive: true });';
  const child = (code: string) =>
    `execFileSync(process.execPath, ["-e", ${JSON.stringify(`require("fs").${code}`)}]);`;
  /** Copies `linking`, which has a link to the folder around it, without what `but` names. */
  const copyBy = (but: string) =>
    `${make} fs.cpSync("linking", d + "/c", { recursive: true, dereference: true, filter: (from) => !/${but}/.test(from) });`;
  it.each([
    [make, true],
    [`${again}${make}`, true],
    [`${again}${make} fs.readdirSync(d);`, true],
    [`${again}${make} fs.mkdtempSync(d + "/u-"); fs.readdirSync(d);`, true],
    [`${make} fs.readdirSync("src"); fs.readFileSync("src/a"); fs.statSync("src");`, true],
    // At the folder around it or above it.
    [`${make} fs.readdirSync("out/in");`, undefined],
    [`${again}${make} fs.readdirSync("out");`, undefined],
    [`${make} fs.readdirSync(".");`, undefined],
    [`${make} fs.readdirSync(".", { recursive: true });`, undefined],
    ['const d = fs.mkdtempSync("t-"); fs.readdirSync(".");', undefined],
    [`${again}${make} fs.readdirSync("out/in");`, undefined],
    [`${again} fs.readdirSync("out/in"); ${make}`, undefined],
    [`${again}${make} await fs.promises.readdir("out/in");`, undefined],
    [`${again}${make} fs.opendirSync("out/in").closeSync();`, undefined],
    [`${again}${make} fs.globSync("out/in/*");`, undefined],
    [`${above}${make} fs.readdirSync("out", { recursive: true });`, undefined],
    [`${again}${make} await new Promise((r) => fs.glob("out/in/*", r));`, undefined],
    [`${again}${make} for await (const _ of fs.promises.glob("out/in/*"));`, undefined],
    [`${again}${make} fs.readdirSync(Buffer.from("out/in"));`, undefined],
    [`${again}${make} process.chdir("out"); fs.readdirSync("in"); process.chdir("..");`, undefined],
    [`${again}${make} fs.readdirSync("link");`, undefined],
    // The names come to the test by another folder.
    [`${make} fs.cpSync("out/in", "copy", { recursive: true });`, undefined],
    [`${make} await fs.promises.cp("out", "copy", { recursive: true });`, undefined],
    [`${make} fs.renameSync("out/in", "moved"); fs.renameSync("moved", "out/in");`, undefined],
    [`${make} fs.watch("out/in").close();`, undefined],
    [`${make} fs.cpSync("link", "copy", { recursive: true, dereference: true });`, undefined],
    // Its times and its number of links change with each name in it.
    [`${make} fs.statSync("out/in");`, undefined],
    [`fs.statSync("out/in"); ${make}`, undefined],
    [`fs.existsSync("out/in"); fs.statSync("out/in"); ${make}`, undefined],
    [`${make} fs.lstatSync("out/in", { bigint: true });`, undefined],
    [`${make} await new Promise((r) => fs.stat("out/in", r));`, undefined],
    [`${make} await new Promise((r) => fs.lstat("out/in", r));`, undefined],
    [`${make} await fs.promises.stat("out/in");`, undefined],
    [`${make} await fs.promises.lstat("out/in");`, undefined],
    [
      `${make} const h = await fs.promises.open("out/in"); await h.stat(); await h.close();`,
      undefined,
    ],
    [`${make} const h = fs.openSync("out/in"); fs.fstatSync(h); fs.closeSync(h);`, undefined],
    [
      `${make} const h = fs.openSync("out/in"); await new Promise((r) => fs.fstat(h, r));`,
      undefined,
    ],
    [`fs.existsSync("link"); fs.statSync("link"); ${make}`, undefined],
    [`process.chdir("out/in"); fs.statSync("."); process.chdir("../.."); ${make}`, undefined],
    [
      'const d = fs.mkdtempSync("t-"); fs.writeFileSync(`${d}/f`, "x"); fs.statSync(".");',
      undefined,
    ],
    // Whether it is there says no more, and no other folder has a link or a time of it.
    [`${make} fs.existsSync("out/in"); fs.accessSync("out/in");`, true],
    [`${make} fs.statSync(d); fs.statSync(d + "/f"); fs.fstatSync(fs.openSync(d));`, true],
    [`${make} fs.statSync("out");`, undefined],
    [`${make} fs.statSync(".");`, undefined],
    [`${make} fs.mkdtempSync(d + "/u-"); fs.statSync(d);`, true],
    // Node asks for its own use, and the test gets no result.
    [`${make} await new Promise((r) => fs.realpath(d, r));`, true],
    [`${make} await fs.promises.cp("src/a", d + "/a");`, true],
    [`${make} await new Promise((r) => fs.cp("src/a", d + "/a", {}, r));`, true],
    // The row has each name and file that a copied folder brings (`copied.test.ts`).
    [`${make} fs.cpSync("src", d + "/b", { recursive: true });`, true],
    [`${make} await fs.promises.cp("src", d, { recursive: true });`, true],
    [`${make} await new Promise((r) => fs.cp("src", d + "/b", { recursive: true }, r));`, true],
    [`${make} fs.cpSync("src", d + "/b", { recursive: true, filter: () => true });`, true],
    [`${make} fs.cpSync("linked/", d + "/b", { recursive: true, dereference: true });`, true],
    // With a `filter` Node asks by `fs` itself, also for what a link in the folder leads to.
    [`${make} fs.cpSync("out", "src/c", { recursive: true, filter: () => true });`, undefined],
    [copyBy("t-"), undefined],
    [copyBy("in$"), true],
    [`fs.cpSync("src", "src2", { recursive: true }); ${make}`, undefined],
    [`${make} fs.cpSync("out", "copy", { recursive: true });`, undefined],
    [
      `${make} fs.symlinkSync("../..", d + "/l"); fs.cpSync(d, "out/c", { recursive: true, dereference: true, filter: () => false });`,
      undefined,
    ],
    [
      `${make} fs.mkdirSync(d + "/a/b", { recursive: true }); fs.cpSync(d + "/a", d + "/c", { recursive: true });`,
      true,
    ],
    [`${make} await fs.openAsBlob("src/a");`, true],
    // And for the test.
    [`${make} await promisify(fs.stat)("out/in");`, undefined],
    [
      `${make} setImmediate(fs.stat, "out/in", () => {}); await promisify(setTimeout)(9);`,
      undefined,
    ],
    [`${make} ["out/in"].forEach((f) => fs.statSync(f)); ["out/in"].map(fs.statSync);`, undefined],
    // Both names of one folder.
    [
      'const d = fs.mkdtempSync("link/t-"); fs.writeFileSync(`${d}/f`, "x"); fs.statSync("out/in");',
      undefined,
    ],
    // `node_modules` is in no row, and can have a link to the folder or hold the name (032-1437).
    [`${make} fs.readdirSync("node_modules/out");`, undefined],
    [`${make} fs.opendirSync("node_modules/out").closeSync();`, undefined],
    [`${make} fs.statSync("node_modules/out");`, undefined],
    [`${make} fs.fstatSync(fs.openSync("node_modules/out"));`, undefined],
    [
      `${make} try { fs.cpSync("node_modules/out/", d + "/c", { recursive: true, filter: () => false }); } catch {}`,
      undefined,
    ],
    [`${make} fs.writeFileSync("node_modules/.cache/last", d);`, undefined],
    [`${make} fs.closeSync(fs.openSync("node_modules/.cache/last", "w"));`, undefined],
    [`${make} await fs.promises.writeFile("node_modules/.cache/last", d);`, undefined],
    [`${make} fs.mkdirSync("node_modules/.cache/" + d.slice(7));`, undefined],
    [`${make} fs.renameSync(d + "/f", "node_modules/.cache/last");`, undefined],
    [`fs.readFileSync("node_modules/p/index.js"); fs.readdirSync("node_modules/p"); ${make}`, true],
    [
      `${make} fs.statSync("node_modules/p"); fs.cpSync("node_modules/p", d + "/p", { recursive: true });`,
      true,
    ],
    // What the run leaves elsewhere can hold the name, and the next run can look there first.
    [`${make} fs.symlinkSync(d, "latest");`, undefined],
    [
      `${make} fs.symlinkSync("in/" + d.slice(7), "out/latest"); fs.readlinkSync("out/latest");`,
      undefined,
    ],
    [`fs.readlinkSync("link"); ${make}`, undefined],
    [`${make} fs.writeFileSync("latest.txt", d);`, undefined],
    [`${make} fs.appendFileSync("latest.txt", d);`, undefined],
    [`${make} await new Promise((r) => new fs.WriteStream("latest.txt").end(d, r));`, undefined],
    [`${make} await fs.promises.writeFile("latest.txt", d);`, undefined],
    [
      `${make} const h = fs.openSync("latest.txt", "w"); fs.writeSync(h, d); fs.closeSync(h);`,
      undefined,
    ],
    [
      `const h = await fs.promises.open("latest.txt", "w"); ${make} await h.write(d); await h.close();`,
      undefined,
    ],
    [
      `const s = fs.createWriteStream("latest.txt"); ${make} await new Promise((r) => s.end(d, r));`,
      undefined,
    ],
    [
      `let go; const name = new Promise((r) => { go = r; }); const w = fs.promises.writeFile("latest.txt", (async function* () { yield await name; })()); ${make} go(d); await w;`,
      undefined,
    ],
    [
      `const b = Buffer.alloc(13); const w = fs.promises.writeFile("latest.txt", b); ${make} b.write(d); await w;`,
      undefined,
    ],
    [`${make} fs.mkdirSync("seen/" + d, { recursive: true });`, undefined],
    [`${make} fs.cpSync(d, "copy", { recursive: true });`, undefined],
    [`${make} fs.renameSync(d, "out/b");`, undefined],
    [`${make} fs.linkSync(d + "/f", "out/b");`, undefined],
    [`fs.renameSync("out/in", "moved"); fs.mkdirSync("out/in"); ${make}`, undefined],
    [
      'const id = randomUUID(); fs.writeFileSync("latest.txt", id); const d = `out/in/${id}`; fs.mkdirSync(d); fs.writeFileSync(`${d}/f`, "x");',
      undefined,
    ],
    // Also before there was a name: the next run finds it, and can fail there.
    [`fs.writeFileSync("a", "x"); ${make}`, undefined],
    [`fs.mkdirSync("new/er", { recursive: true }); ${make}`, undefined],
    ...[
      'fs.mkdirSync("out/new", { mode: 0o700 });',
      'await fs.promises.mkdir("out/new", { mode: 0o700 });',
      'await new Promise((r) => fs.mkdir("out/new", { mode: 0o700 }, r));',
      'fs.mkdirSync("out/new", { mode: 0o700, recursive: true });',
      'fs.mkdirSync("out/new"); fs.mkdirSync("out/new", { recursive: true });',
    ].map((made): [string, undefined] => [
      `${made} const d = fs.mkdtempSync("out/new/t-"); fs.writeFileSync(d + "/f", "x");`,
      undefined,
    ]),
    // It stays in the folder, or makes nothing.
    [`${make} fs.mkdirSync("src", { recursive: true });`, true],
    [
      `${make} fs.symlinkSync("f", d + "/l"); fs.readlinkSync(d + "/l"); fs.renameSync(d + "/l", d + "/m");`,
      true,
    ],
    [`${make} fs.cpSync(d + "/f", d + "/g"); fs.chmodSync(d + "/g", 0o600);`, true],
    [`${make} fs.utimesSync(d, 1, 1); fs.rmSync(d + "/f"); fs.writeFileSync(d + "/f", "");`, true],
    [
      'const d = `out/in/${randomUUID()}`; fs.mkdirSync(d); fs.writeFileSync(`${d}/f`, "x"); fs.readdirSync(d);',
      true,
    ],
    [`${make} fs.symlinkSync("../../../src/a", d + "/l"); fs.readFileSync(d + "/l");`, true],
    // A link in it leads out of it.
    [
      `${make} fs.symlinkSync("../../../latest.txt", d + "/l"); fs.writeFileSync(d + "/l", d);`,
      undefined,
    ],
    [
      `${make} fs.symlinkSync("../..", d + "/up"); fs.mkdirSync(d + "/up/a/b", { recursive: true });`,
      undefined,
    ],
    // That it was not there says nothing of who makes it.
    [`${make} fs.statSync("seen", { throwIfNoEntry: false }); fs.mkdirSync("seen");`, undefined],
    [`${make} fs.symlinkSync("..", d + "/up"); fs.writeFileSync(d + "/up/b", d);`, undefined],
    [`${make} fs.symlinkSync("..", d + "/up"); fs.readdirSync(d + "/up");`, undefined],
    [`${make} fs.symlinkSync("..", d + "/up"); fs.statSync(d + "/up");`, undefined],
    // Nobody knows what these looked at, also if one of them says so.
    [`${make} ${child('readdirSync("out/in")')}`, undefined],
    [`${make} ${child('existsSync("x")')}`, undefined],
    [`${make} execFileSync("ls", ["out/in"]);`, undefined],
    [`${make} execSync("true");`, undefined],
    [`${make} spawnSync("true");`, undefined],
    [`${make} await new Promise((r) => exec("true", r));`, undefined],
    [`${make} await new Worker("1", { eval: true }).terminate();`, undefined],
    [`${make} await new Worker("1", { eval: true, env: SHARE_ENV }).terminate();`, undefined],
  ])("%s", (body, unshown) => {
    const seen = observe(
      {
        "main.mjs": `import fs from "node:fs"; import { exec, execFileSync, execSync, spawnSync } from "node:child_process"; import { randomUUID } from "node:crypto"; import { promisify } from "node:util"; import { SHARE_ENV, Worker } from "node:worker_threads"; ${body} fs.existsSync(d + "/f"); process.stdout.write(d);`,
        "out/in/old": "x",
        "src/a": "1",
        "node_modules/p/index.js": "",
        "node_modules/.cache/old": "",
      },
      "main.mjs",
      {
        links: {
          link: "out/in",
          linked: "src",
          "linking/in": "../out/in",
          "node_modules/out": "../out/in",
        },
      },
    );
    expect(seen.inputs[0]?.temporary).toContain(seen.stdout);
    expect(seen.inputs[0]?.unshown).toBe(unshown);
  });

  it("is not there without such a folder", () => {
    const seen = observe({
      "main.mjs": 'import fs from "node:fs"; fs.mkdirSync("out"); fs.existsSync("out/f");',
    });
    expect(seen.inputs[0]).not.toHaveProperty("unshown");
  });
});
