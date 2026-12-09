#!/usr/bin/env node
// Throwaway (031 boat-api-and-live). One boat.dev API call through node:http, the way a
// zero-dependency provider would make it. Base: BOAT_API_URL (the local credential-injecting
// proxy, plain http) + /api/v1. The bearer is whatever BOAT_API_KEY holds; on this host that is a
// placeholder the proxy replaces. Never prints the request headers. Prints one JSON line:
// { method, path, status, ms, headers (rate-limit and retry ones), body (redacted) }.
// Usage: node api.mjs <METHOD> <path> [json-body] [--idem <key>] [--confirm <id>]
import http from "node:http";
import https from "node:https";
import { createHash } from "node:crypto";

const args = process.argv.slice(2);
const opt = (name) => {
  const i = args.indexOf(name);
  if (i < 0) return undefined;
  const v = args[i + 1];
  args.splice(i, 2);
  return v;
};
const idem = opt("--idem");
const confirm = opt("--confirm");
const [method, path, body] = args;
const base = new URL((process.env.BOAT_API_URL ?? "https://boat.dev") + "/api/v1" + path);
const lib = base.protocol === "https:" ? https : http;
const headers = { Accept: "application/json", Authorization: `Bearer ${process.env.BOAT_API_KEY ?? ""}` };
if (body !== undefined) headers["Content-Type"] = "application/json";
if (idem) headers["Idempotency-Key"] = idem;
if (confirm) headers["X-Ascii-Confirm-Delete"] = confirm;

const hash = (s) => "#" + createHash("sha256").update(String(s)).digest("hex").slice(0, 8);
// Drop personal and secret-bearing fields; replace addresses and host keys by a short hash so
// a later call can be compared without committing them.
function redact(v, k = "") {
  if (Array.isArray(v)) return v.map((x) => redact(x, k));
  if (v && typeof v === "object") {
    const o = {};
    for (const [key, val] of Object.entries(v)) {
      if (/email|createdBy|desktopUrl|token|secret|login|displayName|identifier|avatar|subdomain|^url$|password/i.test(key)) o[key] = val == null ? val : "<redacted>";
      else if (/^(ip|machineIp|sshEndpoint|hostKey|address)$/.test(key)) o[key] = val == null ? val : `${key === "hostKey" ? String(val).split(" ")[0] + " " : ""}${hash(val)}`;
      else o[key] = redact(val, key);
    }
    return o;
  }
  return v;
}

const t0 = performance.now();
const req = lib.request(base, { method, headers }, (res) => {
  let data = "";
  res.on("data", (c) => (data += c));
  res.on("end", () => {
    const ms = Math.round(performance.now() - t0);
    let parsed;
    try { parsed = JSON.parse(data); } catch { parsed = data.slice(0, 300); }
    const h = {};
    for (const [k, v] of Object.entries(res.headers)) if (/ratelimit|retry-after|content-type|x-request-id/i.test(k)) h[k] = v;
    console.log(JSON.stringify({ at: new Date().toISOString(), method, path, status: res.statusCode, ms, headers: h, body: redact(parsed) }));
  });
});
req.on("error", (e) => { console.log(JSON.stringify({ method, path, error: e.code ?? e.message, ms: Math.round(performance.now() - t0) })); process.exitCode = 1; });
if (body !== undefined) req.write(body);
req.end();
