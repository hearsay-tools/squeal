import { existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { setTimeout } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/**
 * 032-1196. Which module that a test wrote and then imported is its own, run by run: then what
 * stands there before the next run says nothing to the test.
 */
const M = "out/m.mjs";
const HEAD = `import {it, vi} from "vitest"; import fs from "node:fs"; import {execFileSync} from "node:child_process";
const out=import.meta.dirname+"/out"; const p=out+"/m.mjs"; const load=async(q="")=>(await import(/* @vite-ignore */ p+q)).default;
const write=(v)=>fs.writeFileSync(p,"export default "+v);
const wait=(ms)=>new Promise((r)=>setTimeout(r,ms));
`;
const test = (body: string) => `${HEAD}it("works",async()=>{${body}},20000);`;
const DIR = "fs.mkdirSync(out,{recursive:true});";

interface Scene {
  readonly files?: Readonly<Record<string, string>>;
  readonly config?: string;
  /** Tests by name, `a` for the one that counts. */
  readonly tests: Readonly<Record<string, string>>;
  readonly projects?: readonly string[];
  readonly runs?: number;
  /** Before the run with this number. */
  readonly between?: (root: string, run: number) => void;
  /** Beside each run. */
  readonly meanwhile?: (root: string) => Promise<void>;
}

/** What each run says of `out/m.mjs` for each project of `a`: the test's own, or not. */
async function scene({
  files,
  config,
  tests,
  projects = [""],
  runs = 1,
  between,
  meanwhile,
}: Scene) {
  const all = Object.keys(tests).map((name) => `${name}.test.ts`);
  const fx = await openFixture(
    "basic",
    {
      "vitest.config.ts": config ?? `export default {test:{include:["*.test.ts"]}};`,
      ...Object.fromEntries(Object.entries(tests).map(([n, t]) => [`${n}.test.ts`, test(t)])),
      ...files,
    },
    (root) => createVitestAdapter({ root, observe: () => true }),
  );
  const said: string[] = [];
  for (let run = 0; run < runs; run++) {
    between?.(fx.root, run);
    const refs = projects.flatMap((project) => all.map((path) => ref(path, project)));
    const [report] = await Promise.all([
      fx.adapter.run(refs, fx.runOptions()),
      meanwhile?.(fx.root),
    ]);
    for (const project of projects) {
      const row = report.observed?.find(
        ({ testFile }) => testFile.path === "a.test.ts" && testFile.project === project,
      );
      const result = report.results.find(
        ({ check }) => check.testPath === "a.test.ts" && check.project === project,
      );
      const own = row?.verifiedScratch?.includes(M as never) === true;
      const named = [...(row?.rewritten ?? []), ...(row?.paths ?? [])].includes(M as never);
      said.push(`${result?.outcome ?? "dropped"} ${own ? "own" : named ? "input" : "unnamed"}`);
    }
  }
  return said;
}

describe("a module that the test wrote and imported", SLOW, () => {
  const two = (rest: string) => `export default {test:{${rest}projects:["one","two"].map((name)=>({
    extends:true,test:{name,include:["a.test.ts"],env:{VALUE:name==="one"?"1":"2"}}}))}};`;

  it.each([
    ["", 40],
    ['pool:"vmThreads",', 40],
    ['pool:"threads",isolate:false,maxWorkers:1,', 0],
    ["fileParallelism:false,", 0],
  ])("is nobody's with two projects that write it (%s)", async (rest, ms) => {
    for (const value of ["process.env.VALUE", "1"]) {
      const said = await scene({
        config: two(rest),
        projects: ["one", "two"],
        tests: { a: `${DIR}write(${value});await wait(${ms});await load();` },
        runs: 2,
      });
      // A report is dropped when the file changed after one of the two had loaded it.
      for (const one of said) expect(["pass input", "dropped unnamed"]).toContain(one);
    }
  });

  it.each(["forks", "threads"])("is its own (%s)", async (pool) => {
    const said = await scene({
      config: `export default {test:{include:["*.test.ts"],pool:"${pool}"}};`,
      tests: { a: `${DIR}write(1);if(await load()!==1)throw Error("other");` },
      runs: 2,
    });
    expect(said).toEqual(["pass own", "pass own"]);
  });

  it("is its own whatever the run before, or a person, left there", async () => {
    const said = await scene({
      tests: {
        a: `${DIR}write(process.env.VALUE??1);if(await load()!==1)throw Error("other");`,
      },
      runs: 3,
      between: (root, run) => {
        if (run === 2) writeFileSync(join(root, M), "export default 7");
      },
    });
    expect(said).toEqual(["pass own", "pass own", "pass own"]);
  });

  it("is its own with another text in each run", async () => {
    const said = await scene({
      files: { value: "1" },
      tests: {
        a: `${DIR}const v=Number(fs.readFileSync(import.meta.dirname+"/value","utf8"));write(v);if(await load()!==v)throw Error("other");`,
      },
      runs: 4,
      between: (root, run) => writeFileSync(join(root, "value"), String((run % 3) + 1)),
    });
    expect(said).toEqual(Array(4).fill("pass own"));
  });

  it.each([
    ["written again before the import", `${DIR}write(2);write(1);await load();`],
    ["written again after the import", `${DIR}write(1);await load();write(1);await load("?v=1");`],
    [
      "in a folder removed first",
      `fs.rmSync(out,{force:true,recursive:true});${DIR}write(1);await load();`,
    ],
    ["asked for with a query", `${DIR}write(1);await load("?v=1");`],
    [
      "that imports of Node",
      `${DIR}fs.writeFileSync(p,'import "node:path";export default 1');await load();`,
    ],
  ])("is its own, %s", async (_, a) => {
    expect(await scene({ tests: { a } })).toEqual(["pass own"]);
  });

  const LEFT = { [M]: "export default 1" };
  it.each([
    ["imported before the write", `await load();write(1);await load("?v=1");`],
    ["looked for first", `if(!fs.existsSync(p))throw Error();write(1);await load();`],
    ["removed first by its name", `fs.rmSync(p,{force:true});write(1);await load();`],
    ["read first", `fs.readFileSync(p,"utf8");write(1);await load();`],
    ["only added to", `fs.appendFileSync(p,";");await load();`],
    ["only touched", `fs.utimesSync(p,1,1);await load();`],
    [
      "written when it was not there",
      `try{fs.writeFileSync(p,"export default 1",{flag:"wx"})}catch{}await load();`,
    ],
    [
      "written by a child",
      `execFileSync(process.execPath,["-e","require('fs').writeFileSync(process.argv[1],'export default 1')",p]);await load();`,
    ],
    [
      "with a child after the write",
      `write(1);execFileSync(process.execPath,["-e",""]);await load();`,
    ],
    [
      "of which a part was written",
      `const d=fs.openSync(p,"r+");fs.writeSync(d,"export default 1");fs.closeSync(d);await load();`,
    ],
    ["never written", `await load();`],
    [
      "moved there",
      `fs.writeFileSync(out+"/n.mjs","export default 1");fs.renameSync(out+"/n.mjs",p);await load();`,
    ],
    [
      "that imports a file of the project",
      `fs.writeFileSync(p,'export {default} from "../value.mjs"');await load();`,
    ],
    [
      "that imports another of its own",
      `fs.writeFileSync(out+"/n.mjs","export default 1");fs.writeFileSync(p,'export {default} from "./n.mjs"');await load();`,
    ],
    [
      "that lists files of the project",
      `fs.writeFileSync(p,'export default import.meta.glob("../none*.mjs")');await load();`,
    ],
  ])("is an input, %s", async (_, a) => {
    const files = { ...LEFT, "value.mjs": "export default 1" };
    expect(await scene({ files, tests: { a }, runs: 2 })).toEqual(["pass input", "pass input"]);
  });

  it.each([
    ["writes it too", `${DIR}write(1);`],
    ["reads it", `await wait(80);fs.existsSync(p);`],
    ["imports it", `await wait(80);await load().catch(()=>{});`],
    [
      "has a child that writes it",
      `${DIR}execFileSync(process.execPath,["-e","require('fs').writeFileSync(process.argv[1],'export default 1')",p]);`,
    ],
  ])("is an input when another test of the run %s", async (_, b) => {
    const [said] = await scene({ tests: { a: `${DIR}write(1);await load();await wait(150);`, b } });
    expect(["pass input", "dropped unnamed"]).toContain(said);
  });

  it("is an input when somebody writes it between the write and the import", async () => {
    const said = await scene({
      tests: { a: `${DIR}write(1);await wait(400);await load();` },
      meanwhile: async (root) => {
        const path = join(root, M);
        for (let n = 0; n < 300 && !existsSync(path); n++) await setTimeout(10);
        await setTimeout(50);
        writeFileSync(path, "export default 2");
      },
    });
    expect(["pass input", "dropped unnamed"]).toContain(said[0]);
  });
});
