import { mkdtempSync, rmSync } from "node:fs";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createServer, type Server } from "node:tls";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import type { MachineRecord } from "../../../../src/core/runner-host/remote/provider.js";
import {
  type ApiOptions,
  createProxmoxApi,
} from "../../../../src/core/runner-host/remote/providers/proxmox/api.js";
import {
  proxmoxTemplate,
  validateProxmox,
} from "../../../../src/core/runner-host/remote/providers/proxmox/config.js";
import { createProxmoxProvider } from "../../../../src/core/runner-host/remote/providers/proxmox/index.js";
import {
  exchange,
  FingerprintMismatch,
  loadTrust,
  type Trust,
} from "../../../../src/core/runner-host/remote/providers/proxmox/tls.js";
import type { AbsolutePath, WorktreeId } from "../../../../src/core/types/common.js";
import { makePveCertificates, ProxmoxMock, type PveCertificates } from "./proxmox-api-mock.js";
import { mockProxy, refusal } from "./proxy-servers.js";

/*
 * Row 026-100 (spec 029 D4, D5.6): the Proxmox VE API through a local
 * `CONNECT` proxy. The D5.2 handshake runs over the tunnel with every
 * trust mode, the pin still checked before one HTTP byte; `tokenId` and
 * the secret fall back to placeholders only when a proxy carries the call.
 */

let dir: string;
let mock: ProxmoxMock;
let port: number;

beforeAll(async () => {
  dir = mkdtempSync(join(tmpdir(), "sq026-100-pve-"));
  mock = await ProxmoxMock.start({ dir });
  port = Number(new URL(mock.url).port);
});

afterAll(async () => {
  await mock.close();
  rmSync(dir, { recursive: true, force: true });
});

beforeEach(() => {
  mock.requests.length = 0;
});

const PROXY_USER = "pve-proxy-user";
const PROXY_PASSWORD = "pve-proxy-p@ss";
const PLACEHOLDER = "PVEAPIToken=proxy@pve!placeholder=placeholder";

const pinned = (): Trust => ({ mode: "fingerprint", fingerprint: mock.certificates.fingerprint });

function api(over: Partial<ApiOptions> & Pick<ApiOptions, "env">) {
  return createProxmoxApi({
    apiUrl: mock.url,
    tokenId: mock.tokenId,
    tokenSecretEnv: "PROXMOX_TOKEN_SECRET",
    trust: pinned(),
    callMs: 5_000,
    ...over,
  });
}

