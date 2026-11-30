import { mkdtempSync, rmSync } from "node:fs";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer, type Server } from "node:tls";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { createProxmoxApi } from "../../../../src/core/runner-host/remote/providers/proxmox/api.js";
import {
  exchange,
  FingerprintMismatch,
  loadTrust,
  sameFingerprint,
  type Trust,
} from "../../../../src/core/runner-host/remote/providers/proxmox/tls.js";
import { makePveCertificates, ProxmoxMock, type PveCertificates } from "./proxmox-api-mock.js";

/*
 * Spec 029 D5.1, D5.2 (row 029-06): each TLS mode against a leaf that
 * names `pve2` only, dialled at 127.0.0.1 (Q2), and the pin checked
 * before one byte of HTTP is written.
 */

let dir: string;
let mock: ProxmoxMock;

beforeAll(async () => {
  dir = mkdtempSync(join(tmpdir(), "sq029-tls-"));
  mock = await ProxmoxMock.start({ dir });
});

afterAll(async () => {
  await mock.close();
  rmSync(dir, { recursive: true, force: true });
});

function api(trust: Trust) {
  return createProxmoxApi({
    apiUrl: mock.url,
    tokenId: mock.tokenId,
    tokenSecretEnv: "PROXMOX_TOKEN_SECRET",
    env: mock.env(),
    trust,
    callMs: 5_000,
  });
}

const reachable = (trust: Trust) => api(trust).nextId();

describe("TLS modes against a leaf naming pve2, dialled at 127.0.0.1", () => {
  it("CA file alone fails: the address is not in the certificate", async () => {
    const trust = loadTrust({ mode: "ca", caFile: mock.certificates.caFile });
    await expect(reachable(trust)).rejects.toThrow(
      /ERR_TLS_CERT_ALTNAME_INVALID|IP: 127\.0\.0\.1 is not in the cert/,
    );
  });

  it("CA file and serverName pve2 succeed", async () => {
    const trust = loadTrust({ mode: "ca", caFile: mock.certificates.caFile, serverName: "pve2" });
    await expect(reachable(trust)).resolves.toBe(100);
  });

  it("CA file with a serverName the leaf lacks fails", async () => {
    const trust = loadTrust({ mode: "ca", caFile: mock.certificates.caFile, serverName: "pve9" });
    await expect(reachable(trust)).rejects.toThrow(/pve9|altnames/i);
  });

  it("system trust refuses the private CA", async () => {
    await expect(reachable({ mode: "system" })).rejects.toThrow(/certificate|verify/i);
  });

  it("insecure accepts any certificate", async () => {
    await expect(reachable({ mode: "insecure" })).resolves.toBe(100);
  });

  it("a matching fingerprint, colons or not, succeeds", async () => {
    await expect(
      reachable({ mode: "fingerprint", fingerprint: mock.certificates.fingerprint }),
    ).resolves.toBe(100);
    const bare = mock.certificates.fingerprint.replace(/:/g, "").toLowerCase();
    expect(sameFingerprint(bare, mock.certificates.fingerprint)).toBe(true);
  });

  it("a missing CA file is an error naming the file", () => {
    expect(() => loadTrust({ mode: "ca", caFile: join(dir, "absent.pem") })).toThrow(
      /absent\.pem.*ENOENT/,
    );
  });
});

describe("fingerprint pin before any HTTP", () => {
  let other: PveCertificates;
  let raw: Server;
  let received: Buffer[];

  beforeAll(async () => {
    other = makePveCertificates(mkdtempSync(join(dir, "other-")));
    received = [];
    // A bare TLS server with the mock's own leaf, recording every byte a client writes.
    raw = createServer({ key: mock.certificates.key, cert: mock.certificates.cert }, (socket) => {
      socket.on("data", (chunk: Buffer) => received.push(chunk));
      socket.on("error", () => {});
    });
    await new Promise<void>((resolve) => raw.listen(0, "127.0.0.1", resolve));
  });

  afterAll(async () => {
    await new Promise<void>((resolve) => raw.close(() => resolve()));
  });

  const endpoint = () => ({ host: "127.0.0.1", port: (raw.address() as AddressInfo).port });
  const asked = {
    method: "GET",
    path: "/api2/json/version",
    headers: { Authorization: `PVEAPIToken=${"squeal@pve!runner"}=s3cret` },
  };

  it("a mismatch rejects, and the server receives zero bytes of HTTP", async () => {
    received.length = 0;
    const trust: Trust = { mode: "fingerprint", fingerprint: other.fingerprint };
    const failed = exchange(endpoint(), trust, asked, 5_000);
    await expect(failed).rejects.toBeInstanceOf(FingerprintMismatch);
    await expect(failed).rejects.toThrow(/nothing was sent/);
    await new Promise((resolve) => setTimeout(resolve, 100));
    expect(Buffer.concat(received).length).toBe(0);
  });

  it("a match writes the request with the token header (the control)", async () => {
    received.length = 0;
    const trust: Trust = { mode: "fingerprint", fingerprint: mock.certificates.fingerprint };
    // The bare server never answers: the exchange times out after the request was written.
    await expect(exchange(endpoint(), trust, asked, 300)).rejects.toThrow(/no answer/);
    const text = Buffer.concat(received).toString("utf8");
    expect(text).toMatch(/^GET \/api2\/json\/version HTTP\/1\.1/);
    expect(text).toContain("PVEAPIToken=squeal@pve!runner=s3cret");
  });

  it("through the API client, a mismatch sends no PVEAPIToken to the mock", async () => {
    const before = mock.requests.length;
    const trust: Trust = { mode: "fingerprint", fingerprint: other.fingerprint };
    await expect(reachable(trust)).rejects.toBeInstanceOf(FingerprintMismatch);
    expect(mock.requests.length).toBe(before);
  });
});
