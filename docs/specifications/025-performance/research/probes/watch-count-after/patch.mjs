// Throwaway: writes squeal-wc<tag>.mjs beside a plugin bundle (dist/cli/squeal.mjs): the WCPU lines of
// ../watcher-cpu/patch.mjs ("instr": one per pass and per watch batch) and ../watch-count/patch.mjs
// ("watch": the backend's first watch, "update": every watch update, "kept": a watch batch's paths),
// with the anchors of either bundle: 0.1.735 (chokidar on Linux) or 0.1.736 (the directory backend).
// 0.1.736 (aft, rep) only: "watch" also carries scanCpuMs and scanDirs, the main-thread CPU the directory backend's
// start queue spent in its own scan (summed per scanned directory, so the other work that runs while
// the queue yields is not in it), and a "files" line when a pass hands hard-linked files to watchFiles.
// Usage: node patch.mjs <dist/cli dir> <tag>   (tag: bef = 0.1.735 | aft = abe5eb0d53 | rep = 1f190cc1d6)
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const [dir, tag] = process.argv.slice(2);
let t = readFileSync(join(dir, "squeal.mjs"), "utf8");
const count = (from) => t.split(from).length - 1;
const rep = (from, to) => {
  const n = count(from);
  if (n !== 1) throw new Error(`patch anchor found ${n} times: ${from.slice(0, 90)}`);
  t = t.replace(from, to);
};
// The first of several anchors found exactly once (they differ between the two bundles).
const repAny = (pairs) => {
  for (const [from, to] of pairs) if (count(from) === 1) return rep(from, to);
  throw new Error(`no anchor found once: ${pairs.map(([f]) => f.slice(0, 60)).join(" | ")}`);
};
const W = (obj) => `process.stderr.write("WCPU " + JSON.stringify(${obj}) + "\\n");`;
const CPU = `globalThis.__wcScan = { cpuMs: 0, dirs: 0 };
function __wcCpu() { const u = process.threadCpuUsage(); return (u.user + u.system) / 1000; }
`;
// instr (as ../watcher-cpu/patch.mjs).
rep("const pass2 = { number: this.passesStarted, startedAt: this.now() };",
  "const pass2 = { number: this.passesStarted, startedAt: this.now() }; const __t0 = performance.now();");
rep("const listed15 = [...status4.paths, ...committed];",
  "const listed15 = [...status4.paths, ...committed]; const __t1 = performance.now();");
repAny([
  ["const { paths, linkedDirs, links } = await candidatesForReconcile(this.context(), listed15);",
    "const { paths, linkedDirs, links } = await candidatesForReconcile(this.context(), listed15); const __t2 = performance.now();"],
  ["const { paths, linkedDirs, links, hardLinked } = await candidatesForReconcile(\n          this.context(),\n          listed15\n        );",
    "const { paths, linkedDirs, links, hardLinked } = await candidatesForReconcile(\n          this.context(),\n          listed15\n        ); const __t2 = performance.now();"],
]);
rep("if (!await this.emit(batch, pass2.startedAt)) return;",
  `if (!await this.emit(batch, pass2.startedAt)) return; ${W(`{ k: "pass", at: Date.now(), trigger, status: status4.paths.length, committed: committed.length, candidates: paths.length, gitMs: +(__t1 - __t0).toFixed(1), candMs: +(__t2 - __t1).toFixed(1), emitMs: +(performance.now() - __t2).toFixed(1) }`)}`);
rep("const startedAt = this.now();\n            const specChanged = paths.some(",
  "const startedAt = this.now(); const __t0 = performance.now();\n            const specChanged = paths.some(");
rep("const hinted = await candidatesFromHints(this.context(), paths);",
  "const hinted = await candidatesFromHints(this.context(), paths); const __t1 = performance.now();");
