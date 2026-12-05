// Throwaway probe (row 025-47): how often the store's closure-write marker and
// one worktree's states marker move, read once a second (read-only, two tiny reads).
// Usage: node marker-rate.mjs <store> <worktree id> <seconds>
import { DatabaseSync } from "node:sqlite";

const [store, id, seconds = "60"] = process.argv.slice(2);
const db = new DatabaseSync(store, { readOnly: true, timeout: 1000 });
const get = db.prepare("select value from meta where key = ?");
const dv = db.prepare("pragma data_version");
const last = {};
const moves = { closures: 0, states: 0, data: 0 };
let reads = 0;
const tick = () => {
  const now = {
    closures: get.get("closure-writes")?.value,
    states: get.get(`states-marker.${id}`)?.value,
    data: dv.get().data_version,
  };
  if (reads > 0) for (const k of Object.keys(now)) if (now[k] !== last[k]) moves[k]++;
  Object.assign(last, now);
  reads++;
  if (reads > Number(seconds)) {
    console.log(JSON.stringify({ seconds: Number(seconds), moves }));
    process.exit(0);
  }
};
tick();
setInterval(tick, 1000);
