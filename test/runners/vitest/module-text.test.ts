import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";
import { createVitestAdapter } from "../../../src/runners/vitest/index.js";
import { openFixture, ref, SLOW } from "./helpers.js";

/** Three runs of one Vitest, with another `value` before each. What they said, and each transform. */
async function runs(body: string, values: readonly number[]) {
  const fx = await openFixture(
    "basic",
    {
      "vitest.config.ts": `import fs from "node:fs";
      export default {test:{include:["a.test.ts"]},plugins:[{name:"log",transform(_,id){
        fs.appendFileSync(import.meta.dirname+"/made.log",id.split("/").at(-1)+"\\n")}}]};`,
      "a.test.ts": `import {expect,it} from "vitest"; import fs from "node:fs"; import "./plain.mjs";
      const out=import.meta.dirname+"/"; const load=async(name)=>(await import(/* @vite-ignore */ out+name)).default;
      const write=(name,text)=>fs.writeFileSync(out+name,"export default "+text);
      it("works",async()=>{const value=Number(fs.readFileSync(out+"value","utf8"));${body}});`,
      "plain.mjs": "export default 0",
      value: "0",
    },
    (root) => createVitestAdapter({ root, observe: () => true }),
  );
  const said: string[] = [];
  for (const value of values) {
    writeFileSync(join(fx.root, "value"), String(value));
    const { results } = await fx.adapter.run([ref("a.test.ts")], fx.runOptions());
    said.push(results[0]?.outcome ?? "dropped");
  }
  return { said, made: readFileSync(join(fx.root, "made.log"), "utf8").trim().split("\n") };
}

it.each([
  ["a module", `write("m.mjs",value);expect(await load("m.mjs")).toBe(value);`],
  [
    "a module below another one",
    `write("n.mjs",value);fs.writeFileSync(out+"m.mjs",'export {default} from "./n.mjs"');
    expect(await load("m.mjs")).toBe(value);`,
  ],
  [
    "a module of two texts in a run",
    `write("m.mjs",-1);await load("m.mjs?a");write("m.mjs",value);expect(await load("m.mjs")).toBe(value);`,
  ],
])("gives a test the text that it just wrote, of %s (032-1374)", SLOW, async (_, body) => {
  const { said } = await runs(body, [1, 2, 3]);
  expect(said.filter((one) => one !== "dropped")).not.toContain("fail");
  if (!body.includes("-1")) expect(said).toEqual(["pass", "pass", "pass"]);
});

it("does not pass with the text of the run before (032-1374)", SLOW, async () => {
  const { said } = await runs(`write("m.mjs",value);expect(await load("m.mjs")).toBe(1);`, [1, 2]);
  expect(said).toEqual(["pass", "fail"]);
});

it("keeps what it holds of a module with the same text (032-1374)", SLOW, async () => {
  const { said, made } = await runs(
    `write("m.mjs",7);expect(await load("m.mjs")).toBe(7);`,
    [1, 2],
  );
  expect(said).toEqual(["pass", "pass"]);
  expect(made.filter((name) => name === "m.mjs")).toHaveLength(1);
  expect(made.filter((name) => name === "plain.mjs")).toHaveLength(1);
});
