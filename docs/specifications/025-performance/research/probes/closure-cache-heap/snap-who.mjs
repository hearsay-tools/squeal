// Throwaway: ../daemon-alloc/snap-summary.mjs with --who folding array indices and object ids in the
// retainer chains and printing the total count (closure-cache-heap.md).
// Original header: what a heap snapshot holds, by self size: per node type and constructor name; arrays,
// strings and maps' backing stores grouped by what holds them (the first retainer's type and name
// with the edge name); the most repeated strings. Self size only (no retained sizes). Reads the
// file as a buffer (a snapshot over 512 MB is longer than a string can be).
// Usage: node --max-old-space-size=12000 snap-summary.mjs <file.heapsnapshot> [--top N]
import { readFileSync } from "node:fs";
const [file] = process.argv.slice(2);
const top = Number(process.argv.includes("--top") ? process.argv[process.argv.indexOf("--top") + 1] : 25);
const buf = readFileSync(file);
const find = (s, from = 0) => { const i = buf.indexOf(s, from); if (i < 0) throw new Error(`no ${s}`); return i + Buffer.byteLength(s); };
const numbers = (start) => { // a JSON array of non-negative integers starting after '['
  let n = 0; for (let i = start; buf[i] !== 93; i++) if (buf[i] === 44) n++;
  const out = new Float64Array(n + 1); let k = 0, v = 0, any = false, i = start;
  for (; buf[i] !== 93; i++) { const c = buf[i]; if (c >= 48 && c <= 57) { v = v * 10 + c - 48; any = true; } else if (c === 44) { out[k++] = v; v = 0; any = false; } }
  if (any) out[k++] = v;
  return { arr: out.subarray(0, k), end: i };
};
const metaEnd = find('"nodes":[');
const head = JSON.parse(buf.subarray(buf.indexOf("{"), buf.lastIndexOf("}", metaEnd) + 1).toString("utf8") + "}");
const m = head.snapshot.meta;
const nodes = numbers(metaEnd).arr;
const edgesAt = find('"edges":['); const edges = numbers(edgesAt).arr;
const strAt = find('"strings":[') - 1;
let depth = 0, end = strAt; for (; end < buf.length; end++) { const c = buf[end]; if (c === 34) { end++; while (buf[end] !== 34) { if (buf[end] === 92) end++; end++; } } else if (c === 91) depth++; else if (c === 93 && --depth === 0) break; }
const strings = JSON.parse(buf.subarray(strAt, end + 1).toString("utf8"));
const F = m.node_fields.length, EF = m.edge_fields.length, types = m.node_types[0], etypes = m.edge_types[0];
const iType = m.node_fields.indexOf("type"), iName = m.node_fields.indexOf("name"), iSize = m.node_fields.indexOf("self_size"), iEdges = m.node_fields.indexOf("edge_count");
const eType = m.edge_fields.indexOf("type"), eName = m.edge_fields.indexOf("name_or_index"), eTo = m.edge_fields.indexOf("to_node");
const N = nodes.length / F;
const label = (n) => { const t = types[nodes[n * F + iType]], name = strings[nodes[n * F + iName]]; return t === "object" || t === "native" || t === "closure" ? `${t}:${name}` : t; };
const by = new Map(), str = new Map(); let total = 0;
for (let n = 0; n < N; n++) {
  const size = nodes[n * F + iSize]; total += size;
  const k = label(n); const b = by.get(k) ?? { n: 0, bytes: 0 }; b.n++; b.bytes += size; by.set(k, b);
  const t = types[nodes[n * F + iType]];
  if (t === "string" || t === "concatenated string" || t === "sliced string") { const s = strings[nodes[n * F + iName]]; const v = s.length > 100 ? s.slice(0, 100) + "..." : s; const e = str.get(v) ?? { n: 0, bytes: 0 }; e.n++; e.bytes += size; str.set(v, e); }
}
// First retainer (by edge order) of every array, string and hidden backing store, skipping weak edges.
const owner = new Int32Array(N).fill(-1), ownerEdge = new Array(N);
for (let n = 0, e = 0; n < N; n++) {
  const count = nodes[n * F + iEdges];
  for (let j = 0; j < count; j++, e += EF) {
    const to = edges[e + eTo] / F; if (owner[to] !== -1) continue;
    const et = etypes[edges[e + eType]]; if (et === "weak") continue;
    owner[to] = n; ownerEdge[to] = et === "element" || et === "hidden" ? `[${et}]` : String(strings[edges[e + eName]] ?? edges[e + eName]);
  }
}
const held = new Map();
for (let n = 0; n < N; n++) {
  const t = types[nodes[n * F + iType]]; if (t !== "array" && t !== "string" && t !== "hidden" && t !== "concatenated string") continue;
  const o = owner[n]; let k = o < 0 ? "(none)" : `${label(o)} .${ownerEdge[n]}`;
  if (o >= 0 && types[nodes[o * F + iType]] === "array" && owner[o] >= 0) k = `${label(owner[o])} .${ownerEdge[o]} > ${k}`;
  const key = `${t} held by ${k}`; const b = held.get(key) ?? { n: 0, bytes: 0 }; b.n++; b.bytes += nodes[n * F + iSize]; held.set(key, b);
}
const mb = (b) => +(b / 1048576).toFixed(1);
// --who <edge>: objects that have a property <edge>, by their retainer chain four levels up.
if (process.argv.includes("--who")) {
  const want = process.argv[process.argv.indexOf("--who") + 1];
  const has = new Uint8Array(N);
  for (let n = 0, e = 0; n < N; n++) { const count = nodes[n * F + iEdges]; for (let j = 0; j < count; j++, e += EF) if (etypes[edges[e + eType]] === "property" && strings[edges[e + eName]] === want) has[n] = 1; }
  const chains = new Map();
  let total = 0;
  for (let n = 0; n < N; n++) if (has[n]) { total++; let k = label(n), o = n; for (let d = 0; d < 5 && owner[o] >= 0; d++) { k = `${label(owner[o])}.${ownerEdge[o]} > ` + k; o = owner[o]; } k = k.replace(/array\.\d+/g, "array.*").replace(/@\d+/g, "@*").replace(/\.\d+ \//g, ".* /"); const b = chains.get(k) ?? { n: 0, bytes: 0 }; b.n++; b.bytes += nodes[n * F + iSize]; chains.set(k, b); }
  console.log(`== ${total} objects with .${want}, by retainer chain (array indices and ids folded)`);
  for (const [k, v] of [...chains].sort((a, b) => b[1].n - a[1].n).slice(0, 12)) console.log(`${String(v.n).padStart(8)}  ${k.slice(0, 300)}`);
  process.exit(0);
}
console.log(JSON.stringify({ totalMB: mb(total), nodes: N }));
console.log("\n== by type/constructor (self size)");
for (const [k, v] of [...by].sort((a, b) => b[1].bytes - a[1].bytes).slice(0, top)) console.log(`${String(mb(v.bytes)).padStart(8)} MB ${String(v.n).padStart(9)}  ${k}`);
console.log("\n== arrays, strings and backing stores by first retainer");
for (const [k, v] of [...held].sort((a, b) => b[1].bytes - a[1].bytes).slice(0, top)) console.log(`${String(mb(v.bytes)).padStart(8)} MB ${String(v.n).padStart(9)}  ${k.slice(0, 160)}`);
const strs = [...str].filter(([, v]) => v.n > 1).sort((a, b) => b[1].bytes - a[1].bytes);
const dupBytes = strs.reduce((a, [, v]) => a + v.bytes * (v.n - 1) / v.n, 0);
console.log(`\n== strings: ${str.size} distinct; bytes in copies beyond the first: ${mb(dupBytes)} MB`);
for (const [k, v] of strs.slice(0, 12)) console.log(`${String(mb(v.bytes)).padStart(8)} MB ${String(v.n).padStart(8)}x  ${JSON.stringify(k).slice(0, 110)}`);
