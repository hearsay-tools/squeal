import { mkdtempSync, rmSync } from "node:fs";
import { createServer, type Socket } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, describe, expect, it, onTestFinished } from "vitest";
import { validateAgent37 } from "../../../../src/core/runner-host/remote/providers/agent37/config.js";
import { validateProxmox } from "../../../../src/core/runner-host/remote/providers/proxmox/config.js";
import {
  connectThrough,
  LocalError,
  proxyChoiceOf,
  resolveProxy,
} from "../../../../src/core/runner-host/remote/providers/proxy.js";
import { type Certificates, makeCertificates } from "./agent37-servers.js";
import { mockProxy, refusal } from "./proxy-servers.js";

/*
 * Row 026-100 (spec 026 D7.3.1, spec 029 D5.6): the transport both remote
 * providers share. The resolver's four choices (the environment, `false`,
 * a literal URL, a variable named by `proxyEnv`), the load rules both
 * providers apply to the keys, and `CONNECT` itself: Basic auth from the
 * URL, an `https:` proxy, its deadline and abort, and a refusal named by
 * its status alone.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-proxy-"));
let certificates: Certificates;
beforeAll(() => {
  certificates = makeCertificates(scratch);
});
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const PROXY_PASSWORD = "pr0xy-s3cret";
const PROXY_USER = "proxy-user-7f";

describe("resolveProxy", () => {
  const env = { HTTPS_PROXY: "http://env-proxy:3128", NO_PROXY: "api.example,.lan" };

  it("follows HTTPS_PROXY unless NO_PROXY names the host", () => {
    expect(resolveProxy("other.example", 443, {}, env)?.host).toBe("env-proxy:3128");
    expect(resolveProxy("api.example", 443, {}, env)).toBeNull();
    expect(resolveProxy("pve.lan", 8006, {}, env)).toBeNull();
    expect(resolveProxy("other.example", 443, { proxy: null }, env)?.host).toBe("env-proxy:3128");
    expect(resolveProxy("other.example", 443, {}, {})).toBeNull();
  });

  it("goes direct on proxy: false, whatever HTTPS_PROXY says", () => {
    expect(resolveProxy("other.example", 443, { proxy: false }, env)).toBeNull();
  });

  it("uses a literal proxy as given and ignores NO_PROXY", () => {
    const proxy = resolveProxy("api.example", 443, { proxy: "https://corp:8443" }, env);
    expect(proxy?.href).toBe("https://corp:8443/");
  });

  it("reads proxyEnv's variable, credential included, and ignores NO_PROXY", () => {
    const proxy = resolveProxy(
      "api.example",
      443,
      { proxyEnv: "CORP_PROXY" },
      { ...env, CORP_PROXY: `http://${PROXY_USER}:${PROXY_PASSWORD}@corp:3128` },
    );
    expect([proxy?.host, proxy?.username, proxy?.password]).toEqual([
      "corp:3128",
      PROXY_USER,
      PROXY_PASSWORD,
    ]);
  });

  it.each([
    ["unset", {}],
    ["empty", { CORP_PROXY: "" }],
  ])("fails closed when proxyEnv's variable is %s: never direct, never HTTPS_PROXY", (_, extra) => {
    const resolve = () =>
      resolveProxy("api.example", 443, { proxyEnv: "CORP_PROXY" }, { ...env, ...extra });
    expect(resolve).toThrow(LocalError);
    expect(resolve).toThrow(/CORP_PROXY .*is not set/);
  });

  it("names the variable, never its value, when that value is not a proxy URL", () => {
    const value = `ftp://${PROXY_USER}:${PROXY_PASSWORD}@corp`;
    const resolve = () => resolveProxy("h", 443, { proxyEnv: "CORP_PROXY" }, { CORP_PROXY: value });
    expect(resolve).toThrow(/^CORP_PROXY must be an http: or https: URL, not ftp:$/);
  });

  it("reads null keys as unset", () => {
    expect(proxyChoiceOf({ proxy: null, proxyEnv: null })).toEqual({});
    expect(proxyChoiceOf({ proxy: false })).toEqual({ proxy: false });
  });
});

const AGENT37 = { node: "node", cache: ".squeal-remote" };
const PROXMOX = {
  apiUrl: "https://pve.example:8006",
  pveNode: "pve2",
  tokenId: "squeal@pve!runner",
  template: 9000,
  pool: "squeal",
};

describe.each([
  ["agent37", validateAgent37, AGENT37],
  ["proxmox", validateProxmox, PROXMOX],
] as const)("the %s proxy keys at load", (_, validate, base) => {
  it.each([
    [{ proxy: null }, null],
    [{ proxy: false }, null],
    [{ proxy: "http://proxy.example:3128" }, null],
    [{ proxy: "https://proxy.example" }, null],
    [{ proxyEnv: "CORP_PROXY" }, null],
    [{ proxy: `http://${PROXY_USER}:${PROXY_PASSWORD}@proxy.example:3128` }, '"proxy" must be'],
    [{ proxy: `http://${PROXY_USER}@proxy.example:3128` }, '"proxy" must be'],
    [{ proxy: "socks5://proxy.example:1080" }, '"proxy" must be'],
    [{ proxy: "proxy.example:3128" }, '"proxy" must be'],
    [{ proxy: true }, '"proxy" must be'],
    [{ proxyEnv: "http://proxy.example" }, '"proxyEnv" must name'],
    [{ proxy: "http://proxy.example:3128", proxyEnv: "CORP_PROXY" }, "cannot both be set"],
    [{ proxy: false, proxyEnv: "CORP_PROXY" }, "cannot both be set"],
  ])("%j: %s", (keys, problem) => {
    const found = validate({ ...base, ...keys });
    if (problem === null) expect(found).toBeNull();
    else expect(found).toContain(problem);
    expect(found ?? "").not.toContain(PROXY_PASSWORD);
  });
});

/** A TCP server that accepts and never answers, standing in for the far side of a tunnel. */
async function sink() {
  const sockets = new Set<Socket>();
  const server = createServer((socket) => {
    sockets.add(socket);
    socket.on("error", () => {});
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  onTestFinished(() => {
    for (const socket of sockets) socket.destroy();
    return new Promise<void>((done) => server.close(() => done()));
  });
  const { port } = server.address() as { port: number };
  return { port, accepted: () => sockets.size };
}

describe("connectThrough", () => {
  it("tunnels with Basic Proxy-Authorization from the proxyEnv URL", async () => {
    const target = await sink();
    const p = await mockProxy();
    const url = resolveProxy(
      "localhost",
      target.port,
      { proxyEnv: "CORP_PROXY" },
      {
        CORP_PROXY: p.url(`${PROXY_USER}:${encodeURIComponent(PROXY_PASSWORD)}`),
      },
    );
    const socket = await connectThrough(
      url as URL,
      { host: "localhost", port: target.port },
      {},
      5_000,
      undefined,
    );
    socket.destroy();
    const basic = Buffer.from(`${PROXY_USER}:${PROXY_PASSWORD}`).toString("base64");
    expect(p.seen).toEqual([
      { target: `localhost:${target.port}`, authorization: `Basic ${basic}` },
    ]);
    expect(target.accepted()).toBe(1);
  });

  it("sends no Proxy-Authorization for a URL without a credential", async () => {
    const target = await sink();
    const p = await mockProxy();
    const socket = await connectThrough(
      new URL(p.url()),
      { host: "localhost", port: target.port },
      {},
      5_000,
      undefined,
    );
    socket.destroy();
    expect(p.seen[0]?.authorization).toBeUndefined();
  });

  it("reaches an https: proxy, trusted through SSL_CERT_FILE", async () => {
    const target = await sink();
    const p = await mockProxy({ tls: certificates });
    const env = { SSL_CERT_FILE: certificates.caFile };
    const socket = await connectThrough(
      new URL(p.url()),
      { host: "localhost", port: target.port },
      env,
      5_000,
      undefined,
    );
    socket.destroy();
    expect(p.seen.map((s) => s.target)).toEqual([`localhost:${target.port}`]);
  });

  it("names an https: proxy in SNI, so one that picks its certificate by name answers", async () => {
    const target = await sink();
    const p = await mockProxy({ tls: certificates, sniOnly: true });
    const env = { SSL_CERT_FILE: certificates.caFile };
    const socket = await connectThrough(
      new URL(p.url()),
      { host: "localhost", port: target.port },
      env,
      5_000,
      undefined,
    );
    socket.destroy();
    expect(p.seen.map((s) => s.target)).toEqual([`localhost:${target.port}`]);
  });

  it("refuses an https: proxy whose certificate is not trusted", async () => {
    const p = await mockProxy({ tls: certificates });
    const error = await refusal(
      connectThrough(new URL(p.url()), { host: "localhost", port: 9 }, {}, 5_000, undefined),
      [],
    );
    expect(error.message).toMatch(/^proxy localhost:\d+: untrusted certificate \(/);
    expect(p.seen).toEqual([]);
  });

  it("gives up on a proxy that never answers CONNECT", async () => {
    const p = await mockProxy({ answer: "never" });
    const url = new URL(p.url(`${PROXY_USER}:${PROXY_PASSWORD}`));
    const error = await refusal(
      connectThrough(url, { host: "localhost", port: 9 }, {}, 200, undefined),
      [PROXY_USER, PROXY_PASSWORD],
    );
    expect(error.message).toBe(`proxy 127.0.0.1:${p.port} did not answer within 200 ms`);
  });

  it("ends at the signal's abort while CONNECT waits", async () => {
    const p = await mockProxy({ answer: "never" });
    const stop = new AbortController();
    const opening = connectThrough(
      new URL(p.url()),
      { host: "localhost", port: 9 },
      {},
      10_000,
      stop.signal,
    );
    await expect.poll(() => p.seen.length).toBe(1);
    stop.abort();
    await expect(opening).rejects.toThrow(`proxy 127.0.0.1:${p.port}: stopped`);
  });

  it("names a 407 by its status: no reason phrase, header, body or credential", async () => {
    const leak = "sk_live_reflected_41c";
    const body = `denied ${leak} ${PROXY_PASSWORD}`;
    const p = await mockProxy({
      answer: `HTTP/1.1 407 Proxy Auth ${leak}\r\nProxy-Authenticate: Basic realm="${leak}"\r\nContent-Length: ${body.length}\r\n\r\n${body}`,
    });
    const url = new URL(p.url(`${PROXY_USER}:${PROXY_PASSWORD}`));
    const error = await refusal(
      connectThrough(url, { host: "localhost", port: 9 }, {}, 5_000, undefined),
      [leak, PROXY_USER, PROXY_PASSWORD, "Proxy Auth", "realm"],
    );
    expect(error.message).toBe(`proxy 127.0.0.1:${p.port} refused CONNECT localhost:9: 407`);
  });
});
