import fs from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { basename } from "node:path";

/*
 * Row 018-67: a preload (`--import`) that makes every open of a file named
 * `stall.txt` a read the operating system never ends. The read waits on the
 * fifo `SQUEAL_TEST_STALL_FIFO` names, opened for reading and writing so the
 * open itself returns, and nothing ever writes to it: the request holds one
 * of Node's thread pool threads and keeps the process alive, as a hung
 * network file system does. Every `node:fs/promises` importer sees it.
 *
 * Row 018-107 (review 0.1.803-r2 B6): in `ci record`'s own process (the
 * test entry), a synchronous open of `stall.txt` blocks the same way, and
 * says so on stderr first (`SYNC_STALL`): a read `ci record` takes itself,
 * outside a child it can kill, never ends.
 *
 * Review 0.1.803-r3 B6: with `SQUEAL_TEST_STALL_MARKER`, a held read of
 * `stall.txt` writes that file, and an open of `error.txt` waits for it and
 * then fails with EIO: an end read that fails while another never ends.
 */

const fifo = process.env.SQUEAL_TEST_STALL_FIFO;
const promises = fs.promises;
const open = promises.open;

const marker = process.env.SQUEAL_TEST_STALL_MARKER;

promises.open = async (path, ...rest) => {
  const name = basename(String(path));
  if (fifo !== undefined && name === "stall.txt") {
    const fd = fs.openSync(fifo, fs.constants.O_RDWR);
    if (marker !== undefined) fs.writeFileSync(marker, String(process.pid));
    await new Promise((resolve) => fs.read(fd, Buffer.alloc(1), 0, 1, null, resolve));
  }
  if (marker !== undefined && name === "error.txt") {
    // Only once a read of `stall.txt` is held, so the error never comes first.
    while (!fs.existsSync(marker)) await new Promise((resolve) => setTimeout(resolve, 5));
    throw Object.assign(new Error("PROBE_EIO"), { code: "EIO" });
  }
  return open(path, ...rest);
};

/** What this preload writes to stderr before a synchronous open of `stall.txt` blocks. */
export const SYNC_STALL = "SYNC_FALLBACK_REOPEN";
const openSync = fs.openSync;
const readSync = fs.readSync;
fs.openSync = (path, ...rest) => {
  const outer = process.argv[1]?.endsWith("record-exit-entry.ts") === true;
  if (fifo !== undefined && outer && basename(String(path)) === "stall.txt") {
    process.stderr.write(`${SYNC_STALL}\n`);
    readSync(openSync(fifo, fs.constants.O_RDWR), Buffer.alloc(1), 0, 1, null);
  }
  return openSync(path, ...rest);
};
syncBuiltinESMExports();
