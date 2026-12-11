// Throwaway (restart-profile-0.1.800 probe): times 0.1.800's checkIgnored over a path list, and its two parts:
// the per-path symlink probe (SymlinkProbe.linkAbove, awaited one path at a time as checkIgnored does) and the batch.
// Run from a 0.1.800 checkout root: tsx ignore-probe.ts <root> <paths file>
import { readFileSync } from "node:fs";
import { performance } from "node:perf_hooks";
import { checkIgnored } from "./src/core/watcher/git.ts";
import { SymlinkProbe } from "./src/core/watcher/links.ts";
const [root, file] = process.argv.slice(2);
const paths = readFileSync(file, "utf8").split("\n").filter(Boolean);
let t = performance.now();
const ignored = await checkIgnored(root as never, paths as never);
console.log(`checkIgnored: paths=${paths.length} ignored=${ignored.size} ms=${(performance.now() - t).toFixed(0)}`);
const Probe = SymlinkProbe as unknown as (new (root: string) => { linkAbove(p: string): Promise<string | null> }) | undefined;
if (Probe !== undefined) {
  t = performance.now();
  const probe = new Probe(root);
  let beyond = 0;
  for (const path of paths) if ((await probe.linkAbove(path)) !== null) beyond += 1;
  console.log(`  symlink probe alone: beyond-a-link=${beyond} ms=${(performance.now() - t).toFixed(0)}`);
} else console.log("  SymlinkProbe not exported; probe alone not timed");
