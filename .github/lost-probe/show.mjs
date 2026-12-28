import { readFileSync } from "node:fs";
const [f, n, t] = process.argv.slice(2); const r = JSON.parse(readFileSync(f)).rounds.find((r) => r.n === Number(n));
for (const [at, w, x] of r.events) console.log(at, w, JSON.stringify(x)?.slice(0, 900));
if (t) for (const [k, v] of Object.entries(r.texts)) if (t === "all" || k === t) console.log(`--- ${k}\n${v}`);
console.log(r.ssh.map((l) => l.slice(0, 110)).join("\n"));
