#!/usr/bin/env node
// Throwaway (031 boat-api-and-live). A create whose client goes away before the answer: it
// sends POST /sandboxes with an Idempotency-Key and a label, then destroys the socket 150 ms
// later, as a daemon killed mid-acquire would. Prints the key so the caller can recover.
// Usage: node abort-create.mjs <name> <idempotency key>
import http from "node:http";
const [name, key] = process.argv.slice(2);
const url = new URL((process.env.BOAT_API_URL ?? "https://boat.dev") + "/api/v1/sandboxes");
const body = JSON.stringify({ type: "small", noEnv: true, ttlSeconds: 1800, name, labels: { "squeal-research": "031-01", "squeal-acquire": key } });
const req = http.request(url, { method: "POST", headers: { Authorization: `Bearer ${process.env.BOAT_API_KEY ?? ""}`, "Content-Type": "application/json", "Idempotency-Key": key } }, (res) => {
  console.log(JSON.stringify({ unexpected: "answer arrived before abort", status: res.statusCode }));
  res.resume();
});
req.on("error", (e) => console.log(JSON.stringify({ at: new Date().toISOString(), aborted: e.code ?? e.message })));
req.end(body);
setTimeout(() => req.destroy(new Error("client gone")), 150);
