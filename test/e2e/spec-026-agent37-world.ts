import { spawnSync } from "node:child_process";
import { createServer as createHttpServer, type IncomingMessage } from "node:http";
import { createServer as createHttpsServer } from "node:https";
import { type AddressInfo, connect, type Server, type Socket } from "node:net";
import {
  acceptOf,
  FrameDecoder,
  OPCODE,
} from "../../src/core/runner-host/remote/providers/agent37/websocket.js";
import type { Certificates } from "../runner-host/remote/providers/agent37-servers.js";
import { serverFrame } from "../runner-host/remote/providers/agent37-servers.js";
import { certificates, remoteSshdMissing, type Sshd, startSshd } from "./remote-sshd.js";

/*
 * Spec 026 row 026-16: Agent37 as the daemon meets it, all on this
 * machine. The control plane is the row 026-15 mock (`mockAgent37Api`);
 * this file adds the rest of the path a real `ssh` takes through Squeal's
 * `remote-tunnel agent37`: an HTTP `CONNECT` proxy that sends
 * `<id>.squeal.test:443` to a TLS WebSocket server, which bridges each
 * upgraded connection to a non-root `sshd` on 127.0.0.1. The `sshd` takes
 * only a temporary key and runs every command with a HOME of the test's,
 * so the "instance" is a directory; an `ssh` first on PATH logs in as this
 * user (Agent37's `node` login does not exist here) and reads no real
 * `~/.ssh`.
 *
 * Spec 029 D2.5: `certificates` and `startSshd` live in `remote-sshd.ts`
 * now; kept here as bindings for the tests that import them from this file.
 */
export type { Sshd };
export { certificates, startSshd };

/** The tunnel host template the provider is given: certificates and the proxy know its domain. */
export const TUNNEL_TEMPLATE = "{id}.squeal.test";

/** Why this machine cannot run the Agent37 world, or `undefined`. */
export function agent37WorldMissing(): string | undefined {
  if (process.platform === "win32") return "Windows";
  if (spawnSync("sh", ["-c", "command -v openssl"]).status !== 0) return "no openssl";
  return remoteSshdMissing();
}

const portOf = (server: Server) => (server.address() as AddressInfo).port;

function closing(server: Server, sockets: Set<Socket>): () => Promise<void> {
  return () => {
    for (const socket of sockets) socket.destroy();
    return new Promise((resolve) => server.close(() => resolve()));
  };
}

export interface Proxy {
  readonly url: string;
  /** Each `CONNECT` target, in order. */
  readonly targets: string[];
  close(): Promise<void>;
}

/** A `CONNECT` proxy: `*.squeal.test:443` goes to `tunnelPort`, any other host to 127.0.0.1. */
export async function routingProxy(tunnelPort: () => number): Promise<Proxy> {
  const targets: string[] = [];
  const sockets = new Set<Socket>();
  const server = createHttpServer((_request, response) => response.writeHead(405).end());
  server.on("connection", (socket) => sockets.add(socket));
  server.on("connect", (request: IncomingMessage, client: Socket, head: Buffer) => {
    const target = request.url ?? "";
    targets.push(target);
    const colon = target.lastIndexOf(":");
    const host = target.slice(0, colon);
    const port = host.endsWith(".squeal.test") ? tunnelPort() : Number(target.slice(colon + 1));
    const upstream = connect(port, "127.0.0.1", () => {
      client.write("HTTP/1.1 200 Connection Established\r\n\r\n");
      if (head.length > 0) upstream.write(head);
      upstream.pipe(client);
      client.pipe(upstream);
    });
    sockets.add(upstream);
    upstream.on("error", () => client.destroy());
    client.on("error", () => upstream.destroy());
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  return {
    url: `http://127.0.0.1:${portOf(server)}`,
    targets,
    close: closing(server, sockets),
  };
}

export interface Bridge {
  readonly port: number;
  /** The `X-Agent37-Key` of each upgrade, in order. */
  readonly keys: (string | undefined)[];
  close(): Promise<void>;
}

/**
 * The tunnel endpoint: a TLS WebSocket server whose every upgraded
 * connection carries SSH to `sshPort`, binary frames each way. An upgrade
 * without `key` in `X-Agent37-Key` is refused with 401, as Agent37 does.
 */
export async function sshBridge(
  certs: Certificates,
  key: string,
  sshPort: () => number,
): Promise<Bridge> {
  const keys: (string | undefined)[] = [];
  const sockets = new Set<Socket>();
  const server = createHttpsServer({ key: certs.key, cert: certs.cert });
  server.on("secureConnection", (socket) => sockets.add(socket));
  server.on("upgrade", (request: IncomingMessage, socket: Socket) => {
    const given = request.headers["x-agent37-key"];
    keys.push(typeof given === "string" ? given : undefined);
    if (given !== key) {
      socket.end("HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\n\r\n");
      return;
    }
    const accept = acceptOf(String(request.headers["sec-websocket-key"]));
    const ssh = connect(sshPort(), "127.0.0.1");
    sockets.add(ssh);
    socket.write(
      `HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`,
    );
    const decoder = new FrameDecoder();
    socket.on("data", (chunk: Buffer) => {
      for (const frame of decoder.push(chunk)) {
        if (frame.opcode === OPCODE.binary || frame.opcode === OPCODE.continuation) {
          ssh.write(frame.payload);
        }
        if (frame.opcode === OPCODE.close) {
          socket.end(serverFrame(OPCODE.close, frame.payload));
          ssh.end();
        }
      }
    });
    ssh.on("data", (chunk: Buffer) => socket.write(serverFrame(OPCODE.binary, chunk)));
    ssh.on("end", () => socket.end(serverFrame(OPCODE.close, Buffer.from([0x03, 0xe8]))));
    ssh.on("error", () => socket.destroy());
    socket.on("error", () => ssh.destroy());
    socket.on("close", () => ssh.destroy());
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  return { port: portOf(server), keys, close: closing(server, sockets) };
}
