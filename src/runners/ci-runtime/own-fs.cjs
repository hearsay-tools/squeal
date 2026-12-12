// The CI hooks' own file calls (row 018-107 (c), cause group G4): `fs` as it
// was when the first CI hook of this thread loaded, before the evidence
// wraps it (`evidence-hooks.cjs`) and before any code of the run's own, so
// neither the evidence nor a recorder or wrapper the run installs later sees
// the files the hooks write for themselves. Writes go through `open`, `write`
// and `close`, which call Node's binding: `appendFileSync` and
// `writeFileSync` look up other `fs` functions when called, wrapped by then.
// A preload the command runs ahead of the hooks has wrapped them already
// (`children.cjs` puts the hooks first where it can).
"use strict";
const fs = require("node:fs");

const { O_APPEND, O_CREAT, O_TRUNC, O_WRONLY } = fs.constants;
const {
  closeSync,
  existsSync,
  mkdirSync,
  openSync,
  readSync,
  readdirSync,
  renameSync,
  unlinkSync,
  writeSync,
} = fs;

/** `text` written to `file` opened with `flags`, all of it. */
function put(file, text, flags, mode = 0o666) {
  const fd = openSync(file, flags, mode);
  try {
    const bytes = Buffer.from(text);
    for (let at = 0; at < bytes.length; ) at += writeSync(fd, bytes, at, bytes.length - at);
  } finally {
    closeSync(fd);
  }
}

/** `file`'s text, read whole through one descriptor (row 018-110: `/proc` and the hooks' own records). */
function get(file) {
  const fd = openSync(file, fs.constants.O_RDONLY);
  try {
    const chunks = [];
    for (;;) {
      const chunk = Buffer.allocUnsafe(4096);
      const n = readSync(fd, chunk, 0, chunk.length, null);
      if (n === 0) break;
      chunks.push(chunk.subarray(0, n));
    }
    return Buffer.concat(chunks).toString("utf8");
  } finally {
    closeSync(fd);
  }
}

module.exports = Object.freeze({
  readFileSync: get,
  readdirSync,
  appendFileSync: (file, text) => put(file, text, O_WRONLY | O_CREAT | O_APPEND),
  writeFileSync: (file, text, options) =>
    put(file, text, O_WRONLY | O_CREAT | O_TRUNC, options?.mode ?? 0o666),
  existsSync,
  mkdirSync,
  renameSync,
  /** A file removed; none there is no error. */
  rmSync: (file) => {
    try {
      unlinkSync(file);
    } catch (error) {
      if (error?.code !== "ENOENT") throw error;
    }
  },
});
