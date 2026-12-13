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
