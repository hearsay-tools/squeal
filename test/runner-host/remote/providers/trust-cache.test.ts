import {
  chmodSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  utimesSync,
  writeFileSync,
} from "node:fs";
import type { AddressInfo, Server } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { connect, createServer } from "node:tls";
import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { trustedContext } from "../../../../src/core/runner-host/remote/providers/proxy.js";
import { type Certificates, makeCertificates } from "./agent37-servers.js";

/*
 * Review 0.1.740-r2 B2 (row 026-100, wave 36.6; the human: "key on file
 * contents"): the shared trust cache keys a `SecureContext` on what the
 * `NODE_EXTRA_CA_CERTS` and `SSL_CERT_FILE` files hold, never on their
 * path, size or time. A CA replaced by another of the same size with the
 * old modification time is trusted at the next connection, and the
 * removed one no longer is.
 */

const scratch = mkdtempSync(join(tmpdir(), "squeal-trust-cache-"));
let a: Certificates;
let b: Certificates;
let serverA: Server;
let serverB: Server;

async function listen(certificates: Certificates): Promise<Server> {
  const server = createServer({ key: certificates.key, cert: certificates.cert }, (socket) => {
    socket.on("error", () => {});
    socket.end();
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  return server;
}

beforeAll(async () => {
  for (const name of ["a", "b"]) mkdirSync(join(scratch, name));
  a = makeCertificates(join(scratch, "a"));
  b = makeCertificates(join(scratch, "b"));
  serverA = await listen(a);
  serverB = await listen(b);
});

afterAll(async () => {
  for (const server of [serverA, serverB]) {
    await new Promise<void>((done) => server.close(() => done()));
  }
  rmSync(scratch, { recursive: true, force: true });
});

/** Whether a new TLS connection under `env`'s trust accepts the server: "ok", or the error code. */
function handshake(server: Server, env: NodeJS.ProcessEnv): Promise<string> {
  const { port } = server.address() as AddressInfo;
  return new Promise((resolve) => {
    const socket = connect({
      host: "localhost",
      port,
      servername: "localhost",
      secureContext: trustedContext(env),
    });
    socket.once("secureConnect", () => {
      socket.destroy();
      resolve("ok");
    });
    socket.once("error", (error: NodeJS.ErrnoException) => resolve(error.code ?? "error"));
  });
}

/** `ca`'s PEM padded with trailing newlines to `size` bytes, as a bundle file holds it. */
function padded(ca: string, size: number): string {
  const pem = readFileSync(ca, "utf8");
  expect(pem.length).toBeLessThan(size);
  return pem + "\n".repeat(size - pem.length);
}

const FIXED = new Date("2026-01-01T00:00:00Z");

describe("the trust cache keyed by file contents (review 0.1.740-r2 B2)", () => {
  it("trusts a same-size replacement CA with the old modification time, and drops the old one", async () => {
    const bundle = join(scratch, "rotate.pem");
    writeFileSync(bundle, padded(a.caFile, 2048));
    utimesSync(bundle, FIXED, FIXED);
    const env = { SSL_CERT_FILE: bundle };
    expect(await handshake(serverA, env)).toBe("ok");
    expect(await handshake(serverB, env)).not.toBe("ok");

    const next = join(scratch, "rotate.pem.new");
    writeFileSync(next, padded(b.caFile, 2048));
    utimesSync(next, FIXED, FIXED);
    const before = statSync(bundle);
    renameSync(next, bundle);
    const after = statSync(bundle);
    expect([after.size, after.mtimeMs]).toEqual([before.size, before.mtimeMs]);

    expect(await handshake(serverB, env)).toBe("ok");
    expect(await handshake(serverA, env)).not.toBe("ok");
  });

  it("trusts an in-place rewrite that keeps size and modification time", async () => {
    const bundle = join(scratch, "rewrite.pem");
    writeFileSync(bundle, padded(a.caFile, 2048));
    utimesSync(bundle, FIXED, FIXED);
    const env = { NODE_EXTRA_CA_CERTS: bundle };
    expect(await handshake(serverA, env)).toBe("ok");
    writeFileSync(bundle, padded(b.caFile, 2048));
    utimesSync(bundle, FIXED, FIXED);
    expect(await handshake(serverB, env)).toBe("ok");
    expect(await handshake(serverA, env)).not.toBe("ok");
  });

  it("reuses one context while the files are unchanged", () => {
    const env = { SSL_CERT_FILE: a.caFile };
    expect(trustedContext(env)).toBe(trustedContext(env));
    expect(trustedContext({})).toBe(trustedContext({ SSL_CERT_FILE: "" }));
  });

  it("shares one context between two paths with the same contents, per variable", () => {
    const copy = join(scratch, "copy-of-a.pem");
    writeFileSync(copy, readFileSync(a.caFile));
    expect(trustedContext({ SSL_CERT_FILE: copy })).toBe(
      trustedContext({ SSL_CERT_FILE: a.caFile }),
    );
    expect(trustedContext({ SSL_CERT_FILE: copy })).not.toBe(
      trustedContext({ SSL_CERT_FILE: b.caFile }),
    );
  });

  it("keys an unreadable file as absent, and rebuilds once it can be read", async () => {
    const bundle = join(scratch, "later.pem");
    const env = { SSL_CERT_FILE: bundle };
    expect(trustedContext(env)).toBe(trustedContext({}));
    expect(await handshake(serverA, env)).not.toBe("ok");
    writeFileSync(bundle, readFileSync(a.caFile));
    chmodSync(bundle, 0o000);
    // Root reads any file: the unreadable case holds only for another user.
    if (process.getuid?.() !== 0) expect(trustedContext(env)).toBe(trustedContext({}));
    chmodSync(bundle, 0o644);
    expect(await handshake(serverA, env)).toBe("ok");
  });
});
