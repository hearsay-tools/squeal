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

// The instance's binding (032-385). The first one fixes root and clone; a
// later resolution elsewhere is ignored, never adopted. `end` facts serve
// that cleanup only. Without a resolver the binding is static.
export function bindings(initial, resolver) {
  let current = null;
  let location = null;
  function valid(facts) {
    if (!facts || typeof facts !== "object") return false;
    location ??= { root: facts.root, clone: facts.clone };
    return facts.root === location.root && facts.clone === location.clone;
  }
  if (valid(initial)) current = initial;
  return {
    current: () => current,
    async resolve(phase, limit) {
      if (typeof resolver !== "function") return current;
      const facts = await within(limit, (signal) => resolver({ phase, by: limit.by, signal }));
      if (!valid(facts)) return null;
      if (phase !== "end") current = facts;
      return facts;
    },
    // A refused binding is stale for everyone; the next safe boundary resolves.
    drop(facts) {
      if (current === facts) current = null;
    },
  };
}

const stale = new Set(["NotRegistered", "Conflict"]);

export function sessions(host, owner, connect = createClient) {
  const parents = new Map();
  const active = new Map();
  const saw = ({ id, parentID }) => parents.set(id, parentID ?? null);
  const pins = (c, facts) => ({
    ...facts,
    harness: "opencode",
    session: c.session,
    agent: c.agent,
    skill: null,
  });
  function bound(c, facts = owner.current()) {
    if (!facts) return null;
    if (c.facts !== facts) {
      try {
        c.client = connect(pins(c, facts));
      } catch {
        return null; // Invalid owner facts: no client, no I/O.
      }
      c.facts = facts;
    }
    return c.client;
  }
  // One call, then once more only if it was proven unsent. Never after a write.
  // A stopped root has no validation, so no new news: no speculative wait
  // holds a history-only owner open. Settle, Stop and endTurn still ask.
  async function call(c, phase, limit, send) {
    if (phase === "wait" && owner.current()?.history) return null;
    let client = bound(c);
    if (!client && phase !== "wait") client = bound(c, await owner.resolve(phase, limit));
    if (!client) return null;
    let result = await send(client);
    if (result.kind === "unsent" && phase !== "wait" && limit.left() > 0) {
      const facts = await owner.resolve(phase, limit);
      client = facts && limit.left() > 0 ? bound(c, facts) : null;
      if (client) result = await send(client);
    }
    if (result.kind === "refused" && stale.has(result.reason)) owner.drop(c.facts);
    return result;
  }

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
          const c = { session: root, agent, generation: null, registered: false };
          c.call = (phase, limit, send) => call(c, phase, limit, send);
          active.set(key, c);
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
    await close(c, whole ? "endSession" : "endConsumer", limit);
  }

  // Only an exact generation, never null: that could end a successor. End
  // facts serve this cleanup only and never start validation.
  async function close(c, target, limit) {
    const generation = c.generation;
    if (generation === null) return;
    const send = (client) => client.end(target, { generation, by: limit.by });
    let client = bound(c);
    let result = client ? await send(client) : { kind: "unsent" };
    if (result.kind !== "unsent" || limit.left() <= 0) return;
    const facts = await owner.resolve("end", limit);
    if (!facts || limit.left() <= 0) return;
    try {
      client = connect(pins(c, facts));
    } catch {
      return;
    }
    await send(client);
  }

  async function dispose(limit) {
    // Disposal is not a session deletion. Never look up an unknown generation
    // here: a successor may already own the same session and agent.
    for (const c of active.values()) {
      if (limit.left() <= 0) break;
      if (c.opened && c.generation !== null) await close(c, "endConsumer", limit);
    }
    active.clear();
  }

  return { saw, identify, end, dispose, forget: (id) => parents.delete(id) };
}

// Keep the receipt on the exact call that rotated this pin. A concurrent
// Prepare can observe that change, but cannot take credit for it.
function renewal(c, generation, live, current) {
  const eligible = () => current?.() && !c.registering && live();
  let renewed;
  return {
    renew(prior, next) {
      if (generation === null || prior !== generation || c.generation !== generation || !eligible())
        return false;
      c.generation = next;
      renewed = next;
      return true;
    },
    matches(result) {
      if (renewed === undefined)
        return result.renewedFrom === undefined && c.generation === generation;
      return (
        eligible() &&
        result.renewedFrom === generation &&
        result.generation === renewed &&
        c.generation === renewed &&
        result.registration === null &&
        !!result.vote
      );
    },
  };
}

// As in bridge-client's heldAnswer, acceptance is a timely answer at
// the plugin. A refused prompt or an invalid part id is not a rollback.
export async function ask(c, event, limit, signal, onAccept) {
  const live = () => !c.retired && !signal?.aborted && limit.left() > 0;
  const boundary = event[0] === "prompt" || event[0] === "after";
  if (!live() || (boundary && !limit.current?.())) return null;
  const generation = c.generation;
  const change = renewal(c, generation, live, limit.current);
  const options = {
    startedMs: limit.startedMs,
    by: limit.by,
    generation,
    signal,
    renew: boundary ? change.renew : undefined,
  };
  const phase = event[0] === "wait" ? "wait" : "prepare";
  const result = await c.call(phase, limit, (client) => client.prepare(event, options));
  if (result?.kind !== "answer") return null;
  const accept = live() && change.matches(result);
  if (accept && generation === null) c.generation = result.generation;
  if (accept) onAccept?.(result.answer);
  if (result.vote) await result.vote(accept);
  return accept && !c.retired && c.generation === result.generation ? result.answer : null;
}

export async function register(c, limit) {
  const origin = ["register"];
  const opened = await c.call("open", limit, (client) => client.open(origin, { by: limit.by }));
  if (opened?.kind !== "opened") return null;
  c.opened = true;
  c.generation = opened.generation;
  const result = await ask(c, origin, limit);
  c.registered = result?.[1] === true;
  return c.registered ? result : null;
}
