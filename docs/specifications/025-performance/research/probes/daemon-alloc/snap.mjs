// Throwaway (sandbox only): one heap snapshot of a running daemon through the inspector
// (HeapProfiler.takeHeapSnapshot, streamed chunks), written to <out>. The snapshot forces a full
// collection first, so it holds what is live. Usage: node snap.mjs <pid> <out> <port>
import { createWriteStream } from "node:fs";
const [pid, out, port = "9229"] = process.argv.slice(2);
process.kill(Number(pid), "SIGUSR1");
let url = null;
for (let i = 0; i < 50 && url === null; i++) {
  await new Promise((r) => setTimeout(r, 200));
  try { url = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json())[0].webSocketDebuggerUrl; } catch {}
}
if (url === null) { console.error("no inspector"); process.exit(1); }
const ws = new WebSocket(url); const file = createWriteStream(out);
await new Promise((r) => ws.addEventListener("open", r, { once: true }));
let id = 0; const waits = new Map();
ws.addEventListener("message", (e) => { const m = JSON.parse(e.data); if (m.method === "HeapProfiler.addHeapSnapshotChunk") file.write(m.params.chunk); else if (m.id && waits.has(m.id)) { waits.get(m.id)(m); waits.delete(m.id); } });
const call = (method, params = {}) => new Promise((r) => { const n = ++id; waits.set(n, r); ws.send(JSON.stringify({ id: n, method, params })); });
const t0 = Date.now();
await call("HeapProfiler.enable");
await call("HeapProfiler.takeHeapSnapshot", { reportProgress: false, captureNumericValue: false });
await new Promise((r) => file.end(r));
console.log(JSON.stringify({ snapshot: out, ms: Date.now() - t0 }));
ws.close(); process.exit(0);
