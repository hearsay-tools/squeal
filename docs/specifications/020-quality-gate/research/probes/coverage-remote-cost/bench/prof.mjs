// Throwaway probe: CPU profile of a running daemon's main thread through the inspector
// (SIGUSR1, then Profiler.start/stop over CDP), until <stop-file> exists.
// Usage: node prof.mjs <pid> <out.cpuprofile> <stop-file> <port>
import { existsSync, writeFileSync } from "node:fs";
const [pid, out, stop, port = "9229"] = process.argv.slice(2);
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
await call("Profiler.enable");
await call("Profiler.setSamplingInterval", { interval: 1000 });
const t0 = Date.now();
await call("Profiler.start");
console.log(JSON.stringify({ started: t0 }));
while (!existsSync(stop)) await new Promise((r) => setTimeout(r, 200));
const res = await call("Profiler.stop");
writeFileSync(out, JSON.stringify(res.result.profile));
console.log(JSON.stringify({ stopped: Date.now(), ms: Date.now() - t0 }));
ws.close();
process.exit(0);
