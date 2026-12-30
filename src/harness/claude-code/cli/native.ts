import { lstatSync as nativeStat } from "node:fs";
import { flushCompileCache } from "node:module";
import { join as nativePath } from "node:path";
import { fileURLToPath as nativeLauncher } from "node:url";
import { withoutOwnCompileCache } from "../../../core/env/compile-cache.js";

// 032-1170: the 0.1.812 launcher already started Node. If it picked the
// refreshed Claude plugin, hand off before either CLI touches the store.
// A dangling current is still a selection. The launcher checks ownership,
// interrupted switches and the binary itself, just as for hooks/run.
function handOffNativeCli() {
  const env = process.env;
  const data = env.XDG_DATA_HOME || nativePath(env.HOME || "/", ".local/share");
  const native = env.SQUEAL_NATIVE_HOME || nativePath(data, "squeal/native");
  if (
    ["current", "previous.json", "pending.json"].some((name) =>
      nativeStat(nativePath(native, name), { throwIfNoEntry: false }),
    )
  ) {
    const launcher = nativeLauncher(new URL("../../bin/squeal-launcher", import.meta.url));
    if (!process.execve) throw new Error("Cannot start native Squeal. Rerun install.sh --native.");
    // execve skips Node's exit-time cache write. Without this, every Bash
    // command recompiles this bundle. Do not pass our cache to the command.
    flushCompileCache();
    process.execve(
      "/bin/sh",
      ["sh", launcher, ...process.argv.slice(2)],
      withoutOwnCompileCache(env),
    );
  }
}

handOffNativeCli();
