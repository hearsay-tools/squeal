import { readdirSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/**
 * 032-1424. No later run has a new folder with a millisecond of this one in its name, if the test
 * file took the time itself. Two files of one worker can share it, and the first keeps it for the
 * next run: nothing that the second one did tells of that.
 */
const FILES = ["a.test.ts", "b.test.ts"];
const test = (stamp: string) => `import {it} from "vitest"; import fs from "node:fs";
const out=import.meta.dirname+"/out/";
const keep=()=>{const f=out+"stamp"; if(!fs.existsSync(f))fs.writeFileSync(f,String(Date.now()));
  const text=fs.readFileSync(f,"utf8"); const at=Date.now(); while(Date.now()<=at+1); return text;};
const d=out+import.meta.filename.at(-9)+"-"+(${stamp}); fs.mkdirSync(d); fs.existsSync(d+"/f");
it("works",()=>{});`;

/** Whether each file made only folders that no later run has, and the times in the names. */
async function run(config: string, stamp: string) {
  const fx = await openFixture(
    "basic",
    {
      "vitest.config.ts": `export default {test:{include:["*.test.ts"],maxWorkers:1,${config}}};`,
      ...Object.fromEntries(FILES.map((file) => [file, test(stamp)])),
      "out/old": "",
    },
    (root) => createVitestAdapter({ root, observe: () => true }),
  );
  const report = await fx.adapter.run(
    FILES.map((file) => ref(file)),
    fx.runOptions(),
  );
  expect(report.fileErrors).toEqual([]);
  expect(report.results.map(({ outcome }) => outcome)).toEqual(["pass", "pass"]);
  const own = FILES.map((file) => report.observed?.find((row) => row.testFile.path === file));
  expect(own.map((row) => row?.made?.length)).toEqual([1, 1]);
  const names = readdirSync(join(fx.root, "out")).filter((name) => /^[ab]-/.test(name));
  return { own: own.map((row) => row?.unshown), times: names.map((name) => name.slice(2)) };
}

describe("a new folder with the time in its name", SLOW, () => {
  it.each([
    ["forks", "globalThis.stamp??=keep()"],
    ["threads", "globalThis.stamp??=keep()"],
    ["forks", "process.env.STAMP??=keep()"],
    ["threads", "process.env.STAMP??=keep()"],
  ])("is not new for two files of one worker in %s that share it by %s", async (pool, stamp) => {
    const { own, times } = await run(`pool:"${pool}",isolate:false`, stamp);
    expect(times[0]).toBe(times[1]);
    expect(own).toEqual([undefined, undefined]);
  });

  it("is new for each file with a worker of its own", async () => {
    expect((await run("", "Date.now()")).own).toEqual([true, true]);
  });
});
