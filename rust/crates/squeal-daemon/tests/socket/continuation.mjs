import assert from "node:assert/strict";
import { createClient } from "../../../../shims/client/index.mjs";

const env = process.env;
const client = createClient({
  endpoint: env.ENDPOINT,
  version: env.VERSION,
  clone: env.CLONE,
  server: env.SERVER,
  registration: env.REGISTRATION,
  root: env.ROOT,
  session: "s",
  agent: "main",
  harness: "pi",
  process: null,
  skill: null,
  command: "squeal",
});
// Like a running host, keep the event loop alive through unreferenced waits.
const keepAlive = setTimeout(() => process.exit(1), 5000);
try {
  const options = { generation: env.GENERATION, startedMs: Date.now(), by: Date.now() + 2000 };
  const run = await client.prepare(["run"], { ...options, handed: null });
  assert.equal(run.registration, "included");
  assert.deepEqual(run.answer, ["run", null, "header and news"]);
  assert.deepEqual(await run.vote(true), { kind: "verdict", accepted: true });
  const boundary = await client.prepare(["boundary", true, true], {
    ...options,
    handed: run.generation,
  });
  assert.equal(boundary.registration, "cleared");
  assert.deepEqual(boundary.answer, ["text", "more news"]);
  assert.equal(boundary.vote, null);

  const startedMs = Date.now();
  const result = await client.prepare(["wait", 1000], {
    generation: env.GENERATION,
    startedMs,
    by: startedMs + 1000,
  });
  assert.equal(result.kind, "miss"); // last retry cannot fit, cancel rather than poll again
} finally {
  clearTimeout(keepAlive);
}
