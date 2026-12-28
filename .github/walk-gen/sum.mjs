import { readFileSync } from "node:fs";
const rows = process.argv.slice(2).flatMap((f) => readFileSync(f, "utf8").trim().split("\n").filter(Boolean).map((l) => JSON.parse(l)));
const n = (l, f) => { const m = {}; for (const x of l) for (const k of [f(x)].flat()) m[k] = (m[k] ?? 0) + 1; return Object.entries(m).sort((a, b) => b[1] - a[1]).map(([k, v]) => `${k} ${v}`).join(", "); };
const w = rows.filter((r) => r.way && !r.blind), wrong = w.filter((r) => r.equal && !r.always.length && !r.same);
console.log("bases that fail alone", rows.filter((r) => r.error).length, "| harness", rows.filter((r) => r.harness).length, "| comparisons", w.length);
console.log("other walk", w.filter((r) => !r.same).length, "| of these: always walked", w.filter((r) => !r.same && r.always.length).length, "| told by the listed paths", w.filter((r) => !r.same && !r.always.length && !r.listed).length, "| told only by the fingerprint", w.filter((r) => !r.same && !r.always.length && r.listed && !r.equal).length, "| WRONG", wrong.length);
console.log("same walk", w.filter((r) => r.same).length, "| taken", w.filter((r) => r.same && r.equal && !r.always.length).length);
console.log("blind", rows.filter((r) => r.blind && !r.always.length).length, "| in always-walked and equal and other:", w.filter((r) => r.equal && r.always.length && !r.same).length, "by", n(w.filter((r) => r.equal && r.always.length && !r.same), (r) => r.always));
console.log("wrong by piece:", n(wrong, (r) => r.pieces)); console.log("wrong by change:", n(wrong, (r) => r.kind));
console.log("errors:", n(rows.filter((r) => r.error || r.harness), (r) => (r.error ?? r.harness).slice(0, 110)));
for (const r of wrong.slice(0, 12)) { const f = (a, b) => a.paths.filter((p) => !b.paths.includes(p)).slice(0, 6); console.log(JSON.stringify([r.seed, r.k, r.way, r.pieces, r.kind, r.what, r.diff && r.diff.y ? { only_x: f(r.diff.x, r.diff.y), only_y: f(r.diff.y, r.diff.x), pk: JSON.stringify(r.diff.x.packages) !== JSON.stringify(r.diff.y.packages) } : r.yError])); }
for (const r of rows.filter((r) => r.blind && !r.always.length).slice(0, 5)) console.log("blind", JSON.stringify([r.seed, r.k, r.pieces, r.kind, r.what, r.yError]));
console.log("always walked for:", n(w.filter((r) => r.always.length), (r) => r.always), "of", w.length);
