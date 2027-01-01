import { describe, expect, it } from "vitest";
import { observe } from "./helpers.js";

// 032-1136. A fresh directory alone does not say who wrote what the file read.
const sync = 'const d=fs.mkdtempSync("cache/nested/s-");';
function observed(body: string, make = sync) {
  const seen = observe({
    "cache/nested/old": "marker",
    "main.mjs": [
      'import fs from "node:fs";',
      'import {execFileSync} from "node:child_process";',
      'import {Worker} from "node:worker_threads";',
      'import {once} from "node:events";',
      'fs.mkdirSync("cache/nested", {recursive:true});',
      make,
      'const f=d+"/out";',
      'const read=()=>fs.readFileSync(f,"utf8");',
      'const write=()=>fs.writeFileSync(f,"mine");',
      body,
      "fs.rmSync(d,{recursive:true});",
      "process.stdout.write(f);",
    ].join("\n"),
  });
  const row = seen.inputs[0];
  expect(row?.rewritten).toContain(seen.stdout);
  return { file: seen.stdout, proof: row?.verifiedScratch };
}

/** `body` with two names in an old folder that the run did not make: `out` stood there. */
function inOld(body: string) {
  return observe({
    "cache/nested/out": "mine",
    "main.mjs": [
      'import fs from "node:fs";',
      'import {pathToFileURL} from "node:url";',
      'import {execFileSync} from "node:child_process";',
      'const f="cache/nested/out", n="cache/nested/new", e="utf8";',
      // Neither the link nor what goes through it is the test's own to the recorder.
      'fs.mkdirSync("node_modules");fs.symlinkSync("../cache/nested","node_modules/other");',
      'const other=(name,text)=>fs.writeFileSync("node_modules/other/"+name,text);',
      'const gone=(name)=>fs.unlinkSync("node_modules/other/"+name);',
      body,
    ].join("\n"),
  }).inputs[0]?.verifiedScratch;
}
const anew =
  "const d='cache/nested';const anew=()=>{fs.rmSync(d,{recursive:true});fs.mkdirSync(d);};";
const out = ["cache/nested/out"];
const fresh = ["cache/nested/new"];

