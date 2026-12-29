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

it("a successful first write and matching read in a written folder", () => {
  const row = (body: string) =>
    observe({
      "cache/nested/out": "old",
      "main.mjs": [
        'import fs from "node:fs";',
        'fs.mkdirSync("cache/nested", {recursive:true});',
        'const f="cache/nested/out";',
        'const read=()=>fs.readFileSync(f,"utf8");',
        'const write=()=>fs.writeFileSync(f,"mine");',
        body,
      ].join("\n"),
    }).inputs[0]?.verifiedScratch;
  expect(row("write(); read();")).toEqual(["cache/nested/out"]);
  expect(row("read(); write(); read();")).toBeUndefined();
  expect(row("write(); read(); read();")).toBeUndefined();
  expect(row("write(); write(); read();")).toBeUndefined();
  expect(row('write(); fs.readFileSync("cache/../" + f, "utf8");')).toBeUndefined();
  expect(row('fs.readdirSync("cache/nested"); write(); read();')).toBeUndefined();
  expect(row('fs.appendFileSync(f, "mine"); read();')).toBeUndefined();
  // No second in-scope writer, just another set of bytes between write and read.
  expect(
    row(
      'write(); fs.mkdirSync("node_modules"); fs.linkSync(f,"node_modules/link"); fs.writeFileSync("node_modules/link","other"); read();',
    ),
  ).toBeUndefined();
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
    "write();read();fs.statSync(f);",
    "write();read();await new Promise(r=>setImmediate(r));read();",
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
