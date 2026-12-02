import { mkdtempSync, rmSync } from "node:fs";
import {
  createServer as createHttpServer,
  type IncomingMessage,
  type ServerResponse,
} from "node:http";
import { type AddressInfo, createServer as createNetServer, type Socket } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { TLSSocket } from "node:tls";
import { afterAll, beforeAll, describe, expect, it, onTestFinished } from "vitest";
import {
  createProxmoxApi,
  isRetryableRace,
  ProxmoxTaskError,
} from "../../../../src/core/runner-host/remote/providers/proxmox/api.js";
import { ProxmoxError } from "../../../../src/core/runner-host/remote/providers/proxmox/tls.js";
import { makePveCertificates, type PveCertificates } from "./proxmox-api-mock.js";

/*
 * Review 0.1.740 B1 (row 026-100): a TLS-inspecting proxy answers the
 * inner HTTP request itself, reflecting its own Basic password (decoded
 * from the header it received) and a token it injected, which Squeal never
 * knew, in the reason phrase, the body's `message` and `errors`, a task's
 * id, `exitstatus` and log, and in bytes that are not HTTP. No printable
 * form of the error carries them; the race classes survive as local words.
 * Direct calls keep Proxmox's text (`proxmox-api.test.ts`).
 */

let dir: string;
let certificates: PveCertificates;
beforeAll(() => {
  dir = mkdtempSync(join(tmpdir(), "sq026-100-inspect-"));
  certificates = makePveCertificates(dir);
});
afterAll(() => rmSync(dir, { recursive: true, force: true }));

const PROXY_USER = "inspector";
const PROXY_PASSWORD = "insp-pw-6c1e";
/** A token the proxy adds: this process never had it. */
const INJECTED = "injected-tok-9a77";
const SECRET = "configured-secret-41f0";

type Reply = (request: IncomingMessage, response: ServerResponse, password: string) => void;

