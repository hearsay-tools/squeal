import { createClient } from "../client/index.mjs";

// One clock for lookup, socket calls and host acceptance. The socket takes
// integer epoch milliseconds. Don't extend an operation on a clock rollback.
export function deadline(ms = 2000) {
  const startedMs = Date.now();
  const by = startedMs + Math.floor(ms);
  const end = performance.now() + ms;
  const left = () => Math.min(by - Date.now(), end - performance.now());
  return { startedMs, by, left };
}

// Even a host which ignores AbortSignal cannot keep the hook waiting.
export async function within(limit, call) {
  const ms = limit.left();
  if (ms <= 0) return null;
  const controller = new AbortController();
  let timer;
  const timeout = new Promise((resolve) => {
    timer = setTimeout(() => resolve(null), ms);
  });
  try {
    const result = await Promise.race([call(controller.signal), timeout]);
    if (result != null && result.error === undefined && limit.left() > 0) return result;
  } catch {
    // SDK failures, like a missed response, are not acceptance.
  } finally {
    clearTimeout(timer);
  }
  controller.abort();
  return null;
}

export function sessions(host, binding) {
  const parents = new Map();
  const active = new Map();
  const saw = ({ id, parentID }) => parents.set(id, parentID ?? null);

  async function identify(id, limit) {
    const seen = new Set();
    let root = id;
    for (let hops = 0; hops <= 8; hops++) {
      if (seen.has(root) || limit.left() <= 0) return null;
      seen.add(root);
      if (!parents.has(root)) {
        const result = await within(limit, (signal) => host.get({ path: { id: root }, signal }));
        if (result?.data?.id !== root) return null;
        if (!parents.has(root)) saw(result.data);
      }
      const parent = parents.get(root);
      if (parent === null) {
        if (root !== id && id === "main") return null;
        const agent = root === id ? "main" : id;
        if (root.includes("\n") || agent.includes("\n")) return null;
        const key = `${root}\n${agent}`;
        if (!active.has(key)) {
          const client = createClient({
            ...binding,
            harness: "opencode",
            session: root,
            agent,
            skill: null,
          });
          active.set(key, { client, session: root, agent, generation: null, registered: false });
        }
        return active.get(key);
      }
      root = parent;
    }
    return null;
  }

  async function end(c, whole, limit) {
    const pending = [];
    for (const [key, record] of active) {
      if (record !== c && !(whole && record.session === c.session)) continue;
      active.delete(key);
      record.retired = true;
      if (record.registering) pending.push(record.registering);
    }
    if (pending.length) await within(limit, () => Promise.allSettled(pending));
    await c.client.end(whole ? "endSession" : "endConsumer", {
      generation: c.generation,
      by: limit.by,
    });
  }

  async function dispose(limit) {
    // Disposal is not a session deletion. Never look up an unknown generation
    // here: a successor may already own the same session and agent.
    for (const c of active.values()) {
      if (limit.left() <= 0) break;
      if (c.opened && c.generation !== null)
        await c.client.end("endConsumer", { generation: c.generation, by: limit.by });
    }
    active.clear();
  }

  return { saw, identify, end, dispose, forget: (id) => parents.delete(id) };
}

// As in bridge-client's heldAnswer, acceptance is a timely answer at
// the plugin. A refused prompt or an invalid part id is not a rollback.
export async function ask(c, event, limit, signal, onAccept) {
  if (c.retired || limit.left() <= 0) return null;
  const generation = c.generation;
  const result = await c.client.prepare(event, {
    startedMs: limit.startedMs,
    by: limit.by,
    generation,
    signal,
  });
  if (result.kind !== "answer") return null;
  // Only the client validates a successor. Never let a delayed reply
  // overwrite a pin issued to a concurrent call.
  const same = c.generation === generation || c.generation === result.generation;
  const accept = same && !c.retired && !signal?.aborted && limit.left() > 0;
  if (accept && c.generation === generation) c.generation = result.generation;
  if (accept) onAccept?.(result.answer);
  if (result.vote) await result.vote(accept);
  return accept && !c.retired && c.generation === result.generation ? result.answer : null;
}

export async function register(c, limit) {
  const origin = ["register"];
  const opened = await c.client.open(origin, { by: limit.by });
  if (opened.kind !== "opened") return null;
  c.opened = true;
  c.generation = opened.generation;
  const result = await ask(c, origin, limit);
  c.registered = result?.[1] === true;
  return c.registered ? result : null;
}