describe("the Proxmox VE API through a proxy (row 026-100)", () => {
  it("goes through HTTPS_PROXY, and NO_PROXY naming the host bypasses it", async () => {
    const p = await mockProxy();
    await expect(api({ env: { ...mock.env(), HTTPS_PROXY: p.url() } }).nextId()).resolves.toBe(100);
    expect(p.seen.map((s) => s.target)).toEqual([`127.0.0.1:${port}`]);
    const bypass = { ...mock.env(), HTTPS_PROXY: p.url(), NO_PROXY: "127.0.0.1" };
    await expect(api({ env: bypass }).nextId()).resolves.toBe(100);
    expect(p.seen).toHaveLength(1);
    expect(mock.requests.map((r) => r.authorization)).toEqual([
      `PVEAPIToken=${mock.tokenId}=${mock.secret}`,
      `PVEAPIToken=${mock.tokenId}=${mock.secret}`,
    ]);
  });

  it("goes direct on proxy: false with HTTPS_PROXY set", async () => {
    const p = await mockProxy();
    const env = { ...mock.env(), HTTPS_PROXY: p.url() };
    await expect(api({ env, proxy: { proxy: false } }).nextId()).resolves.toBe(100);
    expect(p.seen).toEqual([]);
  });

  it("uses a literal proxy and ignores NO_PROXY", async () => {
    const p = await mockProxy();
    const env = { ...mock.env(), NO_PROXY: "*" };
    await expect(api({ env, proxy: { proxy: p.url() } }).nextId()).resolves.toBe(100);
    expect(p.seen).toHaveLength(1);
  });

  it("sends proxyEnv's Basic credential to the proxy and fails closed without it", async () => {
    const p = await mockProxy();
    const url = p.url(`${PROXY_USER}:${encodeURIComponent(PROXY_PASSWORD)}`);
    const env = { ...mock.env(), CORP_PROXY: url, NO_PROXY: "127.0.0.1" };
    await expect(api({ env, proxy: { proxyEnv: "CORP_PROXY" } }).nextId()).resolves.toBe(100);
    const basic = Buffer.from(`${PROXY_USER}:${PROXY_PASSWORD}`).toString("base64");
    expect(p.seen.map((s) => s.authorization)).toEqual([`Basic ${basic}`]);
    const unset = { ...mock.env(), HTTPS_PROXY: p.url() };
    const call = api({ env: unset, proxy: { proxyEnv: "CORP_PROXY" } }).nextId();
    const error = await refusal(call, [mock.secret]);
    expect(error.message).toMatch(/CORP_PROXY \(named by "proxyEnv"\) is not set/);
    expect(p.seen).toHaveLength(1);
    expect(mock.requests).toHaveLength(1);
  });

  it("checks caFile with serverName on the handshake inside the tunnel", async () => {
    const p = await mockProxy();
    const trust = loadTrust({ mode: "ca", caFile: mock.certificates.caFile, serverName: "pve2" });
    await expect(api({ env: mock.env(), trust, proxy: { proxy: p.url() } }).nextId()).resolves.toBe(
      100,
    );
    const wrong = loadTrust({ mode: "ca", caFile: mock.certificates.caFile });
    const call = api({ env: mock.env(), trust: wrong, proxy: { proxy: p.url() } }).nextId();
    await expect(call).rejects.toThrow(/untrusted certificate \(ERR_TLS_CERT_ALTNAME_INVALID\)/);
    expect(p.seen).toHaveLength(2);
  });

  it("trusts SSL_CERT_FILE under system trust, by host name through the proxy", async () => {
    const p = await mockProxy({ hosts: { pve2: "127.0.0.1" } });
    const apiUrl = `https://pve2:${port}`;
    const trusted = { ...mock.env(), SSL_CERT_FILE: mock.certificates.caFile };
    const system: Trust = { mode: "system" };
    await expect(
      api({ apiUrl, env: trusted, trust: system, proxy: { proxy: p.url() } }).nextId(),
    ).resolves.toBe(100);
    const call = api({
      apiUrl,
      env: mock.env(),
      trust: system,
      proxy: { proxy: p.url() },
    }).nextId();
    await expect(call).rejects.toThrow(/untrusted certificate/);
    expect(p.seen.map((s) => s.target)).toEqual([`pve2:${port}`, `pve2:${port}`]);
  });

  it("ends at the signal's abort while CONNECT waits, with the signal's reason", async () => {
    const p = await mockProxy({ answer: "never" });
    const stop = new AbortController();
    const call = api({ env: mock.env(), proxy: { proxy: p.url() } }).nextId(undefined, stop.signal);
    await expect.poll(() => p.seen.length).toBe(1);
    stop.abort(new Error("the daemon's exit began"));
    await expect(call).rejects.toThrow("the daemon's exit began");
  });

  it("gives up on a proxy that never answers CONNECT", async () => {
    const p = await mockProxy({ answer: "never" });
    const call = api({ env: mock.env(), proxy: { proxy: p.url() }, callMs: 200 }).nextId();
    await expect(call).rejects.toThrow(`proxy 127.0.0.1:${p.port} did not answer within 200 ms`);
  });

  it("names a 407 by its status, with no credential, reason or body", async () => {
    const reflected = "reflected-token-5b";
    const p = await mockProxy({
      answer: `HTTP/1.1 407 ${reflected}\r\nProxy-Authenticate: Basic realm="${reflected}"\r\nContent-Length: 18\r\n\r\n${reflected}`,
    });
    const env = {
      ...mock.env(),
      CORP_PROXY: p.url(`${PROXY_USER}:${encodeURIComponent(PROXY_PASSWORD)}`),
    };
    const call = api({ env, proxy: { proxyEnv: "CORP_PROXY" } }).nextId();
    const error = await refusal(call, [
      reflected,
      PROXY_USER,
      PROXY_PASSWORD,
      mock.secret,
      "realm",
    ]);
    expect(error.message).toBe(
      `Proxmox GET /cluster/nextid: proxy 127.0.0.1:${p.port} refused CONNECT 127.0.0.1:${port}: 407`,
    );
  });
});

