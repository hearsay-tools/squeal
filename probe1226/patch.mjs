// PROBE BRANCH ONLY (032-1226): count what a runner host sends. patch.mjs <bundle>...
import { readFileSync, writeFileSync } from "node:fs";
const probe = String.raw`
import { appendFileSync as __append } from "node:fs";
const __seen = new Map();
function __count(m, line) {
  if (!("r" in m) && !("ev" in m)) return;
  const len = (v) => (v === undefined ? 0 : Buffer.byteLength(JSON.stringify(v)));
  const out = { at: Date.now(), pid: process.pid, bytes: Buffer.byteLength(line), parts: {} };
  const r = "ev" in m ? (m.ev === "coverage" ? m.run : m) : m.r;
  const here = new Map();
  const part = (name, items) => {
    const p = (out.parts[name] ??= { n: 0, bytes: 0, again: 0, ever: 0 });
    let set = here.get(name); if (!set) here.set(name, (set = new Set()));
    let ever = __seen.get(name); if (!ever) __seen.set(name, (ever = new Set()));
    for (const item of items) {
      const text = typeof item === "string" ? item : JSON.stringify(item), b = Buffer.byteLength(text) + (typeof item === "string" ? 3 : 1);
      p.n++; p.bytes += b; if (set.has(text)) p.again += b; if (ever.has(text)) p.ever += b; set.add(text); ever.add(text);
    }
  };
  const whole = (name, v) => { const p = (out.parts[name] ??= { n: 0, bytes: 0, again: 0, ever: 0 }); p.n++; p.bytes += len(v); };
  if ("ev" in m) out.kind = "event " + m.ev;
  else if (r && Array.isArray(r.results) && "end" in r) out.kind = "run";
  else if (r && Array.isArray(r.imports) || r && r.testFile && Array.isArray(r.paths)) out.kind = "closure";
  else if (Array.isArray(r) && r[0] && r[0].checkEnv !== undefined) out.kind = "environment";
  else out.kind = Array.isArray(r) ? "list " + Object.keys(Object(r[0])).slice(0, 4).join(",") : r && typeof r === "object" ? "object " + Object.keys(r).slice(0, 4).join(",") : "small";
  if (r && typeof r === "object" && !Array.isArray(r)) for (const [k, v] of Object.entries(r)) {
    if (out.kind === "run") {
      if (k === "completedFiles") out.files = v.length;
      if (["observed", "loaded", "reads", "environmentObserved"].includes(k) && Array.isArray(v)) {
        for (const row of v) for (const [f, x] of Object.entries(row)) Array.isArray(x) ? part(k + "." + f, x) : whole(k + "." + f, x);
      } else if (k === "proof" || k === "envLoaded") part(k, Object.entries(v ?? {}));
      else whole(k, v);
    } else if (Array.isArray(v)) part(k, v);
    else whole(k, v);
  }
  __append("/home/runner/work/_temp/host.ndjson", JSON.stringify(out) + "\n");
}
`;
for (const file of process.argv.slice(2)) {
  let text = readFileSync(file, "utf8"), n = 0;
  text = text.replace(/function encodeLine\((\w+)\) \{\n  return (`\$\{MARKER\}[^`]*`);\n\}/g, (_, m, t) => (n++, `function encodeLine(${m}) {\n  const __line = ${t};\n  __count(${m}, __line);\n  return __line;\n}`));
  if (n !== 1) throw new Error(`${file}: ${n} places`);
  const at = text.startsWith("#!") ? text.indexOf("\n") + 1 : 0;
  writeFileSync(file, text.slice(0, at) + probe + text.slice(at));
}
