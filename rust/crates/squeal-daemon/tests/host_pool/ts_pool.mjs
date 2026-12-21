// TypeScript 0.1.812's own permit pool (`createPermitPool`), driven over
// stdin, beside the Rust driver in one directory (row 032-363). Imports the
// repository's `src/core` (byte-identical to `squeal--v0.1.812` for these
// files) without a build: `.js` specifiers resolve to their `.ts` sources.
//   node ts_pool.mjs <dir> <worktreeId> <hostSlots> <cpus>
// stdin: `acquire <want> <least> <kind>` says `grant <n>` (0 when null);
// `release` releases every lease; EOF closes the pool.

import { registerHooks } from "node:module";
import { createInterface } from "node:readline";

registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith(".") && specifier.endsWith(".js")) {
      return next(`${specifier.slice(0, -3)}.ts`, context);
    }
    return next(specifier, context);
  },
});
const core = (path) => import(`../../../../../src/core/${path}.ts`);
const { createPermitPool } = await core("capacity/pool");

const [, , dir, worktreeId, hostSlots, cpus] = process.argv;
const say = (line) => process.stdout.write(`${line}\n`);
const pool = createPermitPool({
  dir,
  owner: { pid: process.pid, worktreeId },
  hostSlots: Number(hostSlots),
  cpus: Number(cpus),
  cores: null,
  host: null,
});
const leases = [];
say("ready");
for await (const line of createInterface({ input: process.stdin })) {
  const [command, ...args] = line.trim().split(" ");
  if (command === "acquire") {
    const lease = pool.acquire(Number(args[0]), "fast", Number(args[1]), args[2]);
    if (lease !== null) leases.push(lease);
    say(`grant ${lease === null ? 0 : lease.grant}`);
  } else if (command === "release") {
    for (const lease of leases.splice(0)) lease.release();
    say("released");
  }
}
pool.close();