describe("the pin inside the tunnel (row 026-100)", () => {
  let other: PveCertificates;
  let raw: Server;
  let received: Buffer[];

  beforeAll(async () => {
    other = makePveCertificates(mkdtempSync(join(dir, "other-")));
    received = [];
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
    headers: { Authorization: "PVEAPIToken=squeal@pve!runner=s3cret" },
  };

  it("a mismatch rejects and the target receives zero bytes of HTTP", async () => {
    received.length = 0;
    const p = await mockProxy();
    const trust: Trust = { mode: "fingerprint", fingerprint: other.fingerprint };
    const route = { proxy: new URL(p.url()), env: {} };
    const failed = exchange(endpoint(), trust, asked, 5_000, undefined, route);
    await expect(failed).rejects.toBeInstanceOf(FingerprintMismatch);
    await new Promise((resolve) => setTimeout(resolve, 100));
    expect(p.seen.map((s) => s.target)).toEqual([`127.0.0.1:${endpoint().port}`]);
    expect(Buffer.concat(received).length).toBe(0);
  });

  it("a match writes the request through the tunnel (the control)", async () => {
    received.length = 0;
    const p = await mockProxy();
    const route = { proxy: new URL(p.url()), env: {} };
    await expect(exchange(endpoint(), pinned(), asked, 300, undefined, route)).rejects.toThrow(
      /no answer/,
    );
    expect(Buffer.concat(received).toString("utf8")).toMatch(
      /^GET \/api2\/json\/version HTTP\/1\.1/,
    );
  });
});

describe("the token on a proxied call (row 026-100, D4)", () => {
  it("sends the placeholder id and secret when a proxy carries the call", async () => {
    const p = await mockProxy();
    const call = createProxmoxApi({
      apiUrl: mock.url,
      tokenSecretEnv: "PROXMOX_TOKEN_SECRET",
      env: {},
      trust: pinned(),
      callMs: 5_000,
      proxy: { proxy: p.url() },
    }).nextId();
    // The mock is no injecting proxy: it refuses the placeholder, after seeing it.
    await expect(call).rejects.toThrow(/answered 401/);
    expect(mock.requests.map((r) => r.authorization)).toEqual([PLACEHOLDER]);
  });

  it("fails before connecting on a direct call without tokenId, naming it", async () => {
    const call = createProxmoxApi({
      apiUrl: mock.url,
      tokenSecretEnv: "PROXMOX_TOKEN_SECRET",
      env: mock.env(),
      trust: pinned(),
      callMs: 5_000,
    }).nextId();
    await expect(call).rejects.toThrow(/"tokenId" is not set/);
    expect(mock.requests).toEqual([]);
  });

  it("fails before connecting on a direct call without the secret, naming the variable and a proxy", async () => {
    const call = api({ env: {} }).nextId();
    await expect(call).rejects.toThrow(
      /"PROXMOX_TOKEN_SECRET" is not set; set it, or reach the API through a proxy that supplies it/,
    );
    expect(mock.requests).toEqual([]);
  });

  it("sends a placeholder secret beside a real tokenId when only the secret is unset", async () => {
    const p = await mockProxy();
    await expect(api({ env: {}, proxy: { proxy: p.url() } }).nextId()).rejects.toThrow(/401/);
    expect(mock.requests.map((r) => r.authorization)).toEqual([
      `PVEAPIToken=${mock.tokenId}=placeholder`,
    ]);
  });
});

const CONFIG = {
  apiUrl: "https://pve.example:8006",
  pveNode: "pve2",
  template: 9000,
  pool: "squeal",
};

describe("the proxmox config's token and proxy keys (row 026-100)", () => {
  it("leaves tokenId optional unless proxy is false", () => {
    expect(validateProxmox(CONFIG)).toBeNull();
    expect(validateProxmox({ ...CONFIG, proxyEnv: "CORP_PROXY" })).toBeNull();
    expect(validateProxmox({ ...CONFIG, proxy: false })).toMatch(
      /"tokenId" must be .*required with "proxy": false/,
    );
    expect(validateProxmox({ ...CONFIG, proxy: false, tokenId: "squeal@pve!runner" })).toBeNull();
    expect(validateProxmox({ ...CONFIG, tokenId: "squeal@pve" })).toMatch(
      /"tokenId" must be an API token id/,
    );
  });

  it("keeps the proxy keys out of the template key", () => {
    const plain = proxmoxTemplate({ ...CONFIG, tokenId: "squeal@pve!runner" });
    expect(
      proxmoxTemplate({ ...CONFIG, tokenId: "squeal@pve!runner", proxy: "http://corp:3128" }),
    ).toBe(plain);
    expect(
      proxmoxTemplate({ ...CONFIG, tokenId: "squeal@pve!runner", proxyEnv: "CORP_PROXY" }),
    ).toBe(plain);
    expect(proxmoxTemplate({ ...CONFIG, tokenId: "squeal@pve!runner", proxy: false })).toBe(plain);
  });

  it("reattach never throws on an unset proxyEnv variable; the call fails naming it", async () => {
    const record: MachineRecord = {
      provider: "proxmox",
      id: "proxmox:pve2:qemu:150",
      worktreeId: "w1" as WorktreeId,
      worktreeRoot: "/nowhere" as AbsolutePath,
      repositoryKey: "/repo",
      destination: "ubuntu@192.0.2.10",
      sshArgs: [],
      places: { node: "node", cache: ".squeal-remote" },
      capabilities: { hasGitRepository: false, sleepOnIdle: true, ephemeralHostKey: false },
      state: {
        node: "pve2",
        vmid: 150,
        guestType: "qemu",
        pool: "squeal",
        knownHostsPath: join(dir, "known_hosts"),
      },
      status: "awake",
      createdAt: 1,
      lastUsedAt: 2,
    };
    const config = {
      ...CONFIG,
      apiUrl: mock.url,
      tokenId: mock.tokenId,
      tls: { fingerprint: mock.certificates.fingerprint },
      proxyEnv: "CORP_PROXY",
    };
    const machine = createProxmoxProvider().reattach(record, config, mock.env());
    await expect(machine.sleep()).rejects.toThrow(/CORP_PROXY \(named by "proxyEnv"\) is not set/);
    expect(mock.requests).toEqual([]);
  });
});
