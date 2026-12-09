#!/usr/bin/env node
// Throwaway (031 boat-api-and-live). Polls GET /sandboxes/{id} every second and prints each
// change of state, stop.status, hydrated or health with the seconds since start, until the
// state is one of the given ones (or a 404), or the timeout passes.
// Usage: node wait.mjs <id> <timeoutSeconds> <state>...
import http from "node:http";
import https from "node:https";
const [id, timeout, ...want] = process.argv.slice(2);
const url = new URL((process.env.BOAT_API_URL ?? "https://boat.dev") + `/api/v1/sandboxes/${id}`);
const lib = url.protocol === "https:" ? https : http;
const get = () => new Promise((resolve) => {
  const req = lib.request(url, { headers: { Authorization: `Bearer ${process.env.BOAT_API_KEY ?? ""}` } }, (res) => {
    let d = ""; res.on("data", (c) => (d += c)); res.on("end", () => { let j = {}; try { j = JSON.parse(d); } catch {} resolve({ status: res.statusCode, j }); });
  });
  req.on("error", (e) => resolve({ status: 0, j: { code: e.code } }));
  req.end();
});
const t0 = Date.now();
let last = "";
for (;;) {
  const { status, j } = await get();
  const s = j.sandbox ?? {};
  const line = status === 200 ? `state=${s.state} stop=${s.stop?.status ?? "-"} hydrated=${s.hydrated} health=${s.health} setup=${s.setupStatus} error=${s.error ?? "-"}` : `http ${status} ${j.code ?? ""}`;
  if (line !== last) { console.log(`${((Date.now() - t0) / 1000).toFixed(1)}s ${line}`); last = line; }
  if (status === 404 || want.includes(s.state)) break;
  if ((Date.now() - t0) / 1000 > Number(timeout)) { console.log("timeout"); break; }
  await new Promise((r) => setTimeout(r, 1000));
}
