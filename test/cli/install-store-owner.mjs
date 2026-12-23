// Only the fixture daemon and its descendants inherit this preload. Register
// before loading the CLI: a late child after the directory rename cannot start.
import { existsSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { isMainThread } from "node:worker_threads";

if (isMainThread && process.argv[2] === "store-process") {
  const stores = join(process.env.HOME, "stores");
  const marker = String(process.pid);
  writeFileSync(join(stores, marker), "");
  const watch = setInterval(() => {
    // Missing or unreadable files are not permission to stop.
    if (!existsSync(join(`${stores}.closed`, marker))) return;
    clearInterval(watch);
    process.kill(process.pid, "SIGTERM");
  }, 50).unref();
}
