// Throwaway (029 proxmox-api-and-live). How Node reaches a Proxmox-like HTTPS API whose
// certificate is signed by a private CA and names the host ("pve2"), not the address dialled.
// Makes a CA and a leaf with openssl in a temp dir, serves on 127.0.0.1, tries each client way.
//   node tls-probe.mjs        (run on Node 22.19.0 and 26.13.0)
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import https from "node:https";
import tls from "node:tls";
import crypto from "node:crypto";
import { tmpdir } from "node:os";
import { join } from "node:path";
const d = mkdtempSync(join(tmpdir(), "sq029-tls-"));
const o = (...a) => execFileSync("openssl", a, { cwd: d, stdio: ["ignore", "pipe", "pipe"] });
o("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-keyout", "ca.key", "-out", "ca.pem", "-days", "2", "-subj", "/CN=Proxmox Virtual Environment");
o("req", "-newkey", "rsa:2048", "-nodes", "-keyout", "leaf.key", "-out", "leaf.csr", "-subj", "/CN=pve2.example");
writeFileSync(join(d, "ext"), "subjectAltName=DNS:pve2,DNS:localhost,IP:127.0.0.1\n");
writeFileSync(join(d, "ext-noip"), "subjectAltName=DNS:pve2\n");
o("x509", "-req", "-in", "leaf.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial", "-out", "leaf.pem", "-days", "2", "-extfile", "ext-noip");
const ca = readFileSync(join(d, "ca.pem"), "utf8");
const leaf = readFileSync(join(d, "leaf.pem"), "utf8");
const server = https.createServer({ key: readFileSync(join(d, "leaf.key")), cert: leaf }, (q, s) => {
  s.writeHead(401, { "content-type": "application/json" }); s.end('{"data":null}');
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const port = server.address().port;
const res = (name, p) => p.then((x) => console.log(JSON.stringify({ node: process.version, case: name, ok: true, status: x })),
  (e) => console.log(JSON.stringify({ node: process.version, case: name, ok: false, error: e.code ?? e.cause?.code ?? String(e) })));
const get = (opts) => new Promise((resolve, reject) => {
  const q = https.request({ host: "127.0.0.1", port, path: "/api2/json/version", ...opts }, (s) => { s.resume(); resolve(s.statusCode); });
  q.on("error", reject); q.end();
});
await res("fetch, default trust", fetch(`https://127.0.0.1:${port}/api2/json/version`).then((r) => r.status));
await res("https.request, ca only (address not in SAN)", get({ ca }));
await res("https.request, ca + servername pve2", get({ ca, servername: "pve2" }));
await res("https.request, ca + checkServerIdentity(name pve2)", get({ ca, checkServerIdentity: (_h, cert) => tls.checkServerIdentity("pve2", cert) }));
await res("https.request, leaf pinned as ca + servername", get({ ca: leaf, servername: "pve2" }));
await res("https.request, rejectUnauthorized false", get({ rejectUnauthorized: false }));
// Fingerprint pin: verify in checkServerIdentity is not reached with rejectUnauthorized false, so
// pin on 'secureConnect' before the request is written (the token header is in the request).
const want = new crypto.X509Certificate(leaf).fingerprint256;
await res("https.request, insecure + fingerprint pin before send", new Promise((resolve, reject) => {
  const sock = tls.connect({ host: "127.0.0.1", port, rejectUnauthorized: false, servername: "pve2" }, () => {
    if (sock.getPeerX509Certificate().fingerprint256 !== want) { sock.destroy(); return reject(new Error("pin mismatch")); }
    const q = https.request({ host: "127.0.0.1", port, path: "/api2/json/version", createConnection: () => sock }, (s) => { s.resume(); resolve(s.statusCode); });
    q.on("error", reject); q.end();
  });
  sock.on("error", reject);
}));
await res("tls.setDefaultCACertificates exists", Promise.resolve(typeof tls.setDefaultCACertificates));
if (typeof tls.setDefaultCACertificates === "function") {
  tls.setDefaultCACertificates([...tls.getCACertificates("default"), ca]);
  await res("fetch after setDefaultCACertificates (address not in SAN)", fetch(`https://127.0.0.1:${port}/api2/json/version`).then((r) => r.status));
  await res("https.request after setDefaultCACertificates + servername", get({ servername: "pve2" }));
}
server.close(); rmSync(d, { recursive: true, force: true });
