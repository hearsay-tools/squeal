#!/usr/bin/env node
// Throwaway (031 boat-api-and-live). Authorizes a public key on a running sandbox
// (POST /sandboxes/{id}/sshkey), pins the host key the API returned in a per-sandbox
// known_hosts file under <dir> with HostKeyAlias=<id>, and writes <dir>/<id>.args: the plain
// ssh arguments (one per line) a provider would pass. Prints only a redacted summary.
// Usage: node sshkey.mjs <id> <public key file> <private key file> <dir>
import http from "node:http";
import https from "node:https";
import { readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";

const [id, pub, priv, dir] = process.argv.slice(2);
const url = new URL((process.env.BOAT_API_URL ?? "https://boat.dev") + `/api/v1/sandboxes/${id}/sshkey`);
const lib = url.protocol === "https:" ? https : http;
const body = JSON.stringify({ key: readFileSync(pub, "utf8").trim() });
const hash = (s) => "#" + createHash("sha256").update(String(s)).digest("hex").slice(0, 8);
const t0 = performance.now();
const req = lib.request(url, { method: "POST", headers: { Authorization: `Bearer ${process.env.BOAT_API_KEY ?? ""}`, "Content-Type": "application/json" } }, (res) => {
  let data = "";
  res.on("data", (c) => (data += c));
  res.on("end", () => {
    const ms = Math.round(performance.now() - t0);
    let j;
    try { j = JSON.parse(data); } catch { j = { raw: data.slice(0, 200) }; }
    if (res.statusCode !== 200) {
      console.log(JSON.stringify({ at: new Date().toISOString(), id, status: res.statusCode, ms, code: j.code, message: j.message, details: j.error?.details }));
      process.exitCode = 1;
      return;
    }
    let host = j.machineIp, port = "22";
    if (j.sshEndpoint) { const i = j.sshEndpoint.lastIndexOf(":"); host = j.sshEndpoint.slice(0, i); port = j.sshEndpoint.slice(i + 1); }
    const kh = `${dir}/known_hosts_${id}`;
    writeFileSync(kh, `${id} ${j.hostKey}\n`);
    const args = ["-p", port, "-i", priv, "-o", "IdentitiesOnly=yes", "-o", "StrictHostKeyChecking=yes", "-o", `UserKnownHostsFile=${kh}`, "-o", `HostKeyAlias=${id}`, `${j.sshUser ?? "user"}@${host}`];
    writeFileSync(`${dir}/${id}.args`, args.join("\n") + "\n");
    console.log(JSON.stringify({ at: new Date().toISOString(), id, status: 200, ms, keys: Object.keys(j), sshUser: j.sshUser, machineIp: j.machineIp && hash(j.machineIp), sshEndpoint: j.sshEndpoint && hash(j.sshEndpoint), endpointPort: port, hostKeyType: String(j.hostKey).split(" ")[0], hostKey: hash(j.hostKey) }));
  });
});
req.on("error", (e) => { console.log(JSON.stringify({ id, error: e.code ?? e.message })); process.exitCode = 1; });
req.end(body);
