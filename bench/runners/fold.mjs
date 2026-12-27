// perf script on stdin -> "thread;frame;frame count" lines, root first.
import { createInterface } from "node:readline";
const n = new Map(); let head = null, stack = [];
const flush = () => { if (head) { const k = [head, ...stack.reverse()].join(";"); n.set(k, (n.get(k) ?? 0) + 1); } head = null; stack = []; };
for await (const l of createInterface({ input: process.stdin })) {
  if (!l.trim()) flush();
  else if (/^\S/.test(l)) { flush(); head = l.trim().replace(/\s+\d+(\/\d+)?:?\s*$/, ""); }
  else stack.push(l.trim().replace(/^[0-9a-f]+ /, "").replace(/\+0x[0-9a-f]+$/, "").replace(/::h[0-9a-f]{16}$/, "").replaceAll(";", ","));
}
flush(); for (const [k, v] of n) console.log(k, v);