/** A proxy that terminates the inner TLS with a trusted leaf and answers each request with `reply`. */
async function inspectingProxy(reply: Reply) {
  const passwords: string[] = [];
  const sockets = new Set<Socket>();
  const server = createNetServer((client) => {
    sockets.add(client);
    client.on("error", () => {});
    let head = "";
    const read = (chunk: Buffer) => {
      head += chunk.toString("latin1");
      if (!head.includes("\r\n\r\n")) return;
      client.removeListener("data", read);
      const basic = /^proxy-authorization: *Basic (\S+)/im.exec(head)?.[1] ?? "";
      const password = Buffer.from(basic, "base64").toString("utf8").split(":").slice(1).join(":");
      passwords.push(password);
      client.write("HTTP/1.1 200 Connection Established\r\n\r\n");
      const inner = new TLSSocket(client, {
        isServer: true,
        key: certificates.key,
        cert: certificates.cert,
      });
      inner.on("error", () => {});
      const http = createHttpServer((request, response) => reply(request, response, password));
      http.emit("connection", inner);
    };
    client.on("data", read);
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  onTestFinished(() => {
    for (const socket of sockets) socket.destroy();
    return new Promise<void>((done) => server.close(() => done()));
  });
  const { port } = server.address() as AddressInfo;
  return {
    passwords,
    url: `http://${PROXY_USER}:${encodeURIComponent(PROXY_PASSWORD)}@127.0.0.1:${port}`,
  };
}

function api(proxyUrl: string) {
  return createProxmoxApi({
    apiUrl: "https://127.0.0.1:8006",
    tokenId: "squeal@pve!runner",
    tokenSecretEnv: "PROXMOX_TOKEN_SECRET",
    env: { PROXMOX_TOKEN_SECRET: SECRET, CORP_PROXY: proxyUrl },
    trust: { mode: "fingerprint", fingerprint: certificates.fingerprint },
    proxy: { proxyEnv: "CORP_PROXY" },
    callMs: 5_000,
    pollMs: { first: 5, max: 10, limit: 2_000 },
  });
}

/** The error `call` rejected with, after checking no printable form of it carries a secret. */
async function withheld(call: Promise<unknown>, passwords: readonly string[]): Promise<Error> {
  const error = await call.then(
    () => {
      throw new Error("the call succeeded");
    },
    (caught: unknown) => caught as Error,
  );
  expect(passwords).toContain(PROXY_PASSWORD);
  const printed = [error.message, error.stack ?? "", String(error), JSON.stringify(error)];
  const secrets = { PROXY_PASSWORD, INJECTED, SECRET, reason: "proxy-reason", body: "proxy-body" };
  for (const [name, secret] of Object.entries(secrets)) {
    expect(
      printed.some((text) => text.includes(secret)),
      `${name} in the error`,
    ).toBe(false);
  }
  return error;
}

const json = (response: ServerResponse, status: number, reason: string, body: unknown) =>
  response
    .writeHead(status, reason, { "Content-Type": "application/json" })
    .end(JSON.stringify(body));

describe("an inspecting proxy's text never reaches a Proxmox error (review 0.1.740 B1)", () => {
  it("withholds the reason, message and errors of a refusal", async () => {
    const p = await inspectingProxy((_, response, password) =>
      json(response, 403, `proxy-reason-${password} ${INJECTED}`, {
        message: `proxy-body ${password} ${INJECTED} ${SECRET}`,
        errors: { vmid: `${INJECTED} ${password}` },
      }),
    );
    const error = await withheld(api(p.url).nextId(), p.passwords);
    expect(error).toBeInstanceOf(ProxmoxError);
    expect(error.message).toBe(
      "Proxmox GET /cluster/nextid answered 403 through proxy 127.0.0.1:" +
        `${new URL(p.url).port}; Proxmox's text is withheld on proxied calls`,
    );
    expect((error as ProxmoxError).status).toBe(403);
    expect(isRetryableRace(error)).toBe(false);
  });

  it("keeps a race's class as local words, without the text that named it", async () => {
    const p = await inspectingProxy((_, response, password) =>
      json(response, 500, `VM 9001 already exists ${password}`, {
        message: `unable to create VM 9001: config file already exists ${INJECTED}`,
      }),
    );
    const error = await withheld(api(p.url).nextId(), p.passwords);
    expect(isRetryableRace(error)).toBe(true);
    expect((error as ProxmoxError).reason).toBe("already exists");
  });

  it("withholds a task's id, exitstatus and log, keeping the lock race", async () => {
    const upid = `UPID:pve2:0000AB12:00C0FFEE:6740AA00:qmclone:9000:${INJECTED}:`;
    const p = await inspectingProxy((request, response, password) => {
      const path = request.url ?? "";
      if (path.endsWith("/clone")) return json(response, 200, "OK", { data: upid });
      if (path.includes("/status")) {
        return json(response, 200, "OK", {
          data: { status: "stopped", exitstatus: `${INJECTED} can't lock file ${password}` },
        });
      }
      if (path.includes("/log")) {
        return json(response, 200, "OK", {
          data: [{ n: 1, t: `proxy-body ${password} ${INJECTED}` }],
          total: 1,
        });
      }
      return json(response, 404, "Not Found", {});
    });
    const client = api(p.url);
    const made = await client.clone("pve2", "qemu", 9000, {
      newid: 9001,
      name: "squeal-test",
      pool: "squeal",
      full: false,
      description: "squeal-managed",
    });
    const error = await withheld(client.waitTask("pve2", made), p.passwords);
    expect(error).toBeInstanceOf(ProxmoxTaskError);
    expect(isRetryableRace(error)).toBe(true);
    expect(error.message).toBe(
      "Proxmox task {upid} failed: can't lock file\nProxmox's text is withheld on proxied calls",
    );
  });

  it("keeps a guest agent that is not running a wait, not a failure", async () => {
    const p = await inspectingProxy((_, response, password) =>
      json(response, 500, `QEMU guest agent is not running ${password}`, {
        message: `proxy-body ${INJECTED}`,
      }),
    );
    await expect(api(p.url).qemuAgentInterfaces("pve2", 9001)).resolves.toBeNull();
  });

  it("withholds a transport or parser message", async () => {
    const p = await inspectingProxy((request) => {
      request.socket.end(`${INJECTED} ${PROXY_PASSWORD} not http\r\n\r\n`);
    });
    const error = await withheld(api(p.url).nextId(), p.passwords);
    expect(error.message).toMatch(/^Proxmox GET \/cluster\/nextid: [A-Za-z_ ()]+$/);
  });
});
