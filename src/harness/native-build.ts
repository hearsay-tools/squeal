import { chmodSync, copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { build, type Metafile } from "esbuild";

/** 032-1170. Betas and the 0.1 comparison fixtures keep their original layout. */
export const stableRust = (version: string) =>
  /^\d+\.\d+\.\d+$/.test(version) && !/^0\.[01]\./.test(version);

// Keep the filenames cached commands use, not the code behind them. In
// particular, no old cli/ entry (including ps) may load the Node daemon.
export async function nativeDist(
  root: string,
  out: string,
  version: string,
  harness: string,
  hooks: string[],
  floor: string,
): Promise<Metafile> {
  rmSync(out, { force: true, recursive: true });
  mkdirSync(join(out, "cli"), { recursive: true });
  const { metafile } = await build({
    absWorkingDir: root,
    entryPoints: ["src/harness/native.ts"],
    outfile: join(out, "native.mjs"),
    define: { __SQUEAL_VERSION__: JSON.stringify(version) },
    bundle: true,
    platform: "node",
    format: "esm",
    target: `node${floor}`,
    metafile: true,
  });
  const emit = (path: string, body: string) => writeFileSync(join(out, path), `${body}\n`);
  const installer = readFileSync(join(root, "install.sh"), "utf8");
  emit(
    "install.sh",
    installer.replace(/^SQUEAL_VERSION=.*$/m, `SQUEAL_VERSION=${version}`).trimEnd(),
  );
  for (const name of ["squeal", "ps"]) {
    emit(
      `cli/${name}.mjs`,
      '#!/usr/bin/env node\nimport { cli } from "../native.mjs"; cli(process.argv.slice(2));',
    );
    chmodSync(join(out, "cli", `${name}.mjs`), 0o755);
  }
  if (harness === "claude-code") {
    // CI exposes this reporter even when the action passes through offline.
    for (const [source, dir, file] of [
      ["ci-runtime", "ci", "node-test-reporter.mjs"],
      ["runtime", "node-test", "reporter.mjs"],
    ] as const) {
      mkdirSync(join(out, dir));
      copyFileSync(join(root, "src/runners/node-test", source, file), join(out, dir, file));
    }
  }
  if (harness === "codex") emit("runtime.mjs", 'export { runRuntimeHook } from "./native.mjs";');
  if (harness === "pi" || harness === "opencode") {
    // The installer adds the verified shims beside the binary. A package
    // loaded directly must call the same entry, never a JS worker.
    const pi = harness === "pi";
    emit(
      pi ? "extension.mjs" : "plugin.mjs",
      `import { shim } from "./native.mjs";
export default ${pi ? 'async api => (await shim("pi"))(api)' : '{ id: "squeal", async server(input) { return (await shim("opencode")).server(input); } }'};`,
    );
    return metafile;
  }
  for (const event of hooks)
    emit(`${event}.mjs`, `import { hook } from "./native.mjs"; hook("${harness}", "${event}");`);
  return metafile;
}