rep(`if (kept6.length > 0) await this.emit({ trigger: "watch", paths: kept6 }, startedAt);`,
  `${W(`{ k: "kept", at: Date.now(), n: kept6.length, paths: kept6.slice(0, 150) }`)} if (kept6.length > 0) await this.emit({ trigger: "watch", paths: kept6 }, startedAt); ${W(`{ k: "batch", at: Date.now(), hints: paths.length, kept: kept6.length, specChanged, rewatched, hintMs: +(__t1 - __t0).toFixed(1), totalMs: +(performance.now() - __t0).toFixed(1) }`)}`);
// watch and update lines (as ../watch-count/patch.mjs).
rep("function createWatcherBackend(platform", CPU + "function createWatcherBackend(platform");
const WATCHED = W(`{ k: "watch", at: Date.now(), backend: this.backend.name, ms: +(performance.now() - __w0).toFixed(1), cpuMs: +(__wcCpu() - __c0).toFixed(1), scanCpuMs: +(globalThis.__wcScan.cpuMs - __s0).toFixed(1), scanDirs: globalThis.__wcScan.dirs - __d0, rss: process.memoryUsage.rss() }`);
const START = "const __w0 = performance.now(), __c0 = __wcCpu(), __s0 = globalThis.__wcScan.cpuMs, __d0 = globalThis.__wcScan.dirs;";
repAny([
  ["        this.sub = await this.backend.watch(this.spec, listener);",
    `        ${START}\n        this.sub = await this.backend.watch(this.spec, listener);\n        ${WATCHED}`],
  ["          const sub = await this.backend.watch(this.spec, listener, {\n            signal: this.startAbort.signal\n          });",
    `          ${START}\n          const sub = await this.backend.watch(this.spec, listener, {\n            signal: this.startAbort.signal\n          });\n          ${WATCHED}`],
]);
rep("        await this.sub.update(next);\n        this.spec = next;",
  `        const __u0 = performance.now(), __c0 = __wcCpu();
        await this.sub.update(next);
        ${W(`{ k: "update", at: Date.now(), excluded: next.excluded.length, was: current2.excluded.length, ms: +(performance.now() - __u0).toFixed(1), cpuMs: +(__wcCpu() - __c0).toFixed(1) }`)}
        this.spec = next;`);
if (tag !== "bef") {
  // The directory backend's scan: CPU per scanned directory, start queue and later queues alike.
  rep("          this.scanFolder(dir2, item.initial, item.ino);\n",
    "          { const __sc = __wcCpu(); this.scanFolder(dir2, item.initial, item.ino); globalThis.__wcScan.cpuMs += __wcCpu() - __sc; globalThis.__wcScan.dirs++; }\n");
  // The repaired candidate (1f190cc1d6) also scans in steps of one listing: those count as scan CPU.
  if (count("            this.stepListing(this.activeListing);\n") === 1)
    rep("            this.stepListing(this.activeListing);\n",
      "            { const __sc = __wcCpu(); this.stepListing(this.activeListing); globalThis.__wcScan.cpuMs += __wcCpu() - __sc; }\n");
  repAny([
    ["          this.sub.watchFiles(files6);",
      `          this.sub.watchFiles(files6); if (files6.size > 0) ${W(`{ k: "files", at: Date.now(), n: files6.size, paths: [...files6.keys()].slice(0, 20) }`)}`],
    ["          this.sub.watchFiles(rootFiles);\n          this.linked?.watchFiles(linkedFiles2);",
      `          this.sub.watchFiles(rootFiles);\n          this.linked?.watchFiles(linkedFiles2); if (rootFiles.size + linkedFiles2.size > 0) ${W(`{ k: "files", at: Date.now(), n: rootFiles.size, linked: linkedFiles2.size, paths: [...rootFiles.keys()].slice(0, 20) }`)}`],
  ]);
}
writeFileSync(join(dir, `squeal-wc${tag}.mjs`), t);
console.log(`wrote squeal-wc${tag}.mjs`);
