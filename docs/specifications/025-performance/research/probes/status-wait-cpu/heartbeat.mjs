// Throwaway probe (row 025-47): keeps the scratch worktree's daemon record
// fresh, as a live daemon's heartbeat would, with a socket path no daemon
// listens on, so a wait in the scratch clone judges the daemon alive and
// reaches no real daemon. Usage: node heartbeat.mjs <store> <worktree id> <socket path> [interval ms]
import { DatabaseSync } from "node:sqlite";

const [store, id, socket, every = "2000"] = process.argv.slice(2);
const db = new DatabaseSync(store, { timeout: 1000 });
const beat = db.prepare(
  "update worktrees set daemon_heartbeat_at = ?, daemon_socket = ?, daemon_started_at = coalesce(daemon_started_at, ?) where id = ?",
);
const tick = () => beat.run(Date.now(), socket, Date.now(), id);
tick();
setInterval(tick, Number(every));
