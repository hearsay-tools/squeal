import { lstatSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

// 032-1170: the 0.1.812 launcher already started Node. If it picked the
// refreshed Claude plugin, hand off before either CLI touches the store.
// A dangling current is still a selection. The launcher checks ownership,
// interrupted switches and the binary itself, just as for hooks/run.
declare const __SQUEAL_CLAUDE__: boolean;
if (typeof __SQUEAL_CLAUDE__ !== "undefined" && __SQUEAL_CLAUDE__) {
  const env = process.env;
  const data = env.XDG_DATA_HOME || join(env.HOME ?? "", ".local/share");
  const native = env.SQUEAL_NATIVE_HOME || join(data, "squeal/native");
  if (
    ["current", "previous.json", "pending.json"].some((name) =>
      lstatSync(join(native, name), { throwIfNoEntry: false }),
    )
  ) {
    const launcher = fileURLToPath(new URL("../../bin/squeal-launcher", import.meta.url));
    if (!process.execve) throw new Error("Cannot start native Squeal. Rerun install.sh --native.");
    process.execve("/bin/sh", ["sh", launcher, ...process.argv.slice(2)], env);
  }
}
