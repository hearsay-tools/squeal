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
  const kept = await client.prepare(["start", "reload"], { ...options, kept: env.GENERATION });
  assert.deepEqual(kept.answer, ["text", null]);
  assert.equal(kept.generation, env.GENERATION);
  assert.equal(kept.vote, null);
  assert.equal(kept.registration, null);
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

  let pin = env.GENERATION;
  const renewed = await client.prepare(["boundary", false, true], {
    generation: pin,
    startedMs: Date.now(),
    by: Date.now() + 2000,
    renew(prior, generation) {
      if (pin !== prior) return false;
      pin = generation;
      return true;
    },
  });
  assert.equal(renewed.renewedFrom, env.GENERATION);
  assert.notEqual(pin, env.GENERATION);
  assert.equal(renewed.generation, pin);
  assert.equal(renewed.registration, "included");
  assert.deepEqual(renewed.answer, ["text", "repeated header"]);
  assert.deepEqual(await renewed.vote(true), { kind: "verdict", accepted: true });
} finally {
  clearTimeout(keepAlive);
}
