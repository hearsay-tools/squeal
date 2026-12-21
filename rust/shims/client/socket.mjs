import { lstatSync, realpathSync } from "node:fs";
import { Socket } from "node:net";
import { dirname, isAbsolute, join } from "node:path";

// scratch/socket.rs uses the canonical system tmp, never the worktree TMPDIR.
function temporary(prefix) {
  const tmp = realpathSync("/tmp");
  const base = lstatSync(tmp);
  if (!base.isDirectory() || base.uid !== 0 || !(base.mode & 0o1000))
    throw Error("unsafe socket base");
  return `${tmp}/${prefix}-${process.geteuid()}`;
}

function liveBase(path) {
  if (!path || !isAbsolute(path)) return false;
  const stat = lstatSync(path, { throwIfNoEntry: false });
  return (
    stat?.isDirectory() &&
    stat.uid === process.geteuid() &&
    !(stat.mode & 0o002) &&
    realpathSync(path) === path
  );
}

export function liveEndpoint({ clone, runtime = process.env.XDG_RUNTIME_DIR, common }) {
  if (!/^[a-f0-9]{16}$/.test(clone)) throw Error("invalid clone id");
  const name = `squeal-${clone}.sock`;
  if (liveBase(runtime)) {
    const path = join(runtime, "squeal", name);
    if (Buffer.byteLength(path) < 104) return path;
  }
  const fallback = join(temporary("squeal"), name);
  if (lstatSync(fallback, { throwIfNoEntry: false }) || !liveBase(common)) return fallback;
  return join(common, "squeal", name);
}

// Match Scratch::socket_path on every connect. Only the owner can create,
// remove or repair anything here, even when the endpoint looks stale.
function privateEndpoint(pins) {
  const { endpoint, clone } = pins;
  const uid = process.geteuid();
  if (Buffer.byteLength(endpoint) >= 104) return false;
  if (
    endpoint !== liveEndpoint(pins) &&
    endpoint !== `${temporary("squeal-dev")}/squeal-${clone}.sock`
  )
    return false;
  const dir = dirname(endpoint);
  const parent = lstatSync(dir);
  if (!parent.isDirectory() || parent.uid !== uid || (parent.mode & 0o7777) !== 0o700) return false;
  const file = lstatSync(endpoint);
  return file.isSocket() && file.nlink === 1 && file.uid === uid && (file.mode & 0o7777) === 0o600;
}

// D9 compact byte equality also rules out duplicate keys, rounded numbers,
// BOMs and replacement of invalid UTF-8. Bound structure before JSON.parse.
function parse(body) {
  let depth = 0;
  let items = 0;
  let quoted = false;
  for (let i = 0; i < body.length; i++) {
    const b = body[i];
    if (b === 34) quoted = !quoted;
    else if (quoted) {
      if (b === 92) i++;
    } else if (b === 91 || b === 123) {
      depth++;
      items++;
    } else if (b === 93 || b === 125) depth--;
    else if (b === 44) items++;
    if (depth > 32 || items > 65536) return null;
  }
  const value = JSON.parse(body.toString("utf8"));
  return Buffer.from(JSON.stringify(value)).equals(body) ? value : null;
}

// Header and body may arrive in any pieces. Never allocate from an unchecked
// length, or retain an unbounded list of tiny buffers. One frame per phase.
function reader(max) {
  let buffer = Buffer.alloc(4);
  let offset = 0;
  let header = true;
  return (chunk) => {
    let at = 0;
    while (at < chunk.length) {
      const count = chunk.copy(buffer, offset, at);
      offset += count;
      at += count;
      if (offset < buffer.length) return undefined;
      if (!header) return at === chunk.length ? parse(buffer) : null;
      const length = buffer.readUInt32BE();
      if (!length || length > max) return null;
      buffer = Buffer.alloc(length);
      header = false;
      offset = 0;
    }
    return undefined;
  };
}

