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

describe("proof of a read under mkdtemp", { timeout: 60_000 }, () => {
  it.each([
    sync,
    'const d=await fs.promises.mkdtemp("cache/nested/s-");',
    'const d=await new Promise(r=>fs.mkdtemp("cache/nested/s-", (_,d)=>r(d)));',
  ])("%s", (make) => {
    const { file, proof } = observed("write();read();", make);
    expect(proof).toEqual([file]);
  });

  it.each([
    "fs.existsSync(f);write();read();",
    "write();read();fs.statSync(f);",
    'write();read();fs.readdirSync("cache/nested");',
    "write();read();fs.readdirSync(d);",
    'write();execFileSync("/bin/sh",["-c",\'printf other > "$1"\',"sh",f]);read();',
    'write();read();fs.writeFileSync(f,"extra",{flag:"a"});read();',
    'write();read();execFileSync(process.execPath,["-e","require(\'fs\').readFileSync(process.argv[1])",f]);',
  ])("not %s", (body) => {
    expect(observed(body).proof).toBeUndefined();
  });

  it("not a made-up name", () => {
    const make = 'const d="cache/nested/"+crypto.randomUUID();fs.mkdirSync(d);';
    expect(observed("write();read();", make).proof).toBeUndefined();
  });
});
