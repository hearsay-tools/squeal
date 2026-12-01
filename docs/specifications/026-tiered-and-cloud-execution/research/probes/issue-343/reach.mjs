// Throwaway source-level probe. No daemon, registry, provider or network calls.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { runInNewContext } from "node:vm";

const source = readFileSync("src/core/runner-host/remote/machine-share.ts", "utf8");
const start = source.indexOf("  const reachOnce = async ()");
const end = source.indexOf("\n  const serial =", start);
assert(start >= 0 && end > start, "reachOnce source boundaries changed");
const reachSource = stripTypeScriptTypes(source.slice(start, end));
const script = `
  let machine = { id: "gone", wake: async () => {
    wakes++;
    throw new Error("Agent37 instance gone is gone (deleted, or not in this workspace)");
  } };
  let awake = false, incarnation = 0, last = 0, released = false;
  let wakes = 0, acquires = 0, claims = 0;
  const leases = () => true;
  // Models reclaim finding this same id, so retaining the machine object.
  const claimFirst = async () => { claims++; return null; };
  const options = {}, asked = {}, lane = { providerConfig: {} };
  const heldSlotIndex = () => null;
  const provider = { acquire: async () => {
    acquires++;
    return { id: "replacement", wake: async () => {} };
  } };
  const recordAcquired = async () => {};
  const refused = () => new Error("released");
  const now = () => 0, arm = () => {};
  ${reachSource}
  (async () => {
    const errors = [];
    for (let attempt = 0; attempt < 3; attempt++) {
      try { await reachOnce(); } catch (error) { errors.push(error.message); }
    }
    const retained = { id: machine.id, awake, wakes, acquires, claims, errors };
    // Control: a fresh share begins without an in-memory machine.
    machine = null;
    await reachOnce();
    return { retained, fresh: { id: machine.id, awake, wakes, acquires, claims } };
  })()
`;
const result = await runInNewContext(script, {}, { timeout: 1000 });
assert.equal(result.retained.wakes, 3);
assert.equal(result.retained.acquires, 0);
assert.equal(result.retained.id, "gone");
assert.equal(result.retained.awake, false);
assert.equal(result.fresh.acquires, 1);
assert.equal(result.fresh.id, "replacement");
console.log(JSON.stringify(result, null, 2));
