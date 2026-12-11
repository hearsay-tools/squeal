#!/usr/bin/env node
// Checks mem.mjs's split on this Node: each case runs in a fresh child
// process, allocates one kind of memory (about 64 MiB) and keeps it, and
// reports which class's anonymous memory grew. Run it with the Node the probe
// runs the daemons on. Prints one JSON line per case, then a table.
//
// Usage: node classify-check.mjs
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { CLASSES, mib, reading } from "./mem.mjs";

const SIZE = 64 * 1024 * 1024;

/** Each case allocates about SIZE bytes of one kind and keeps it in `globalThis.keep`. */
const CASES = {
  "js-objects": `globalThis.keep = Array.from({ length: ${SIZE / 64} }, (_, i) => ({ i, j: i + 1, k: [i] }));`,
  // One flat two-byte string of SIZE bytes (the "é" makes it two-byte), as V8 keeps a non-ASCII bundle source.
  "js-string": `globalThis.keep = ("é" + "x".repeat(${SIZE / 2 - 1})).normalize("NFD").normalize("NFC");`,
  "buffer-large": `globalThis.keep = Buffer.alloc(${SIZE}, 1);`,
  "buffers-32k": `globalThis.keep = Array.from({ length: ${SIZE / 32768} }, () => Buffer.alloc(32768, 1));`,
  "sqlite-cache": `const { DatabaseSync } = await import("node:sqlite");
     const db = new DatabaseSync(":memory:");
     db.exec("PRAGMA cache_size = -131072; CREATE TABLE t (v BLOB)");
     const ins = db.prepare("INSERT INTO t VALUES (?)");
     const row = Buffer.alloc(4000, 7);
     db.exec("BEGIN"); for (let i = 0; i < ${SIZE / 4000}; i++) ins.run(row); db.exec("COMMIT");
     globalThis.keep = db;`,
  wasm: `const m = new WebAssembly.Memory({ initial: ${SIZE / 65536} });
     new Uint8Array(m.buffer).fill(1); globalThis.keep = m;`,
  "worker-js": `const { Worker } = await import("node:worker_threads");
     const w = new Worker(\`globalThis.keep = Array.from({ length: ${SIZE / 64} }, (_, i) => ({ i, j: i + 1, k: [i] }));
       require("node:worker_threads").parentPort.postMessage(1); setInterval(() => {}, 1e6);\`, { eval: true });
     await new Promise((r) => w.once("message", r)); globalThis.keep = w;`,
  "worker-sqlite": `const { Worker } = await import("node:worker_threads");
     const w = new Worker(\`const { DatabaseSync } = require("node:sqlite");
       const db = new DatabaseSync(":memory:");
       db.exec("PRAGMA cache_size = -131072; CREATE TABLE t (v BLOB)");
       const ins = db.prepare("INSERT INTO t VALUES (?)");
       const row = Buffer.alloc(4000, 7);
       db.exec("BEGIN"); for (let i = 0; i < ${SIZE / 4000}; i++) ins.run(row); db.exec("COMMIT");
       globalThis.keep = db; require("node:worker_threads").parentPort.postMessage(1); setInterval(() => {}, 1e6);\`, { eval: true });
     await new Promise((r) => w.once("message", r)); globalThis.keep = w;`,
};

if (process.argv[2] === "--case") {
  const { Worker } = await import("node:worker_threads");
  // Start a worker first in every case, so the worker cases' fixed cost (a second isolate) is in the baseline.
  const idle = new Worker("require('node:worker_threads').parentPort.postMessage(1); setInterval(() => {}, 1e6);", { eval: true });
  await new Promise((r) => idle.once("message", r));
  await new Promise((r) => setTimeout(r, 500));
  const before = reading(process.pid);
  await (0, eval)(`(async () => { ${CASES[process.argv[3]]} })()`);
  await new Promise((r) => setTimeout(r, 500));
  const after = reading(process.pid);
  const delta = Object.fromEntries(
    Object.keys(before.byClass).map((c) => [c, after.byClass[c].anon - before.byClass[c].anon]),
  );
  console.log(JSON.stringify({ case: process.argv[3], delta, pssDelta: after.rollup.Pss - before.rollup.Pss }));
  process.exit(0);
}

const rows = [];
for (const name of Object.keys(CASES)) {
  const r = spawnSync(process.execPath, [fileURLToPath(import.meta.url), "--case", name], { encoding: "utf8" });
  const line = r.stdout.trim().split("\n").pop();
  console.log(line || r.stderr);
  try {
    rows.push(JSON.parse(line));
  } catch {}
}
console.log(`\nNode ${process.version}; anonymous MiB added per class, each case about ${mib(SIZE)} MiB\n`);
console.log(`| Case | ${CLASSES.join(" | ")} | PSS |`);
console.log(`|---|${CLASSES.map(() => "---:").join("|")}|---:|`);
for (const r of rows)
  console.log(
    `| ${r.case} | ${CLASSES.map((c) => mib(r.delta[c]).toFixed(1)).join(" | ")} | ${mib(r.pssDelta).toFixed(1)} |`,
  );
