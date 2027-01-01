import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

// 032-1380. Node's `rm` of a folder is JavaScript that goes through the public functions of `fs`:
// the callback and the promise form on every Node, `rmSync` before Node 24. The test learns
// nothing by what Node looks at there.
const AGAIN =
  'fs.mkdirSync(d);for(const n of ["f","new"]){fs.writeFileSync(d+"/"+n,"1");fs.readFileSync(d+"/"+n);}';
function inOld(body: string, again = AGAIN) {
  const row = observe({
    "cache/old/f": "1",
    "cache/old/sub/g": "1",
    "main.mjs": `import fs from "node:fs";const d="cache/old";${body}${again}`,
  }).inputs[0];
  return {
    read: [...(row?.paths ?? []), ...(row?.directories ?? [])].filter((p) => p !== "main.mjs"),
    rewritten: row?.rewritten ?? [],
    proven: row?.verifiedScratch ?? [],
    unlisted: row?.unlisted ?? [],
  };
}
const all = "{recursive:true,force:true}";
const written = ["cache/old/f", "cache/old/new"];
const call = (options: string) => `await new Promise((r,x)=>fs.rm(d,${options},(e)=>e?x(e):r()));`;

describe("a folder that Node removes for the test", { timeout: 60_000 }, () => {
  it.each([
    `fs.rmSync(d,${all});`,
    "fs.rmSync(d,{recursive:true});",
    `await fs.promises.rm(d,${all});`,
    "await fs.promises.rm(d,{recursive:true,maxRetries:3,retryDelay:1});",
    call(all),
    call("{recursive:true}"),
    `await (await import("node:util")).promisify(fs.rm)(d,${all});`,
    // Two at once, and one that goes on beside what the test does elsewhere.
    `await Promise.all([fs.promises.rm(d+"/sub",${all}),fs.promises.rm(d+"/f",${all})]);await fs.promises.rm(d,${all});`,
    `const gone=fs.promises.rm(d,${all});fs.writeFileSync("cache/else","1");await gone;`,
  ])("is none that it looked into: %s", (body) => {
    const seen = inOld(body);
    expect(seen.proven).toEqual(written);
    expect(seen.read).toEqual([]);
    // Whether the folder itself was there can be asked, never what is in it.
    const more = seen.rewritten.filter((name) => !written.includes(name));
    expect(seen.unlisted).toEqual(more.filter((name) => name !== "cache/else"));
    // Only without `force` the test hears whether the folder was there.
    expect(more.includes("cache/old")).toBe(!body.includes("force:true"));
  });

  it("is none either when each entry goes by its name", () => {
    // As `remove` of fs-extra does for the entries of a folder.
    const body = `for(const n of ["f","sub"])await new Promise((r)=>fs.rm(d+"/"+n,${all},r));`;
    expect(inOld(body, AGAIN.replace("fs.mkdirSync(d);", "")).proven).toEqual(written);
  });

  it.each([
    // What the test itself asks, before, beside and after the removal.
    [`fs.readdirSync(d);await fs.promises.rm(d,${all});`, "cache/old"],
    [`fs.readdirSync(d);fs.rmSync(d,${all});`, "cache/old"],
    [`fs.readFileSync(d+"/sub/g");await fs.promises.rm(d,${all});`, "cache/old/sub/g"],
    [`fs.statSync(d+"/sub/g");fs.rmSync(d,${all});`, "cache/old/sub/g"],
    [
      `const gone=fs.promises.rm(d,${all});fs.lstatSync(d+"/sub/g",{throwIfNoEntry:false});await gone;`,
      "cache/old/sub/g",
    ],
    [
      `const gone=new Promise((r)=>fs.rm(d,${all},r));fs.lstat(Buffer.from(d+"/sub/g"),()=>{});await gone;`,
      "cache/old/sub/g",
    ],
  ])("is still tied to what the test asked: %s", (body, name) => {
    const seen = inOld(`fs.statSync(d);${body}`);
    expect([...seen.read, ...seen.rewritten]).toContain(name);
    expect(seen.unlisted.includes("cache/old")).toBe(name !== "cache/old");
    expect(seen.proven).not.toContain(name);
  });

  it.each([
    // A removal that failed removed nothing that is sure, and a listing beside one shows it.
    "await fs.promises.rm(d).catch(()=>{});fs.rmSync(d+'/f');",
    "await new Promise((r)=>fs.rm(d,()=>r()));fs.rmSync(d+'/f');",
    `const gone=fs.promises.rm(d+"/f",${all});fs.readdirSync(d+"/sub");await gone;`,
  ])("proves nothing of what stays: %s", (body) => {
    const seen = inOld(body, 'fs.writeFileSync(d+"/sub/g","1");fs.readFileSync(d+"/sub/g");');
    expect(seen.rewritten).toContain("cache/old/sub/g");
    expect(seen.proven).not.toContain("cache/old/sub/g");
  });

  it("is a write of the folder", () => {
    const body = (remove: string) => `fs.readFileSync(d+"/f");${remove}`;
    for (const remove of [`fs.rmSync(d,${all});`, `await fs.promises.rm(d,${all});`, call(all)]) {
      const seen = inOld(body(remove), "fs.existsSync(d);");
      expect(seen.rewritten).toContain("cache/old");
    }
  });

  it("leaves the calls and their errors as they are", () => {
    const body = `
      const tell=[];const e=(x)=>tell.push(x?.code??x?.name??"none");
      await fs.promises.rm("no").catch(e);try{fs.rmSync("no")}catch(x){e(x)}
      await new Promise((r)=>fs.rm("no",(x)=>{e(x);r()}));
      try{fs.rmSync(5)}catch(x){e(x)}
      await new Promise((r)=>fs.rm("cache",{recursive:true},function(...a){e(a[0]);tell.push(a.length);r()}));
      tell.push(Object.hasOwn(Error,"prepareStackTrace")===had,Error.stackTraceLimit);
      process.stdout.write(JSON.stringify(tell));`;
    const files = {
      "cache/f": "1",
      "main.mjs": `import fs from "node:fs";const had=Object.hasOwn(Error,"prepareStackTrace");${body}`,
    };
    const plain = observe(files, "main.mjs", { off: true }).stdout;
    expect(observe(files).stdout).toBe(plain);
    expect(plain).toContain("ENOENT");
  });
});
