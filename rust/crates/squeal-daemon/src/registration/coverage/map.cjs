// One bounded helper per batch, one job at a time: coverage-map holds a single
// pending payload. Its source cache ids must distinguish even two legacy maps.
const fs = require("node:fs");
const { Worker } = require("node:worker_threads");
const { wires, jobs, format, excluded } = JSON.parse(fs.readFileSync(0, "utf8"));
const worker = new Worker(process.argv[1], { workerData: { format }, execArgv: [] });
const skip = new Set(excluded);
const tables = new Map();
let id = 0;
let table;
function decode(wire, entries) {
  const map = new Map();
  for (const entry of entries) {
    if (!Array.isArray(entry) || entry.length !== 2) throw Error("invalid source entry");
    const [path, at] = entry;
    if (!Number.isSafeInteger(at) || !(at in wire.sources)) throw Error("missing source");
    const source = wire.sources[at];
    if (
      typeof path !== "string" ||
      typeof source?.path !== "string" ||
      typeof source.code !== "string"
    ) {
      throw Error("invalid executed source");
    }
    if (skip.has(source.path) || path === process.argv[2]) continue;
    if (path !== `${process.cwd()}/${source.path}`) throw Error("mismatched source path");
    map.set(path, source);
  }
  return map;
}
function sources(wire, file) {
  if (
    file.table !== undefined &&
    (!Number.isSafeInteger(file.table) || !Array.isArray(wire.tables))
  ) {
    throw Error("invalid table index");
  }
  const entries = file.table === undefined ? (file.sources ?? []) : wire.tables?.[file.table];
  if (!Array.isArray(entries) || !Array.isArray(wire.sources))
    throw Error("missing coverage table");
  if (!tables.has(entries)) {
    tables.set(entries, { map: decode(wire, entries), number: tables.size });
  }
  return tables.get(entries);
}
function start() {
  if (id === jobs.length) return worker.terminate();
  const { wire, file, job } = jobs[id];
  try {
    table = sources(wires[wire], wires[wire].files[file]);
    worker.postMessage({ ...job, type: "job", id, sources: table.number });
  } catch (e) {
    finish({ error: String(e) });
  }
}
function finish(result) {
  fs.writeFileSync(1, `${JSON.stringify({ id, ...result })}\n`);
  id++;
  start();
}
const hex = (bytes) => Buffer.from(bytes).toString("hex");
worker.on("message", (msg) => {
  if (msg.id !== id) throw Error("wrong coverage reply");
  if (msg.type === "need") {
    const given = [],
      absent = [];
    for (const path of msg.paths) {
      if (table.map.has(path)) given.push([path, table.map.get(path)]);
      else absent.push(path);
    }
    worker.postMessage({ type: "sources", id, sources: table.number, given, absent });
  } else if (msg.type === "record") {
    const { paths, parts, unread, tail } = msg.record;
    finish({
      paths,
      unread,
      tail: hex(tail),
      parts: parts.map((p) => ({ ...p, bytes: hex(p.bytes) })),
      dropped: msg.dropped?.length ?? 0,
    });
  } else if (msg.type === "error") finish({ error: msg.message });
  else throw Error("unknown coverage reply");
});
worker.on("exit", () => {
  if (id !== jobs.length) process.exitCode = 1;
});
start();
