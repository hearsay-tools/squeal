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
    `await fs.promises.rm(d,${all});`,
    "await fs.promises.rm(d,{recursive:true,force:true,maxRetries:3,retryDelay:1});",
    call(all),
    `await (await import("node:util")).promisify(fs.rm)(d,${all});`,
    // Two at once, and one that goes on beside what the test does elsewhere.
    `await Promise.all([fs.promises.rm(d+"/sub",${all}),fs.promises.rm(d+"/f",${all})]);await fs.promises.rm(d,${all});`,
    `const gone=fs.promises.rm(d,${all});fs.writeFileSync("cache/else","1");await gone;`,
  ])("is none that it looked into: %s", (body) => {
    const seen = inOld(body);
    expect(seen.proven).toEqual(written);
    expect(seen.read).toEqual([]);
    const more = seen.rewritten.filter((name) => !written.includes(name));
    expect(more.filter((name) => name !== "cache/else")).toEqual([]);
  });

  // Without `force` the test hears whether the folder was there, and of no name in it.
  it("is none either when the test made it", () => {
    const body = `fs.rmSync(d,${all});fs.mkdirSync(d);fs.writeFileSync(d+"/f","1");fs.readFileSync(d+"/f");`;
    for (const remove of [
      `await fs.promises.rm(d,{recursive:true});`,
      `fs.rmSync(d,{recursive:true});`,
      call("{recursive:true}"),
      `await fs.promises.rm(d,${all});`,
    ]) {
      const seen = inOld(body + remove);
      const own = (name: string) => name !== "cache/old" || remove.includes("force");
      expect(seen.proven).toEqual(written);
      expect(seen.rewritten.filter(own)).toEqual(written);
      // It can list its own files too.
      const listed = inOld(`${body}fs.readdirSync(d);${remove}`);
      expect(listed.rewritten.filter(own)).toEqual(written);
    }
  });

  // Here the native `rmSync` of a later Node has no look of its own, and the test none either.
  it.each([
    "await fs.promises.rm(d,{recursive:true});",
    call("{recursive:true}"),
    `await fs.promises.rm(d,{recursive:true,get force(){return true}});`,
    `fs.existsSync(d);await fs.promises.rm(d,${all});`,
    `fs.statSync(d);${call(all)}`,
    `fs.existsSync(d+"/no");${call(all)}`,
    `(await import("node:child_process")).execFileSync("/bin/ls",[d]);await fs.promises.rm(d,${all});`,
    `const gone=fs.promises.rm(d,${all});(await import("node:child_process")).execFileSync("/bin/ls",["cache"]);await gone;`,
  ])("is looked into if the test can learn something by it: %s", (body) => {
    const seen = inOld(body);
    expect(seen.rewritten).toContain("cache/old");
    expect(seen.unlisted).not.toContain("cache/old");
    expect(seen.proven).not.toContain("cache/old");
  });

  const removals = [`fs.rmSync(d,${all});`, `await fs.promises.rm(d,${all});`, call(all)];
  // The review of 032-1380: a listing of a folder that the run also removed was in no field.
  it.each(
    removals.flatMap((remove) =>
      [
        "fs.readdirSync(d);",
        "fs.readdirSync(d,{withFileTypes:true});",
        "fs.readdirSync(d,{recursive:true});",
        "await fs.promises.readdir(d);",
        "await new Promise((r)=>fs.readdir(d,r));",
        "fs.opendirSync(d).closeSync();",
        "for await(const _ of await fs.promises.opendir(d));",
        'fs.readdirSync(d+"/sub");',
        'fs.symlinkSync("old","cache/link");fs.readdirSync("cache/link");',
        'fs.readdirSync(d);fs.writeFileSync(d+"/f","1");',
      ].map((look) => look + remove),
    ),
  )("stays an input if the test listed it: %s", (body) => {
    const seen = inOld(body);
    expect(seen.rewritten).toContain("cache/old");
    expect(seen.unlisted).not.toContain("cache/old");
    expect(seen.proven).not.toContain("cache/old");
  });

  it.each([
    `const gone=fs.promises.rm(d,${all});fs.readdirSync(d);await gone;`,
    `const gone=new Promise((r)=>fs.rm(d,${all},r));fs.readdirSync(d+"/sub");await gone;`,
  ])("stays an input if the test listed it beside the removal: %s", (body) => {
    const seen = inOld(body);
    expect(seen.rewritten).toContain("cache/old");
    expect(seen.unlisted).not.toContain("cache/old");
  });

  // Node reads an option of the first by a call of the test, and does not see the second one.
  it.each(removals)("is looked into with options that are not plain: %s", (remove) => {
    const own = remove.replace(all, "o");
    const list = "{recursive:true,force:true,get maxRetries(){fs.readdirSync(d);return 0}}";
    const listed = inOld(`const o=${list};${own}`);
    expect(listed.rewritten).toContain("cache/old");
    expect(listed.unlisted).not.toContain("cache/old");
    if (remove.startsWith("fs.rmSync")) return; // the native one tells nothing of it
    const hidden = "Object.defineProperty({force:true},'recursive',{value:true})";
    const file = own.replace("(d,", "(d+'/f',");
    expect(inOld(`const o=${hidden};${file}`, "").rewritten).toContain("cache/old/f");
  });

  it.each(removals)("leaves a listing of the folder above it: %s", (remove) => {
    expect(inOld(`fs.readdirSync("cache");${remove}`).read).toContain("cache");
  });

  it.each(["fs.rm(d+'/f',{force:true},r)", "fs.promises.rm(d+'/f',{force:true}).then(r)"])(
    "asks for the kind of what it may not remove: %s",
    (remove) => {
      const seen = inOld(`await new Promise((r)=>${remove});`, "");
      expect(seen.rewritten).toContain("cache/old/f");
      expect(seen.proven).toEqual([]);
    },
  );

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
    if (name === "cache/old") expect(seen.unlisted).not.toContain(name);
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

  it.each([
    "Object.freeze(Error);",
    'Object.defineProperty(Error,"stackTraceLimit",{value:5,writable:false,configurable:true});',
    'Object.defineProperty(Error,"stackTraceLimit",{get:()=>5,configurable:true});',
    'Object.defineProperty(Error,"prepareStackTrace",{get:()=>undefined,configurable:true});',
    'Object.defineProperty(Error,"prepareStackTrace",{value:undefined,writable:false,configurable:true});',
    "delete Error.stackTraceLimit;",
    "Object.preventExtensions(Error);",
    "",
  ])("leaves `Error` as the test made it: %s", (change) => {
    const body = `${change}
      const own=()=>JSON.stringify(["prepareStackTrace","stackTraceLimit"].map((n)=>{
        const at=Object.getOwnPropertyDescriptor(Error,n);return at?[typeof at.get,at.value,at.writable,at.configurable,at.enumerable]:null}));
      const before=own();
      for(const rm of [()=>fs.promises.rm("a",${all}),()=>new Promise((r,x)=>fs.rm("b",${all},(e)=>e?x(e):r())),async()=>fs.rmSync("c",${all})])await rm();
      process.stdout.write(String(own()===before)+["a","b","c"].map((n)=>fs.existsSync(n)));`;
    const files = Object.fromEntries(["a/f", "b/sub/f", "c/f"].map((name) => [name, "1"]));
    const main = { ...files, "main.mjs": `import fs from "node:fs";${body}` };
    expect(observe(main).stdout).toBe("truefalse,false,false");
  });

  it("leaves Node's promise of a path that it does not record", () => {
    // Each `.` is a turn that the promise takes to settle.
    const main = `import fs from "node:fs";
      for(const p of [5,"node_modules/no\\0"]){let on=true;const gone=fs.promises.rm(p).then(()=>{},()=>{}).then(()=>{on=false});
      for(let i=0;on&&i<9;i++){process.stdout.write(".");await null}process.stdout.write("|");await gone}`;
    const plain = observe({ "main.mjs": main }, "main.mjs", { off: true }).stdout;
    expect(observe({ "main.mjs": main }).stdout).toBe(plain);
    expect(plain).toMatch(/^\.{2,8}\|/);
  });
});
