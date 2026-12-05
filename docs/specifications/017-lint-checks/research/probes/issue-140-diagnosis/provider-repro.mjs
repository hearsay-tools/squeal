// Throwaway probe (row 017-41, W1). The released 0.1.759 oxlint provider,
// unchanged (exported from the installed bundle, checked against the release
// tag's blob), on a real project with a real JS plugin. Each step may block
// this process's main thread from 100 ms to 5,300 ms after the call starts,
// as a long synchronous store write blocks the daemon's. The cache's store
// backing never hits, but `OxlintCache` keeps a printed config in memory, so
// a re-key of an unchanged config starts no child; the cold provider's
// `open()` is the config-miss case (a config edit changes the key). Nothing
// is written to the project or any Squeal store.
//
// usage: node provider-repro.mjs <project-root>
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { cpus, loadavg, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const here = import.meta.dirname;
const repo = resolve(here, "../../../../../..");
const release = join(process.env.HOME, ".claude/plugins/cache/hearsay/squeal/0.1.759/dist/cli/squeal.mjs");
const tagBlob = execFileSync("git", ["rev-parse", "squeal--v0.1.759:plugins/claude-code/dist/cli/squeal.mjs"], { cwd: repo, encoding: "utf8" }).trim();
const installedBlob = execFileSync("git", ["hash-object", release], { encoding: "utf8" }).trim();
if (tagBlob !== installedBlob) throw new Error("installed bundle differs from the release tag");
const source = readFileSync(release, "utf8");
const runtime = mkdtempSync(join(tmpdir(), "squeal-140-bundle-"));
writeFileSync(
  join(runtime, "released.mjs"),
  `${source.slice(0, source.lastIndexOf("// src/cli/index.ts"))}\nexport { oxlintProvider, OxlintCache };\n`,
);
const { oxlintProvider, OxlintCache } = await import(pathToFileURL(join(runtime, "released.mjs")).href);

const root = resolve(process.argv[2]);
const paths = execFileSync("git", ["ls-files", "packages/cezar/src/core/*.ts"], { cwd: root, encoding: "utf8" })
  .split("\n")
  .filter(Boolean)
  .slice(0, 16);
const files = paths.map((path) => ({ path, text: readFileSync(join(root, path), "utf8") }));
const neverHits = new OxlintCache({ get: () => null, set: () => {} });
const provider = oxlintProvider({ root, cache: neverHits });

const sleep = (ms) => Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ms);
function summary(value) {
  if (value instanceof Error) return { threw: value.message };
  if (value && "off" in value) return { off: value.off };
  if (value && "results" in value) {
    const out = { unknown: 0, pass: 0, findings: 0, reasons: new Set() };
    for (const r of value.results.values()) {
      if ("unknown" in r) {
        out.unknown++;
        out.reasons.add(r.unknown);
      } else if (r.findings.length === 0) out.pass++;
      else out.findings++;
    }
    return { ...out, reasons: [...out.reasons] };
  }
  if (value && "declaration" in value) return { declaration: value.declaration.toolVersion };
  if (value && "toolVersion" in value) return { declaration: value.toolVersion };
  if (value instanceof Map) return { inputs: value.size };
  return value;
}
async function step(label, call, block) {
  const load1 = loadavg()[0];
  const t0 = performance.now();
  const pending = call().then(
    (v) => v,
    (e) => e,
  );
  if (block) {
    await new Promise((r) => setTimeout(r, 100));
    sleep(5_200);
  }
  const value = await pending;
  console.log(JSON.stringify({ step: label, blocked: block, load1, cpus: cpus().length, ms: Math.round(performance.now() - t0), ...summary(value) }));
}

await step("cold open: --print-config", () => provider.open(), false);
await step("lint 16 files", () => provider.lint(files), false);
await step("config re-key: --print-config", () => provider.refresh("config"), true);
await step("inputs 16: --debug files", () => provider.inputs(paths), true);
await step("lint 16 files", () => provider.lint(files), true);
await step("lint 1 file, unblocked", () => provider.lint(files.slice(0, 1)), false);
await step("lint 16 files, unblocked", () => provider.lint(files), false);
await step("config re-key, unblocked", () => provider.refresh("config"), false);
await step("lint 16 files, unblocked", () => provider.lint(files), false);
await provider.close();

// A second, cold provider: every child starts, and the third timeout turns it off.
const cold = oxlintProvider({ root, cache: new OxlintCache({ get: () => null, set: () => {} }) });
await step("B cold open: --print-config", () => cold.open(), true);
await step("B cold open again, unblocked", () => cold.open(), false);
await step("B inputs 16 (memo cold): --debug files", () => cold.inputs(paths), true);
await step("B lint 16 files", () => cold.lint(files), true);
await step("B lint 16 files", () => cold.lint(files), true);
await step("B lint 1 file, unblocked", () => cold.lint(files.slice(0, 1)), false);
await step("B refresh none, unblocked", () => cold.refresh("none"), false);
await step("B refresh config, unblocked", () => cold.refresh("config"), false);
await step("B lint 16 files, unblocked", () => cold.lint(files), false);
await cold.close();
