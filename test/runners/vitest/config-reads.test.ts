import { mkdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { blobHash } from "../../../src/core/hash/blob.js";
import type { AbsolutePath } from "../../../src/core/types/common.js";
import { VitestAdapter } from "../../../src/runners/vitest/adapter.js";
import { ConfigRecorder, callerOf } from "../../../src/runners/vitest/config-reads.js";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { type FixtureProject, openFixture, outcomes, ref, SLOW } from "./helpers.js";

/*
 * Row 032-1360: Vitest loads its configuration once, and runs a global setup
 * once. What they read from the project is an input of every test they are for.
 */

const host = VitestAdapter.host(Date.now());
const cwd = process.cwd();
afterEach(() => process.chdir(cwd));
/**
 * As in a host process: the worktree is the working directory, and nothing of
 * this file is on the stack of a start. The files are older than the start.
 */
const hosted = async (root: string, more: object = {}) => {
  process.chdir(root);
  await new Promise((resolve) => setTimeout(resolve, 50));
  return new Promise<Awaited<ReturnType<typeof createVitestAdapter>>>((resolve, reject) => {
    setImmediate(() => createVitestAdapter({ root, host, ...more }).then(resolve, reject));
  });
};

const TEST = "test/mode.test.ts";
const MODE = `import { expect, it } from "vitest";
it("mode", () => expect(process.env.MODE).toBe("good"));
`;
const config = (code: string, more = "") => `import fs from "node:fs";
${code}
export default { test: { include: ["test/mode.test.ts"], env: { MODE: String(mode) }${more} } };
`;
const READS = config(
  'const mode = fs.readFileSync(new URL("./data/mode.txt", import.meta.url), "utf8");',
);
const open = (files: Record<string, string>, more: object = {}) =>
  openFixture("basic", { [TEST]: MODE, ...files }, (root) => hosted(root, more));
const asks = (fx: FixtureProject) => (fx.adapter as unknown as VitestAdapter).restartHost;
/** As the engine does when a process asks for the next one. This one process stays, and Node with it. */
const replaced = async (fx: FixtureProject, more: object = {}) => {
  expect(asks(fx)).toBe(true);
  await fx.adapter.close();
  Object.assign(fx, { adapter: await hosted(fx.root, more) });
  expect(asks(fx)).toBe(false);
};
const report = (fx: FixtureProject, file = TEST) => fx.adapter.run([ref(file)], fx.runOptions());
const run = async (fx: FixtureProject, file = TEST) => outcomes(await report(fx, file));
/** The process that read something else runs the test, and nothing of it counts. */
const refused = async (fx: FixtureProject, names: string[]) => {
  const refusal = await report(fx);
  expect([refusal.completedFiles, outcomes(refusal)]).toEqual([[], []]);
  expect(refusal.startMoved).toEqual(names);
};
const environment = async (fx: FixtureProject, project = "") => {
  const found = (await fx.adapter.environment()).find((e) => e.project === project);
  if (found === undefined) throw new Error("no environment");
  return found;
};
/** Without the env files, which every project names (032-1096). */
const optional = async (fx: FixtureProject, project = "") =>
  (await environment(fx, project)).optionalFiles?.filter((name) => !name.includes(".env"));
const found = async (fx: FixtureProject) =>
  JSON.parse((await environment(fx)).resolvedConfig).found;

describe("vitest adapter: what a configuration reads (032-1360)", SLOW, () => {
  it("another Squeal around the process reads for nobody, but hides nobody", () => {
    const other = "/squeal/dist/observe/recorder.cjs";
    expect(callerOf([other, "/p/postcss.config.mjs"])).toBeNull();
    expect(callerOf(["/p/vitest.config.ts", other])).toEqual({
      project: true,
      from: "/p/vitest.config.ts",
    });
  });

  it("a program that was there before the configuration reads for nobody", () => {
    const root = "/p/w" as AbsolutePath;
    const reads = (...from: string[]) => {
      const recorder = new ConfigRecorder();
      recorder.start(root);
      recorder.loads("/p/lib.mjs" as AbsolutePath, `${root}/vitest.config.ts` as AbsolutePath);
      for (const name of from)
        recorder.record("s", "existsSync", "/p/none" as AbsolutePath, {
          project: true,
          from: name,
        });
      return [...recorder.stop().files];
    };
    expect(reads("/p/preload.mjs")).toEqual([]);
    expect(reads("/p/preload.mjs", `${root}/vitest.config.ts`)).toEqual(["/p/none"]);
    expect(reads(`/p/preload.mjs\0${root}/vitest.config.ts`)).toEqual(["/p/none"]);
    expect(reads("/p/lib.mjs")).toEqual(["/p/none"]);
    expect(reads("")).toEqual(["/p/none"]);
  });

  it("an edit and its undo are followed, told or not", async () => {
    const fx = await open({ "vitest.config.ts": READS, "data/mode.txt": "good" });
    expect(await optional(fx)).toEqual(["data/mode.txt"]);
    expect((await environment(fx)).files).toContain("data/mode.txt");
    expect(await run(fx)).toEqual(["pass"]);
    for (const told of [true, false]) {
      for (const [text, outcome] of [
        ["bad", "fail"],
        ["good", "pass"],
      ] as const) {
        fx.write("data/mode.txt", text);
        if (told) await fx.adapter.invalidate([{ path: "data/mode.txt", kind: "change" }]);
        else await refused(fx, ["data/mode.txt"]);
        await replaced(fx);
        expect(await run(fx)).toEqual([outcome]);
      }
    }
  });

  it("a configuration that reads nothing names nothing", async () => {
    const fx = await open({ "vitest.config.ts": config('const mode = "good";') });
    expect(await optional(fx)).toEqual([]);
    expect(await found(fx)).toBeUndefined();
    const plain = await openFixture("basic", {
      [TEST]: MODE,
      "vitest.config.ts": config('const mode = "good";'),
    });
    expect(await environment(plain)).toEqual(await environment(fx));
  });

  it("starts no instance anew when nothing that it read has moved", async () => {
    let starts = 0;
    const fx = await open(
      { "vitest.config.ts": READS, "data/mode.txt": "good" },
      { optimizer: () => starts++ },
    );
    await run(fx);
    fx.write("test/math.test.ts", MODE);
    await fx.adapter.invalidate([{ path: "test/math.test.ts", kind: "change" }]);
    await run(fx);
    expect(starts).toBe(1);
  });

  it.each([
    ["a sync look", 'const mode = fs.existsSync("data/mode.txt") ? "bad" : "good";'],
    [
      "a promise",
      'const mode = await fs.promises.access("data/mode.txt").then(() => "bad", () => "good");',
    ],
    [
      "a callback",
      'const mode = await new Promise((r) => fs.stat("data/mode.txt", (e) => r(e ? "good" : "bad")));',
    ],
    [
      "a require",
      'import { createRequire } from "node:module";\nlet mode = "good";\ntry { createRequire(import.meta.url)("./data/mode.txt"); } catch {}',
    ],
  ])("a file that is not there, by %s", async (_, code) => {
    const fx = await open({ "vitest.config.ts": config(code) });
    expect(await optional(fx)).toEqual(["data/mode.txt"]);
    expect((await environment(fx)).files).not.toContain("data/mode.txt");
    expect(await run(fx)).toEqual(["pass"]);
    if (code.includes("createRequire")) return;
    fx.write("data/mode.txt", "x");
    await fx.adapter.invalidate([{ path: "data/mode.txt", kind: "add" }]);
    await replaced(fx);
    expect(await run(fx)).toEqual(["fail"]);
    // Only asked for, so its bytes say nothing.
    expect(await optional(fx)).toEqual([]);
    expect(await found(fx)).toEqual({ present: ["data/mode.txt"], listed: {} });
    fx.write("data/mode.txt", "y");
    const same = await fx.adapter.invalidate([{ path: "data/mode.txt", kind: "change" }]);
    expect([same.recreatedProjects, asks(fx)]).toEqual([[], false]);
    fx.remove("data/mode.txt");
    await fx.adapter.invalidate([{ path: "data/mode.txt", kind: "delete" }]);
    await replaced(fx);
    expect(await run(fx)).toEqual(["pass"]);
  });

  it("the names in a folder that it lists, and not what the files say", async () => {
    const fx = await open({
      "vitest.config.ts": config(
        'const mode = fs.readdirSync("data").length === 1 ? "good" : "bad";',
      ),
      "data/a.txt": "a",
    });
    const before = (await environment(fx)).resolvedConfig;
    expect(await run(fx)).toEqual(["pass"]);
    fx.write("data/a.txt", "b");
    const same = await fx.adapter.invalidate([{ path: "data/a.txt", kind: "change" }]);
    expect([same.recreatedProjects, asks(fx)]).toEqual([[], false]);
    fx.write("data/b.txt", "b");
    await fx.adapter.invalidate([{ path: "data/b.txt", kind: "add" }]);
    await replaced(fx);
    expect(await run(fx)).toEqual(["fail"]);
    expect((await environment(fx)).resolvedConfig).not.toBe(before);
    fx.remove("data/b.txt");
    await refused(fx, ["data"]);
    await replaced(fx);
    expect(await run(fx)).toEqual(["pass"]);
    expect((await environment(fx)).resolvedConfig).toBe(before);
  });

  it("a file that the configuration writes is no input, nor its name", async () => {
    let starts = 0;
    const code = `fs.writeFileSync("data/made.json", String(Date.now()));
fs.readFileSync("data/made.json");
const mode = fs.readdirSync("data").includes("b.txt") ? "bad" : "good";`;
    const fx = await open(
      { "vitest.config.ts": config(code), "data/a.txt": "a" },
      { optimizer: () => starts++ },
    );
    expect(await optional(fx)).toEqual([]);
    const names = await found(fx);
    expect(names).toEqual({ present: [], listed: { data: expect.any(String) } });
    await run(fx);
    const before = starts;
    expect(before).toBe(1);
    for (let i = 0; i < 3; i++) {
      await fx.adapter.invalidate([{ path: "data/made.json", kind: "change" }]);
      expect(await run(fx)).toEqual(["pass"]);
    }
    expect(starts).toBe(before);
    fx.write("data/b.txt", "b");
    await fx.adapter.invalidate([{ path: "data/b.txt", kind: "add" }]);
    await replaced(fx);
    expect(await run(fx)).toEqual(["fail"]);
    fx.remove("data/b.txt");
    await refused(fx, ["data"]);
    await replaced(fx);
    expect(await run(fx)).toEqual(["pass"]);
    expect(await found(fx)).toEqual(names);
  });

  it("a file outside the project, and one behind a link", async () => {
    const fx = await openFixture(
      "basic",
      {
        [TEST]: MODE,
        "vitest.config.ts": config(
          'const mode = fs.readFileSync("../" + process.cwd().split("/").at(-1) + ".txt", "utf8") + fs.readFileSync("link.txt", "utf8");',
        ),
        "data/real.txt": "od",
      },
      (root) => {
        writeFileSync(`${root}.txt`, "go");
        symlinkSync("data/real.txt", join(root, "link.txt"));
        return hosted(root);
      },
    );
    try {
      expect(await optional(fx)).toEqual([`${fx.root}.txt`, "data/real.txt", "link.txt"].sort());
      expect((await environment(fx)).files).not.toContain(`${fx.root}.txt`);
      expect(await run(fx)).toEqual(["pass"]);
      writeFileSync(`${fx.root}.txt`, "ba");
      await refused(fx, [`${fx.root}.txt`]);
      await replaced(fx);
      expect(await run(fx)).toEqual(["fail"]);
      writeFileSync(`${fx.root}.txt`, "go");
      await refused(fx, [`${fx.root}.txt`]);
      await replaced(fx);
      expect(await run(fx)).toEqual(["pass"]);
      fx.write("data/real.txt", "x");
      await refused(fx, ["link.txt"]);
      await replaced(fx);
      expect(await run(fx)).toEqual(["fail"]);
    } finally {
      rmSync(`${fx.root}.txt`);
    }
  });

  it("a package reads for it: files, but no folders; a linked package is one of its modules", async () => {
    const fx = await openFixture(
      "basic",
      {
        [TEST]: MODE,
        "vitest.config.ts": `import plugin from "a-plugin";
import { mode } from "linked";
${config("", "").replace("test: {", "plugins: [plugin()], test: {")}`,
        "data/mode.txt": "good",
        "data/style.css": "x",
        "packages/linked/package.json": '{"name":"linked","type":"module","exports":"./index.js"}',
        "packages/linked/index.js":
          'import fs from "node:fs";\nexport const mode = fs.readFileSync("data/mode.txt", "utf8");\n',
      },
      (root) => {
        const plugin = join(root, "node_modules/a-plugin");
        mkdirSync(plugin, { recursive: true });
        writeFileSync(
          join(plugin, "package.json"),
          '{"name":"a-plugin","type":"module","exports":"./index.js"}',
        );
        writeFileSync(
          join(plugin, "index.js"),
          `import fs from "node:fs";
export default () => ({ name: "a", async configResolved() {
  fs.readdirSync("data");
  await fs.promises.readFile("data/style.css");
  fs.existsSync("data/mode.txt");
  fs.existsSync("data/none.css");
  fs.readFileSync(new URL("./package.json", import.meta.url));
} });
`,
        );
        symlinkSync("../packages/linked", join(root, "node_modules/linked"));
        return hosted(root);
      },
    );
    expect(await optional(fx)).toEqual([
      "data/mode.txt",
      "data/none.css",
      "data/style.css",
      "packages/linked/index.js",
    ]);
    expect(await found(fx)).toBeUndefined();
    expect(await run(fx)).toEqual(["pass"]);
    // Node keeps the linked module, so only a new process reads the file again.
    fx.write("data/mode.txt", "bad");
    await fx.adapter.invalidate([{ path: "data/mode.txt", kind: "change" }]);
    expect(asks(fx)).toBe(true);
  });

  it("what a module read that Node keeps stays an input of the next instance in this process", async () => {
    const fx = await open({
      "vitest.config.ts": `import { createRequire } from "node:module";
${config('const mode = createRequire(import.meta.url)("./config/mode.cjs").mode;')}`,
      "config/mode.cjs":
        'exports.mode = require("node:fs").readFileSync("data/mode.txt", "utf8");\n',
      "data/mode.txt": "good",
    });
    const names = ["config/mode.cjs", "data/mode.txt"];
    expect(await optional(fx)).toEqual(names);
    await fx.adapter.close();
    Object.assign(fx, { adapter: await hosted(fx.root) });
    expect(await optional(fx)).toEqual(names);
    fx.write("data/mode.txt", "bad");
    await fx.adapter.invalidate([{ path: "data/mode.txt", kind: "change" }]);
    expect(asks(fx)).toBe(true);
  });

  const child = (code: string) =>
    `execFileSync(process.execPath, ["-e", ${JSON.stringify(`const fs = require("fs"); ${code}`)}]);`;
  const TIMED = child('fs.writeFileSync("data/made.json", String(process.hrtime.bigint()))');
  const IMPORT = 'import { execFileSync } from "node:child_process";\n';

  it("who wrote a file says nothing: the load is true while the file says what it read", async () => {
    const files = {
      "vitest.config.ts": `${IMPORT}${config(`${TIMED}
const mode = Number(fs.readFileSync("data/made.json", "utf8")) > 0 ? "good" : "bad";`)}`,
      "data/keep": "",
    };
    let starts = 0;
    const fx = await open(files, { optimizer: () => starts++, observe: () => true });
    const made = fx.read("data/made.json");
    const blob = blobHash(Buffer.from(made), "sha1");
    expect((fx.adapter as unknown as VitestAdapter).readAs).toEqual({ "data/made.json": blob });
    expect(await optional(fx)).toEqual(["data/made.json"]);
    // The engine tells of it later, as of somebody's edit, and once more with the bytes as they were.
    for (const kind of ["add", "change", "touch"] as const) {
      await fx.adapter.invalidate([{ path: "data/made.json", kind }]);
      expect(await run(fx)).toEqual(["pass"]);
    }
    fx.write("data/made.json", made);
    expect((await report(fx)).envLoaded).toMatchObject({ "data/made.json": blob });
    expect([starts, asks(fx), fx.read("data/made.json")]).toEqual([1, false, made]);
    fx.write("data/made.json", "0");
    await refused(fx, ["data/made.json"]);
    expect(asks(fx)).toBe(true);
  });

  const vitest = (fx: FixtureProject) => fx.adapter as unknown as VitestAdapter;
  /** The next process, whether this one asked for it or not, as the engine starts it. */
  const next = async (fx: FixtureProject, more: object = {}) => {
    const [moved, loads] = [asks(fx), vitest(fx).loads];
    await fx.adapter.close();
    const before = { ...(moved ? { moved } : {}), ...(loads === undefined ? {} : { loads }) };
    Object.assign(fx, { adapter: await hosted(fx.root, { ...more, before }) });
  };
  const times = (fx: FixtureProject) =>
    Object.values(vitest(fx).loads?.files ?? {}).map((file) => file.times);
  const beside = (code: string) =>
    `spawn(process.execPath, ["-e", ${JSON.stringify(`const fs = require("fs"); ${code}`)}], { stdio: "ignore" }).unref();`;
  const SPAWN = 'import { spawn } from "node:child_process";\n';
  const AFTER = (code: string) => `try { fs.readFileSync("data/made.json"); } catch {}
try { fs.readdirSync("data/all"); } catch {}
${code}
const mode = "good";`;

  it.each([
    ["in place", `${IMPORT}${config(AFTER(TIMED))}`],
    [
      "beside it",
      `${SPAWN}${config(AFTER(beside("setTimeout(() => fs.writeFileSync('data/made.json', String(process.hrtime.bigint())), 300)")))}`,
    ],
    [
      "a new name in a folder",
      `${IMPORT}${config(AFTER(child('fs.mkdirSync("data/all", { recursive: true }); fs.writeFileSync("data/all/" + process.hrtime.bigint(), "")')))}`,
    ],
  ])(
    "what each load makes anew after it has read it is no input after three: %s",
    async (name, text) => {
      const notes: string[] = [];
      const more = { note: (note: string) => notes.push(note) };
      const made = name.startsWith("a new name") ? "data/all" : "data/made.json";
      const fx = await open({ "vitest.config.ts": text, "data/keep": "" }, more);
      // The first process does not wait for one beside it. The engine hears of the file.
      if (name === "beside it") await next(fx, more);
      for (const at of [1, 2]) {
        expect([times(fx), asks(fx), notes]).toEqual([[at], true, []]);
        await refused(fx, [made]);
        await next(fx, more);
      }
      for (const _ of [3, 4]) {
        expect([times(fx), asks(fx)]).toEqual([[3], false]);
        expect(await optional(fx)).not.toContain(made);
        expect(await run(fx)).toEqual(["pass"]);
        expect(notes).toEqual([expect.stringContaining(`reads ${made} and then writes it anew`)]);
        await next(fx, more);
      }
      // Another configuration can need it. Its own process reads it as an input again.
      fx.write("vitest.config.ts", `${text}\n`);
      await next(fx, more);
      expect([times(fx), asks(fx)]).toEqual([[1], true]);
    },
  );

  it("with an edit between the loads it is never the configuration's alone", async () => {
    const fx = await open({
      "vitest.config.ts": `${IMPORT}${config(AFTER(TIMED))}`,
      "data/keep": "",
    });
    for (let edit = 0; edit < 4; edit++) {
      expect([times(fx), asks(fx)]).toEqual([[1], true]);
      fx.write("data/made.json", `edit ${edit}`);
      await next(fx);
    }
  });

  /** A child of the configuration leaves a process of its own behind, which writes when the load is over. */
  const left = (code: string) =>
    `execFileSync(process.execPath, ["-e", ${JSON.stringify(`require("child_process").spawn(process.execPath, ["-e", process.argv[1]], { detached: true, stdio: "ignore" }).unref()`)}, ${JSON.stringify(`const fs = require("fs"); setTimeout(() => { ${code} }, 400)`)}]);`;
  const LATE = `${IMPORT}${config(`const word = fs.readFileSync("data/made.json", "utf8");
${left('fs.writeFileSync("data/made.json", String(process.hrtime.bigint()))')}
const mode = "good";`)}`;
  const late = (fx: FixtureProject) =>
    Object.values(vitest(fx).loads?.late?.files ?? {}).map((file) => file.times);
  const pause = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

  it("what nobody knows to write it, each time just after a load, is no input after six", async () => {
    const notes: string[] = [];
    const more = { note: (note: string) => notes.push(note) };
    const fx = await open({ "vitest.config.ts": LATE, "data/made.json": "0" }, more);
    for (const seen of [[], [], [1], [2], [3]]) {
      expect([late(fx), vitest(fx).settled, notes]).toEqual([seen, undefined, []]);
      expect(await optional(fx)).toContain("data/made.json");
      await pause(900);
      await next(fx, more);
    }
    // And each one after it, as long as nobody else writes the file.
    for (const _ of [6, 7]) {
      expect([late(fx), asks(fx), vitest(fx).settled]).toEqual([[4], false, ["data/made.json"]]);
      expect(await optional(fx)).not.toContain("data/made.json");
      expect(await run(fx)).toEqual(["pass"]);
      expect(notes).toEqual([expect.stringContaining("data/made.json, which the Vitest")]);
      await next(fx, more);
    }
    await pause(1100);
    fx.write("data/made.json", "an edit");
    await next(fx, more);
    expect([late(fx), vitest(fx).settled]).toEqual([[], undefined]);
    expect(await optional(fx)).toContain("data/made.json");
  });

  it.each([
    ["an edit of another file that it reads", "data/other.txt"],
    ["another configuration", "vitest.config.ts"],
  ])("the count starts again with %s", async (_, name) => {
    const text = LATE.replace("const word", 'fs.readFileSync("data/other.txt");\nconst word');
    const files = { "vitest.config.ts": text, "data/made.json": "0", "data/other.txt": "0" };
    const fx = await open(files);
    for (const _ of [2, 3, 4]) {
      await pause(900);
      await next(fx);
    }
    expect(late(fx)).toEqual([2]);
    await pause(1100);
    fx.write(name, `${files[name as keyof typeof files]}\n`);
    await next(fx);
    expect(late(fx)).toEqual([]);
  });

  it("projects that each make the same file: the second try counts, and its key says so", async () => {
    const own = (name: string, text: string) => ({
      [`packages/${name}/vitest.config.ts`]: `import fs from "node:fs";
${IMPORT}${child(`fs.writeFileSync("data/made.json", "${text}")`)}
const mode = fs.readFileSync("data/made.json", "utf8") === "${text}" ? "good" : "bad";
export default { test: { name: "${name}", include: ["*.test.ts"], env: { MODE: mode } } };
`,
      [`packages/${name}/mode.test.ts`]: MODE,
    });
    const files = {
      "vitest.config.ts": 'export default { test: { projects: ["packages/*"] } };\n',
      "data/keep": "",
      ...own("one", "1"),
      ...own("two", "2"),
    };
    const fx = await open(files);
    expect(asks(fx)).toBe(true);
    await replaced(fx, { before: { moved: true } });
    const last = fx.read("data/made.json");
    const { apart } = JSON.parse((await environment(fx, "one")).resolvedConfig).found;
    const other = blobHash(Buffer.from(last === "1" ? "2" : "1"), "sha1");
    expect(apart).toEqual({ "data/made.json": [other] });
    const refs = ["one", "two"].map((name) => ref(`packages/${name}/mode.test.ts`, name));
    const both = await fx.adapter.run(refs, fx.runOptions());
    expect(both.results.map((r) => r.outcome)).toEqual(["pass", "pass"]);
    fx.write("data/made.json", "3");
    expect((await fx.adapter.run(refs, fx.runOptions())).completedFiles).toEqual([]);
    expect(asks(fx)).toBe(true);
  });

  it("only the projects whose configuration reads it", async () => {
    const own = (name: string, code: string) => ({
      [`packages/${name}/vitest.config.ts`]: `import fs from "node:fs";
${code}
export default { test: { name: "${name}", include: ["*.test.ts"], env: { MODE: mode } } };
`,
      [`packages/${name}/mode.test.ts`]: MODE,
    });
    const fx = await open({
      "vitest.config.ts": `import fs from "node:fs";
fs.readFileSync("data/all.txt");
export default { test: { projects: ["packages/*"] } };
`,
      "data/all.txt": "x",
      "data/mode.txt": "good",
      ...own("one", 'const mode = fs.readFileSync("data/mode.txt", "utf8");'),
      ...own("two", 'const mode = "good";'),
    });
    expect(await optional(fx, "one")).toEqual(["data/all.txt", "data/mode.txt"]);
    expect(await optional(fx, "two")).toEqual(["data/all.txt"]);
    const before = await environment(fx, "two");
    fx.write("data/mode.txt", "bad");
    await fx.adapter.invalidate([{ path: "data/mode.txt", kind: "change" }]);
    await replaced(fx);
    const { files: named, resolvedConfig } = await environment(fx, "two");
    expect([named, resolvedConfig]).toEqual([before.files, before.resolvedConfig]);
    const files = ["one", "two"].map((name) => ref(`packages/${name}/mode.test.ts`, name));
    const both = await fx.adapter.run(files, fx.runOptions());
    const byProject = both.results.map((r) => [r.check.project, r.outcome]).sort();
    expect(byProject).toEqual([
      ["one", "fail"],
      ["two", "pass"],
    ]);
  });
});

describe("vitest adapter: what a global setup reads (032-1360)", SLOW, () => {
  const setup = (code: string) => ({
    // Vitest has a `MODE` of its own.
    [TEST]: MODE.replace("env.MODE", "env.WORD_1360"),
    "vitest.config.ts":
      'export default { test: { include: ["test/mode.test.ts"], globalSetup: "./setup.ts" } };\n',
    "setup.ts": `import fs from "node:fs";
import { execFileSync } from "node:child_process";
export default async function () {
  ${code}
}
`,
  });
  const observed = async (fx: FixtureProject) =>
    (await fx.adapter.run([ref(TEST)], fx.runOptions())).environmentObserved;

  it("is told by the run, and a change runs it again", async () => {
    const fx = await open({
      ...setup('process.env.WORD_1360 = fs.readFileSync("data/mode.txt", "utf8");'),
      "data/mode.txt": "good",
    });
    expect(await optional(fx)).toEqual([]);
    const told = [{ project: "", paths: ["data/mode.txt"] }];
    expect(await observed(fx)).toEqual(told);
    expect(await observed(fx)).toEqual(told);
    for (const [text, outcome] of [
      ["bad", "fail"],
      ["good", "pass"],
    ] as const) {
      fx.write("data/mode.txt", text);
      await fx.adapter.invalidate([{ path: "data/mode.txt", kind: "change" }]);
      await replaced(fx);
      expect(await run(fx)).toEqual([outcome]);
    }
    fx.write("data/mode.txt", "bad");
    await refused(fx, ["data/mode.txt"]);
    await replaced(fx);
    expect(await run(fx)).toEqual(["fail"]);
  });

  it("names what was not there, and not what it or its process wrote", async () => {
    const fx = await open(
      setup(`process.env.WORD_1360 = fs.existsSync("data/none.txt") ? "bad" : "good";
  fs.mkdirSync("data", { recursive: true });
  fs.writeFileSync("data/own.txt", "x");
  fs.readFileSync("data/own.txt");
  await new Promise((r) => setTimeout(r, 30));
  execFileSync(process.execPath, ["-e", "require('fs').writeFileSync('data/child.txt', 'x')"]);
  fs.readFileSync("data/child.txt");`),
    );
    expect(await observed(fx)).toEqual([{ project: "", paths: ["data/none.txt"] }]);
  });
});
