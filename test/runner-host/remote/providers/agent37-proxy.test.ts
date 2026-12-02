import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, beforeAll, describe, expect, it, onTestFinished } from "vitest";
import type { MachineRecord } from "../../../../src/core/runner-host/remote/provider.js";
import { Agent37Api } from "../../../../src/core/runner-host/remote/providers/agent37/api.js";
import { agent37Settings } from "../../../../src/core/runner-host/remote/providers/agent37/config.js";
import {
  agent37Ssh,
  createAgent37Provider,
} from "../../../../src/core/runner-host/remote/providers/agent37/index.js";
import type { ProxyChoice } from "../../../../src/core/runner-host/remote/providers/proxy.js";
import type { AbsolutePath, WorktreeId } from "../../../../src/core/types/common.js";
import { mockAgent37Api } from "./agent37-api-mock.js";
import { type Certificates, makeCertificates } from "./agent37-servers.js";
import { mockProxy, refusal } from "./proxy-servers.js";

/*
 * Row 026-100 (spec 026 D7.3.1, D7.3.2): the Agent37 API and the SSH
 * tunnel's command line under the `proxy` and `proxyEnv` keys. A local
 * `CONNECT` proxy and a mock API over real TLS; no test reaches Agent37.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-agent37-proxy-"));
let certificates: Certificates;
beforeAll(() => {
  certificates = makeCertificates(scratch);
});
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const KEY = "sk_test_api_key_77aa";
const PROXY_USER = "corp-user";
const PROXY_PASSWORD = "corp-p@ss-19";

async function api() {
  const mock = await mockAgent37Api(certificates);
  onTestFinished(() => mock.close());
  return mock;
}

const client = (baseUrl: string, proxy: ProxyChoice, env: NodeJS.ProcessEnv) =>
  new Agent37Api({
    baseUrl,
    keyEnv: "AGENT37_API_KEY",
    env: { NODE_EXTRA_CA_CERTS: certificates.caFile, ...env },
    proxy,
    retryMs: 5,
    retries: 3,
  });

describe("the Agent37 API under the proxy keys (row 026-100)", () => {
  it("goes through HTTPS_PROXY by default, and NO_PROXY naming the host bypasses it", async () => {
    const a37 = await api();
    const p = await mockProxy();
    await client(a37.url, {}, { HTTPS_PROXY: p.url(), AGENT37_API_KEY: KEY }).inspect("nosuch");
    expect(p.seen).toHaveLength(1);
    await client(
      a37.url,
      {},
      { HTTPS_PROXY: p.url(), NO_PROXY: "localhost", AGENT37_API_KEY: KEY },
    ).inspect("nosuch");
    expect(p.seen).toHaveLength(1);
    expect(a37.calls).toHaveLength(2);
  });

  it("goes direct on proxy: false with HTTPS_PROXY set, and needs the key then", async () => {
    const a37 = await api();
    const p = await mockProxy();
    await client(a37.url, { proxy: false }, { HTTPS_PROXY: p.url(), AGENT37_API_KEY: KEY }).inspect(
      "nosuch",
    );
    expect(p.seen).toEqual([]);
    expect(a37.calls.map((c) => c.authorization)).toEqual([`Bearer ${KEY}`]);
    const keyless = client(a37.url, { proxy: false }, { HTTPS_PROXY: p.url() }).inspect("nosuch");
    await expect(keyless).rejects.toThrow(/no Agent37 API key: set AGENT37_API_KEY/);
    expect(a37.calls).toHaveLength(1);
  });

  it("uses a literal proxy, ignoring NO_PROXY, with a placeholder key when none is set", async () => {
    const a37 = await api();
    const p = await mockProxy();
    await client(a37.url, { proxy: p.url() }, { NO_PROXY: "*" }).inspect("nosuch");
    expect(p.seen.map((s) => s.target)).toEqual([`localhost:${new URL(a37.url).port}`]);
    expect(a37.calls.map((c) => c.authorization)).toEqual(["Bearer placeholder"]);
  });

  it("reads proxyEnv's URL with its Basic credential, ignoring NO_PROXY", async () => {
    const a37 = await api();
    const p = await mockProxy();
    const env = {
      CORP_PROXY: p.url(`${PROXY_USER}:${encodeURIComponent(PROXY_PASSWORD)}`),
      NO_PROXY: "localhost",
      AGENT37_API_KEY: KEY,
    };
    await client(a37.url, { proxyEnv: "CORP_PROXY" }, env).inspect("nosuch");
    const basic = Buffer.from(`${PROXY_USER}:${PROXY_PASSWORD}`).toString("base64");
    expect(p.seen.map((s) => s.authorization)).toEqual([`Basic ${basic}`]);
    expect(a37.calls).toHaveLength(1);
  });

  it("fails closed when proxyEnv's variable is unset: nothing reaches the API or HTTPS_PROXY", async () => {
    const a37 = await api();
    const p = await mockProxy();
    const call = client(
      a37.url,
      { proxyEnv: "CORP_PROXY" },
      { HTTPS_PROXY: p.url(), AGENT37_API_KEY: KEY },
    ).inspect("nosuch");
    const error = await refusal(call, [KEY]);
    expect(error.message).toMatch(/CORP_PROXY \(named by "proxyEnv"\) is not set/);
    expect(p.seen).toEqual([]);
    expect(a37.calls).toEqual([]);
  });

  it("reaches the API through an https: proxy", async () => {
    const a37 = await api();
    const p = await mockProxy({ tls: certificates });
    await client(a37.url, { proxy: p.url() }, { AGENT37_API_KEY: KEY }).inspect("nosuch");
    expect(p.seen).toHaveLength(1);
    expect(a37.calls).toHaveLength(1);
  });

  it("keeps an http: API base direct, whatever the proxy keys say", async () => {
    const p = await mockProxy();
    // Port 9 is closed: a direct call fails to connect; a proxied one would reach the proxy.
    const call = client("http://127.0.0.1:9", { proxy: p.url() }, { AGENT37_API_KEY: KEY }).inspect(
      "x",
    );
    await expect(call).rejects.toThrow(/127\.0\.0\.1:9/);
    expect(p.seen).toEqual([]);
  });

  it("names a 407 to a proxyEnv credential by its status alone", async () => {
    const reflected = "sk_live_reflected_0d";
    const p = await mockProxy({
      answer: `HTTP/1.1 407 ${reflected}\r\nProxy-Authenticate: Basic realm="${PROXY_PASSWORD}"\r\nContent-Length: 20\r\n\r\n${reflected}`,
    });
    const env = { CORP_PROXY: p.url(`${PROXY_USER}:${encodeURIComponent(PROXY_PASSWORD)}`) };
    const call = client("https://localhost:9", { proxyEnv: "CORP_PROXY" }, env).inspect("x");
    const error = await refusal(call, [reflected, PROXY_USER, PROXY_PASSWORD, "realm"]);
    expect(error.message).toBe(`proxy 127.0.0.1:${p.port} refused CONNECT localhost:9: 407`);
  });
});

const BASE = { node: "node", cache: ".squeal-remote" };
const CLI = ["/opt/node", "/opt/squeal.mjs"];

/** The words of the `ProxyCommand` an instance's SSH runs. */
function proxyCommand(config: Readonly<Record<string, unknown>>): string {
  const args = agent37Ssh(agent37Settings({ ...BASE, ...config }), "inst01", {}, CLI).args ?? [];
  return args[args.indexOf("-o") + 1] ?? "";
}

