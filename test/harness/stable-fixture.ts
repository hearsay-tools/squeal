// A private HOME with the plugins of a stable release from 0.2.0 on, and a
// stand-in for its native program (032-1170).
import { type SpawnOptions, spawn, spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { buildPlugin } from "../../src/harness/build.js";
import { CLAUDE_CODE_PLUGIN } from "../../src/harness/claude-code/build.js";
import { buildCodexRuntime, CODEX_RUNTIME } from "../../src/harness/codex/build.js";
import { tempDir } from "../store/helpers.js";

export const version = "0.2.0";

export async function fixture() {
  const home = realpathSync(tempDir("rust-default-"));
  const claude = join(home, ".claude/plugins/cache/hearsay/squeal", version);
  const codex = join(home, ".codex/plugins/data/squeal-hearsay/versions", version);
  for (const path of [claude, codex]) mkdirSync(join(path, "dist/cli"), { recursive: true });
  writeFileSync(join(claude, "dist/cli/front-desk.mjs"), "stale engine");
  await buildPlugin({ ...CLAUDE_CODE_PLUGIN, pluginDir: claude }, version);
  await buildCodexRuntime({ ...CODEX_RUNTIME, pluginDir: codex }, version);
  mkdirSync(join(claude, "bin"), { recursive: true });
  writeFileSync(
    join(claude, "bin/squeal-launcher"),
    readFileSync("plugins/claude-code/bin/squeal-launcher"),
    { mode: 0o755 },
  );
  // Only Node: its own folder can hold the real harnesses.
  const tools = join(home, "tools");
  mkdirSync(tools);
  symlinkSync(process.execPath, join(tools, "node"));
  const env: Record<string, string> = {
    HOME: home,
    PATH: `${tools}:/usr/bin:/bin`,
    TMPDIR: home,
    XDG_RUNTIME_DIR: home,
    SQUEAL_RELEASE_SOURCE: join(home, "offline"),
  };
  const run = (args: string[], input = "{}", timeout = 3000) =>
    spawnSync(process.execPath, args, { env, cwd: home, encoding: "utf8", input, timeout });
  const start = (args: string[], options: SpawnOptions = {}) =>
    spawn(process.execPath, args, { env, cwd: home, ...options });
  return { home, tools, claude, codex, run, start, env };
}
export type Fixture = Awaited<ReturnType<typeof fixture>>;

/** Packs the stand-in as this release, and lets the installer see no process of this machine. */
export async function release(
  { home, tools, env }: Pick<Fixture, "home" | "tools" | "env">,
  script = "",
) {
  const { packageRustBundle } = await import("../../scripts/package-rust-bundle.js");
  const binary = join(home, "program");
  writeFileSync(
    binary,
    `#!/bin/sh\nif [ "$1" = --version ]; then echo ${version}; exit; fi\n${script}`,
    {
      mode: 0o755,
    },
  );
  // Also a pause in the middle of an installation: it lasts while `held` exists.
  writeFileSync(
    join(tools, "ps"),
    `#!/bin/sh
i=0
if [ -e "$HOME/held" ]; then : > "$HOME/reached"; fi
while [ -e "$HOME/held" ] && [ $i -lt 1000 ]; do sleep 0.02; i=$((i+1)); done
`,
    { mode: 0o755 },
  );
  const os = process.platform === "linux" ? "unknown-linux-musl" : "apple-darwin";
  env.SQUEAL_RELEASE_SOURCE = join(home, "release");
  await packageRustBundle({
    binary,
    version,
    target: `${process.arch === "x64" ? "x86_64" : "aarch64"}-${os}`,
    out: env.SQUEAL_RELEASE_SOURCE,
    commit: "a".repeat(40),
  });
}