// Request::Stats is tag 7. Tag 10 belongs to hook lifecycle.
const STATS = 7;
export async function stats(pins) {
  const frame = await exchange({ ...pins, endpoint: liveEndpoint(pins) }, STATS, null, {
    by: Date.now() + 5000,
    end: performance.now() + 5000,
  });
  if (
    !Array.isArray(frame) ||
    frame.length !== 4 ||
    frame[0] !== 1 ||
    frame[2] !== true ||
    frame[3]?.server !== frame[1] ||
    !frame[3]?.writers
  )
    throw Error("missing or invalid clone Stats");
  return frame[3];
}

// Tag 18 is the history analogue of 9. Tag 19 is the pinned open for either
// binding: the target is the engine registration or the history epoch.
function packet({ clone, version, server, root, registration, history }, expires, tag, hook) {
  if (Buffer.byteLength(JSON.stringify(hook)) > 192 * 1024) return null;
  const pins = { 9: registration, 18: history, 19: history ?? registration };
  const pin = pins[tag];
  const params = tag === STATS ? null : pin === undefined ? [root, hook] : [root, pin, hook];
  const json = JSON.stringify([1, version, clone, server, expires, params]);
  const length = Buffer.byteLength(json) + 1;
  if (length > 256 * 1024) return null;
  const bytes = Buffer.alloc(length + 4);
  bytes.writeUInt32BE(length);
  bytes[4] = tag;
  bytes.write(json, 5);
  return bytes;
}

/** The request never reached the socket: no effect can have landed. */
export const UNSENT = Object.freeze({ unsent: true });

// One connection, one attempt. After the write the caller cannot infer which
// effects (if any) landed: null. Before it, UNSENT, for example a replaced
// server's greeting. Do not pass diagnostics containing inputs up.
export function exchange(pins, tag, hook, budget) {
  const { signal, background } = budget;
  const expires = Math.min(budget.by, Date.now() + (background ? 2000 : 120000));
  const end = Math.min(budget.end, performance.now() + expires - Date.now());
  const remaining = () => Math.min(expires - Date.now(), end - performance.now());
  const live = () => !signal?.aborted && remaining() > 0;
  return new Promise((resolve) => {
    let socket;
    let timer;
    let done = false;
    let sent = false;
    function finish(value) {
      if (done) return;
      done = true;
      clearTimeout(timer);
      signal?.removeEventListener("abort", fail);
      socket?.destroy();
      resolve(value);
    }
    const fail = () => finish(sent ? null : UNSENT);
    try {
      if (!live()) return fail();
      const request = tag === STATS ? undefined : packet(pins, expires, tag, hook);
      // An oversized request can never be sent: no resolve can help it.
      if (request === null) return finish(null);
      if (!privateEndpoint(pins) || !live()) return fail();
      let server = pins.server;
      let read = reader(512);
      socket = new Socket();
      socket.on("error", fail).on("end", fail).on("close", fail);
      socket.on("data", (chunk) => {
        if (done) return;
        try {
          const frame = read(chunk);
          if (!live() || frame === null) return fail();
          if (frame === undefined) return;
          if (sent) return finish(frame[1] === server ? frame : null);
          // Only a read-only Stats call can bootstrap its pin from the greeting.
          if (tag === STATS && server === undefined) server = frame[3];
          if (!/^[a-f0-9]{32}$/.test(server)) return fail();
          const greeting = [1, pins.version, pins.clone, server, "ready"];
          if (JSON.stringify(frame) !== JSON.stringify(greeting)) return fail();
          const bytes = request ?? packet({ ...pins, server }, expires, tag, hook);
          if (!bytes || !live()) return fail();
          read = reader(2 * 1024 * 1024);
          sent = true;
          socket.write(bytes);
        } catch {
          fail();
        }
      });
      signal?.addEventListener("abort", fail, { once: true });
      // A spent deadline is a miss: no time is left to send anything again.
      timer = setTimeout(() => finish(null), Math.ceil(remaining()));
      socket.connect(pins.endpoint);
      if (background) {
        timer.unref();
        socket.unref();
      }
    } catch {
      fail();
    }
  });
}
