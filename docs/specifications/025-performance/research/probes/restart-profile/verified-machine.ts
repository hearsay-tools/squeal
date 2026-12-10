// Throwaway (restart-profile probe): records a verified remote machine for the first pool of
// ~/proj's stack in the store's meta table, as a remote-key connect would (spec 026 D26.1), so a
// dormant start runs its local dormant listing. No machine is contacted. Run with tsx from ~/tool2.
import { DatabaseSync } from "node:sqlite";
import { remoteStackOf } from "./src/core/daemon/dormant-listing-wiring.ts";
import { machineRecordMetaKey, verifiedPool } from "./src/core/runner-host/remote/machine-record.ts";
import { isLocalPool } from "./src/core/runner-host/remote/pools.ts";
const root = process.argv[2];
const commonDir = `${root}/.git`;
const found = remoteStackOf(root as never, commonDir as never);
if (found === null) throw new Error("no stack for this repository");
const pool = found.stack.pools.find((p) => !isLocalPool(p));
if (pool === undefined) throw new Error("no remote pool");
const key = machineRecordMetaKey(verifiedPool(found.key, pool));
const value = JSON.stringify({ nodeVersion: process.version, platform: process.platform, arch: process.arch, at: Date.now() });
const db = new DatabaseSync(`${commonDir}/squeal/store.sqlite`);
console.log(db.prepare("pragma table_info(meta)").all().map((c) => c.name));
db.prepare("insert or replace into meta (key, value) values (?, ?)").run(key, value);
console.log("recorded", key, value);