describe("the tunnel's proxy flags in the SSH command (row 026-100, D7.3.2)", () => {
  it.each([
    [{}, ""],
    [{ proxy: null }, ""],
    [{ proxy: false }, " --no-proxy"],
    [{ proxy: "http://corp.example:3128" }, " --proxy http://corp.example:3128"],
    [{ proxyEnv: "CORP_PROXY" }, " --proxy-env CORP_PROXY"],
  ])("%j adds %j", (config, flags) => {
    expect(proxyCommand(config)).toBe(
      `ProxyCommand=/opt/node /opt/squeal.mjs remote-tunnel agent37 inst01${flags}`,
    );
  });

  it("puts proxyEnv's name in argv, never its URL or credential", () => {
    const env = { CORP_PROXY: `http://${PROXY_USER}:${PROXY_PASSWORD}@corp:3128` };
    const target = agent37Ssh(
      agent37Settings({ ...BASE, proxyEnv: "CORP_PROXY" }),
      "inst01",
      env,
      CLI,
    );
    const words = (target.args ?? []).join(" ");
    expect(words).toContain("--proxy-env CORP_PROXY");
    expect(words).not.toContain(PROXY_PASSWORD);
    expect(words).not.toContain("corp:3128");
  });

  it("leaves the template key alone: a proxy changes the route, not the machine", () => {
    const provider = createAgent37Provider();
    const plain = provider.template({ ...BASE, region: "us" });
    expect(provider.template({ ...BASE, region: "us", proxy: "http://corp:3128" })).toBe(plain);
    expect(provider.template({ ...BASE, region: "us", proxyEnv: "CORP_PROXY" })).toBe(plain);
    expect(provider.template({ ...BASE, region: "us", proxy: false })).toBe(plain);
  });
});

describe("reattach under proxyEnv (row 026-100)", () => {
  it("never throws on an unset proxyEnv variable; the call fails naming it", async () => {
    const a37 = await api();
    const record: MachineRecord = {
      provider: "agent37",
      id: "agent37:eu:vm:inst02",
      worktreeId: "w1" as WorktreeId,
      worktreeRoot: "/nowhere" as AbsolutePath,
      repositoryKey: "/repo",
      destination: "node@inst02.agent37.app",
      sshArgs: [],
      places: { node: "node", cache: ".squeal-remote" },
      capabilities: { hasGitRepository: false, sleepOnIdle: true, ephemeralHostKey: true },
      state: { instanceId: "inst02", region: "eu", type: "vm", bootstrap: "git-bundle" },
      status: "awake",
      createdAt: 1,
      lastUsedAt: 2,
    };
    const config = { ...BASE, apiBaseUrl: a37.url, proxyEnv: "CORP_PROXY" };
    const env = { NODE_EXTRA_CA_CERTS: certificates.caFile, AGENT37_API_KEY: KEY };
    const machine = createAgent37Provider().reattach(record, config, env);
    await expect(machine.sleep()).rejects.toThrow(/CORP_PROXY \(named by "proxyEnv"\) is not set/);
    expect(a37.calls).toEqual([]);
  });
});
