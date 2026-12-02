// Throwaway (sandbox only): allocation-sampling profile of a running daemon's main thread through
// the inspector (SIGUSR1, then HeapProfiler.startSampling over CDP), one profile per phase.
// Objects later collected by minor and major GCs are kept in the profile, so it counts every
// sampled allocation, not only what survives. When <cut-file> holds a new phase name the current
// profile is written to <dir>/heap-<previous phase>.json and sampling starts again; <stop-file> ends it.
// Usage: node hprof.mjs <pid> <dir> <cut-file> <stop-file> <port> [interval-bytes]
import { existsSync, readFileSync, writeFileSync } from "node:fs";
const [pid, dir, cut, stop, port = "9229", interval = "32768"] = process.argv.slice(2);
process.kill(Number(pid), "SIGUSR1");
let url = null;
for (let i = 0; i < 50 && url === null; i++) {
  await new Promise((r) => setTimeout(r, 200));
  try { url = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json())[0].webSocketDebuggerUrl; } catch {}
}
if (url === null) { console.error("no inspector"); process.exit(1); }
const ws = new WebSocket(url);
await new Promise((r) => ws.addEventListener("open", r, { once: true }));
let id = 0; const waits = new Map();
ws.addEventListener("message", (e) => { const m = JSON.parse(e.data); if (m.id && waits.has(m.id)) { waits.get(m.id)(m); waits.delete(m.id); } });
const call = (method, params = {}) => new Promise((r) => { const n = ++id; waits.set(n, r); ws.send(JSON.stringify({ id: n, method, params })); });
const start = async () => {
  const r = await call("HeapProfiler.startSampling", { samplingInterval: Number(interval), includeObjectsCollectedByMajorGC: true, includeObjectsCollectedByMinorGC: true });
  if (r.error) { console.error(JSON.stringify(r.error)); process.exit(1); }
};
const save = async (name) => {
  const r = await call("HeapProfiler.stopSampling");
  writeFileSync(`${dir}/heap-${name}.json`, JSON.stringify(r.result.profile));
  console.log(JSON.stringify({ saved: name, at: Date.now() }));
};
await call("HeapProfiler.enable");
await start();
console.log(JSON.stringify({ started: Date.now() }));
let phase = "boot";
for (;;) {
  await new Promise((r) => setTimeout(r, 200));
  const next = existsSync(cut) ? readFileSync(cut, "utf8").trim() : phase;
  if (existsSync(stop)) { await save(phase); break; }
  if (next !== phase) { await save(phase); phase = next; await start(); }
}
ws.close();
process.exit(0);