describe("a file that the test wrote before it asked for it (032-1324)", {
  timeout: 60_000,
}, () => {
  it.each([
    ["fs.writeFileSync(f,'a');fs.readFileSync(f,e);", out],
    ["fs.writeFileSync(f,'a',e);fs.readFileSync(f);", out],
    ["fs.writeFileSync(f,'a');fs.readFileSync(f,{encoding:e});fs.readFileSync(f);", out],
    ["fs.writeFileSync(f,Buffer.from([0,200]));fs.readFileSync(f);", out],
    ["fs.writeFileSync(f,'a');fs.writeFileSync(f,'b');fs.readFileSync(f);", out],
    ["fs.writeFileSync(f,'a');fs.readFileSync(f);fs.writeFileSync(f,'b');fs.readFileSync(f);", out],
    ["fs.writeFileSync(f,'a');fs.readFileSync('cache/../'+f);", out],
    ["fs.writeFileSync(pathToFileURL(f),'a');fs.readFileSync(f);", out],
    [
      "fs.writeFileSync(f,'a');fs.writeFileSync(n,'b');fs.readFileSync(f);fs.readFileSync(n);",
      [...fresh, ...out],
    ],
    ["await fs.promises.writeFile(f,'a');await fs.promises.readFile(f);", out],
    // Node looks at what it removes, which tells the test nothing.
    [`${anew}anew();fs.writeFileSync(f,'a');fs.readFileSync(f);`, out],
    ["fs.writeFileSync(n,'a');fs.existsSync(n);fs.statSync(n);fs.accessSync(n);", fresh],
    [
      "await fs.promises.writeFile(n,'a');await fs.promises.stat(n);await fs.promises.access(n);",
      fresh,
    ],
    ["fs.writeFileSync(n,'a');fs.readFileSync(n);fs.unlinkSync(n);fs.existsSync(n);", fresh],
    [
      "fs.writeFileSync(n,'a');fs.readFileSync(n);fs.rmSync(n);fs.writeFileSync(n,'b');fs.statSync(n);",
      fresh,
    ],
    [
      "fs.writeFileSync(n,'a');fs.readFileSync(n);await fs.promises.unlink(n);fs.existsSync(n);",
      fresh,
    ],
  ])("is no input: %s", (body, names) => {
    expect(inOld(body)).toEqual(names);
  });

  it.each([
    "fs.readFileSync(f);fs.writeFileSync(f,'a');fs.readFileSync(f);",
    "fs.existsSync(n);fs.writeFileSync(n,'a');fs.readFileSync(n);",
    "fs.readdirSync('cache/nested');fs.writeFileSync(n,'a');fs.readFileSync(n);",
    "fs.writeFileSync(n,'a');fs.readFileSync(n);fs.readdirSync('cache/nested');",
    `${anew}fs.readdirSync(d);anew();fs.writeFileSync(f,'a');fs.readFileSync(f);`,
    `${anew}fs.statSync(f);anew();fs.writeFileSync(f,'a');fs.readFileSync(f);`,
    "fs.readdirSync('cache',{recursive:true});fs.writeFileSync(n,'a');fs.readFileSync(n);",
    "fs.appendFileSync(f,'a');fs.readFileSync(f);",
    "fs.writeFileSync(f,'a',{flag:'a'});fs.readFileSync(f);",
    "fs.writeFileSync(f,'a');fs.appendFileSync(f,'b');fs.readFileSync(f);",
    // What a file had before shows in its mode.
    "fs.writeFileSync(f,'a');fs.statSync(f);",
    // The old file says the same as the write that has not ended.
    "const p=fs.promises.writeFile(f,'mine');fs.readFileSync(f);await p;",
    "fs.writeFileSync(n,'export default 1');await import(pathToFileURL(n+'').href).catch(()=>{});fs.readFileSync(n);",
    "fs.writeFileSync(n,'a');fs.copyFileSync(f,n);fs.readFileSync(n);",
    "fs.writeFileSync(n,'mine');fs.renameSync(f,n);fs.readFileSync(n);",
    "fs.writeFileSync(n,'mine');await fs.promises.rename(f,n);fs.readFileSync(n);",
    // Only on one of two ways, and a helper beside it that the test started before.
    "if(fs.readFileSync(f,e)!=='mine')fs.writeFileSync(f,'mine');fs.readFileSync(f);",
    "if(fs.existsSync('cache/none'))fs.writeFileSync(f,'mine');fs.readFileSync(f);",
    "const c=(await import('node:child_process')).spawn('/bin/sh',['-c','printf mine > '+f]);fs.writeFileSync(f,'mine');await new Promise(r=>c.on('close',r));fs.readFileSync(f);",
    "fs.writeFileSync(n,'a');fs.closeSync(fs.openSync(n,'r'));fs.readFileSync(n);",
    "fs.writeFileSync(n,'a');execFileSync(process.execPath,['-e','0']);fs.readFileSync(n);",
    "fs.writeFileSync('cache/link','a');fs.rmSync('cache/link');fs.symlinkSync('nested/out','cache/link');fs.writeFileSync('cache/link','a');fs.readFileSync('cache/link');",
  ])("is one: %s", (body) => {
    expect(inOld(body)).toBeUndefined();
  });

  // Somebody else changes it, before or after a look that proved it.
  const write = "fs.writeFileSync(n,'a');";
  it.each([
    `${write}other('new','b');fs.readFileSync(n);`,
    `${write}other('new','b');fs.readFileSync(n,e);fs.writeFileSync(n,'a');fs.readFileSync(n);`,
    `${write}other('new','b');await fs.promises.readFile(n);`,
    `${write}other('new','b');fs.statSync(n);`,
    `${write}other('new','b');await fs.promises.stat(n);`,
    `${write}fs.readFileSync(n);other('new','b');fs.readFileSync(n);`,
    `${write}fs.readFileSync(n);await new Promise(r=>setImmediate(r));other('new','b');fs.existsSync(n);`,
    `${write}gone('new');fs.existsSync(n);`,
    `${write}gone('new');try{fs.readFileSync(n)}catch{}`,
    `${write}gone('new');await fs.promises.readFile(n).catch(()=>{});`,
    `${write}fs.readFileSync(n);fs.unlinkSync(n);other('new','b');fs.existsSync(n);`,
    "other('new','b');fs.readFileSync(n);",
  ])("is one if somebody else changes it: %s", (body) => {
    expect(inOld(body)).toBeUndefined();
  });

  it("fails as Node does", () => {
    const { stdout } = observe({
      "cache/old": "a",
      "main.mjs": [
        'import fs from "node:fs";',
        'fs.writeFileSync("cache/new","a");fs.mkdirSync("node_modules");fs.symlinkSync("../cache","node_modules/c");fs.unlinkSync("node_modules/c/new");',
        'const said=[];const say=(e)=>said.push(e.code+" "+e.syscall);',
        'try{fs.readFileSync("cache/new")}catch(e){say(e)}',
        'fs.writeFileSync("cache/new","a");fs.unlinkSync("node_modules/c/new");',
        'process.on("unhandledRejection",say);',
        'await fs.promises.readFile("cache/new").catch(say);',
        'fs.writeFileSync("cache/new","a");fs.unlinkSync("node_modules/c/new");',
        'fs.promises.readFile("cache/new");await new Promise(r=>setTimeout(r,50));',
        "process.stdout.write(said.join());",
      ].join("\n"),
    });
    expect(stdout).toBe("ENOENT open,ENOENT open,ENOENT open");
  });
});

describe("proof of a read under mkdtemp", { timeout: 60_000 }, () => {
  it.each([
    sync,
    'const d=await fs.promises.mkdtemp("cache/nested/s-");',
    'const d=await new Promise(r=>fs.mkdtemp("cache/nested/s-", (_,d)=>r(d)));',
  ])("%s", (make) => {
    const { file, proof } = observed("write();read();", make);
    expect(proof).toEqual([file.slice(0, file.lastIndexOf("/")), file]);
  });

  it.each([
    "fs.existsSync(f);write();read();",
    "write();read();await once(new Worker(`require('node:fs').readFileSync(require('node:worker_threads').workerData)`,{eval:true,workerData:f}),'exit');",
    'write();read();fs.readdirSync("cache/nested");',
    "write();read();fs.readdirSync(d);",
    'write();execFileSync("/bin/sh",["-c",\'printf other > "$1"\',"sh",f]);read();',
    'write();read();fs.writeFileSync(f,"extra",{flag:"a"});read();',
    'write();read();execFileSync(process.execPath,["-e","0"],{env:{SQUEAL_OBSERVE:JSON.stringify({out:""})}});',
    'write();read();execFileSync(process.execPath,["-e","require(\'fs\').readFileSync(process.argv[1])",f]);',
  ])("not %s", (body) => {
    expect(observed(body).proof).toBeUndefined();
  });

  it("not a made-up name", () => {
    const make = 'const d="cache/nested/"+crypto.randomUUID();fs.mkdirSync(d);';
    expect(observed("write();read();", make).proof).toBeUndefined();
  });
});
