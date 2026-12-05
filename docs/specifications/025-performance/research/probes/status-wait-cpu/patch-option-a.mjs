// Throwaway probe (row 025-47), option A: a listed test file's path asks
// nothing about "not run" (kindOf ignores it when the file is listed), so its
// read builds no status header. Usage: node patch-option-a.mjs <bundle> <out bundle>
import { readFileSync, writeFileSync } from "node:fs";

const [src, out] = process.argv.slice(2);
const text = readFileSync(src, "utf8");
const a = "const kind = kindOf2(own2.length > 0, rel2 !== null && notRun(rel2), hits.length > 0);";
const b = "const kind = kindOf2(own2.length > 0, own2.length === 0 && rel2 !== null && notRun(rel2), hits.length > 0);";
if (text.split(a).length !== 2) throw new Error("expected one kindOf2 call");
writeFileSync(out, text.replace(a, b));
console.log(`wrote ${out}`);
