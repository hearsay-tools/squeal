import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import { once } from "node:events";
import { chmodSync, lstatSync, mkdirSync, mkdtempSync, realpathSync, rmSync } from "node:fs";
import { createServer } from "node:net";

export const generation = `g${"1".repeat(32)}`;
export const report = `r${"2".repeat(32)}`;
export const wait = `w${"3".repeat(32)}`;
export const options = () => ({ by: Date.now() + 2000, generation, startedMs: Date.now() });

export function frame(value) {
  const body = Buffer.from(JSON.stringify(value));
  const header = Buffer.alloc(4);
  header.writeUInt32BE(body.length);
  return Buffer.concat([header, body]);
}

// A fresh synthetic clone ID in the daemon's private socket namespace. No stores.
export async function fixture(t, respond, greet = (socket, hello) => socket.write(frame(hello))) {
  const runtime = mkdtempSync(`${realpathSync("/tmp")}/sq-shim-`);
  const dir = `${runtime}/squeal`;
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  const parent = lstatSync(dir);
  assert.ok(
    parent.isDirectory() && parent.uid === process.geteuid() && (parent.mode & 0o7777) === 0o700,
  );
  const clone = randomBytes(8).toString("hex");
  const endpoint = `${dir}/squeal-${clone}.sock`;
  const facts = {
    runtime,
    endpoint,
    clone,
    version: "test",
    root: "/fixture",
    server: "a".repeat(32),
    registration: "b".repeat(32),
    harness: "pi",
    session: "s",
    agent: "main",
    process: [42],
    command: "squeal",
    skill: null,
  };
  const hello = [1, facts.version, clone, facts.server, "ready"];
  const reply = (...fields) => frame([1, facts.server, true, { hook: [1, ...fields] }]);
  const requests = [];
  const sockets = new Set();
  const server = createServer((socket) => {
    sockets.add(socket);
    socket.on("close", () => sockets.delete(socket));
    socket.on("error", (error) => {
      if (!["EPIPE", "ECONNRESET"].includes(error.code)) throw error;
    });
    let input = Buffer.alloc(0);
    socket.on("data", (data) => {
      input = Buffer.concat([input, data]);
      if (input.length < 4 || input.length < input.readUInt32BE() + 4) return;
      const body = JSON.parse(input.subarray(5).toString());
      requests.push([input[4], ...body]);
      respond(socket, body[5]?.at(-1), reply, body);
    });
    greet(socket, hello, reply);
  });
  server.listen(endpoint);
  await once(server, "listening");
  chmodSync(endpoint, 0o600);
  t.after(() => {
    for (const socket of sockets) socket.destroy();
    server.close();
    rmSync(runtime, { recursive: true, force: true });
  });
  return { facts, requests };
}
