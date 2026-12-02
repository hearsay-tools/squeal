import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import { afterAll, beforeAll, describe, expect, it, onTestFinished } from "vitest";
import type { CliIo } from "../../src/cli/main.js";
import { remoteTunnelCommand } from "../../src/cli/remote-tunnel.js";
import {
  type Certificates,
  makeCertificates,
  webSocketServer,
} from "../runner-host/remote/providers/agent37-servers.js";
import { mockProxy } from "../runner-host/remote/providers/proxy-servers.js";

/*
 * Row 026-100 (spec 026 D7.3.2): `squeal remote-tunnel agent37` takes the
 * provider's proxy choice as `--proxy <url>`, `--proxy-env <NAME>` or
 * `--no-proxy`. A credential never enters `argv`: `--proxy` refuses one,
 * and `--proxy-env` names the variable the tunnel reads.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-tunnel-proxy-"));
let certificates: Certificates;
beforeAll(() => {
  certificates = makeCertificates(scratch);
});
afterAll(() => rmSync(scratch, { recursive: true, force: true }));

const KEY = "sk_test_tunnel_key_3e";
const PROXY_USER = "tunnel-user";
const PROXY_PASSWORD = "tunnel-p@ss";

/** Runs the tunnel to the WebSocket server on `port` with `flags` and `env`, ending stdin soon after. */
async function tunnel(port: number, flags: readonly string[], env: NodeJS.ProcessEnv) {
  const stdin = new PassThrough();
  const stdout = new PassThrough();
  let text = "";
  const io: CliIo = {
    stdout: (chunk) => {
      text += chunk;
    },
    stderr: (chunk) => {
      text += chunk;
    },
  };
  const running = remoteTunnelCommand(
    ["agent37", "abc123def0", "--host", "localhost", "--port", String(port), ...flags],
    io,
    { stdin, stdout, env: { NODE_EXTRA_CA_CERTS: certificates.caFile, ...env } },
  );
  setTimeout(() => stdin.end(), 200);
  return { code: await running, stderr: text };
}

async function server() {
  const ws = await webSocketServer(certificates);
  onTestFinished(() => ws.close());
  return ws;
}

describe("squeal remote-tunnel agent37 proxy flags (row 026-100)", () => {
  it("--no-proxy goes direct with HTTPS_PROXY set", async () => {
    const ws = await server();
    const p = await mockProxy();
    const run = await tunnel(ws.port, ["--no-proxy"], {
      HTTPS_PROXY: p.url(),
      AGENT37_API_KEY: KEY,
    });
    expect([run.code, run.stderr]).toEqual([0, ""]);
    expect(p.seen).toEqual([]);
    expect(ws.sessions[0]?.headers["x-agent37-key"]).toBe(KEY);
  });

  it("--no-proxy without a key fails before connecting, naming the variable", async () => {
    const ws = await server();
    const run = await tunnel(ws.port, ["--no-proxy"], {});
    expect(run.code).toBe(255);
    expect(run.stderr).toContain("no Agent37 API key: set AGENT37_API_KEY");
    expect(ws.sessions).toEqual([]);
  });

  it("--proxy uses that proxy, ignoring NO_PROXY, with a placeholder key when none is set", async () => {
    const ws = await server();
    const p = await mockProxy();
    const run = await tunnel(ws.port, ["--proxy", p.url()], { NO_PROXY: "localhost" });
    expect([run.code, run.stderr]).toEqual([0, ""]);
    expect(p.seen.map((s) => s.target)).toEqual([`localhost:${ws.port}`]);
    expect(ws.sessions[0]?.headers["x-agent37-key"]).toBe("placeholder");
  });

  it("--proxy-env reads the variable's URL and sends its Basic credential", async () => {
    const ws = await server();
    const p = await mockProxy();
    const env = {
      CORP_PROXY: p.url(`${PROXY_USER}:${encodeURIComponent(PROXY_PASSWORD)}`),
      AGENT37_API_KEY: KEY,
    };
    const run = await tunnel(ws.port, ["--proxy-env", "CORP_PROXY"], env);
    expect([run.code, run.stderr]).toEqual([0, ""]);
    const basic = Buffer.from(`${PROXY_USER}:${PROXY_PASSWORD}`).toString("base64");
    expect(p.seen.map((s) => s.authorization)).toEqual([`Basic ${basic}`]);
  });

  it("--proxy-env with the variable unset exits 255 naming it, reaching nothing", async () => {
    const ws = await server();
    const p = await mockProxy();
    const run = await tunnel(ws.port, ["--proxy-env", "CORP_PROXY"], {
      HTTPS_PROXY: p.url(),
      AGENT37_API_KEY: KEY,
    });
    expect(run.code).toBe(255);
    expect(run.stderr).toMatch(/CORP_PROXY \(named by "proxyEnv"\) is not set/);
    expect(run.stderr).not.toContain(KEY);
    expect(p.seen).toEqual([]);
    expect(ws.sessions).toEqual([]);
  });

  it("parses --no-proxy before other flags", async () => {
    const ws = await server();
    const p = await mockProxy();
    const stdin = new PassThrough();
    setTimeout(() => stdin.end(), 200);
    const code = await remoteTunnelCommand(
      ["agent37", "abc123def0", "--no-proxy", "--host", "localhost", "--port", String(ws.port)],
      { stdout: () => {}, stderr: () => {} },
      {
        stdin,
        stdout: new PassThrough(),
        env: {
          NODE_EXTRA_CA_CERTS: certificates.caFile,
          HTTPS_PROXY: p.url(),
          AGENT37_API_KEY: KEY,
        },
      },
    );
    expect(code).toBe(0);
    expect(p.seen).toEqual([]);
  });

  it.each([
    [["--proxy", `http://${PROXY_USER}:${PROXY_PASSWORD}@corp:3128`]],
    [["--proxy", "socks5://corp:1080"]],
    [["--proxy"]],
    [["--proxy-env", "not a name"]],
    [["--proxy-env"]],
    [["--no-proxy", "--no-proxy"]],
    [["--no-proxy", "--proxy", "http://corp:3128"]],
    [["--proxy", "http://corp:3128", "--proxy-env", "CORP_PROXY"]],
    [["--no-proxy=1"]],
  ])("is a usage error for %j, echoing no argument", async (flags) => {
    let text = "";
    const io: CliIo = {
      stdout: (chunk) => {
        text += chunk;
      },
      stderr: (chunk) => {
        text += chunk;
      },
    };
    const code = await remoteTunnelCommand(["agent37", "abc123def0", ...flags], io, {
      stdin: new PassThrough(),
      stdout: new PassThrough(),
      env: {},
    });
    expect(code).toBe(2);
    expect(text).toMatch(
      /^usage: squeal remote-tunnel agent37 <instance-id> .*\[--proxy <url> \| --proxy-env <NAME> \| --no-proxy\]\n$/,
    );
    expect(text).not.toContain(PROXY_PASSWORD);
    expect(text).not.toContain("corp");
  });
});
