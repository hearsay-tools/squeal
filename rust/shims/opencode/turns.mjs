import { ask, deadline, within } from "./session.mjs";

// During disposal OpenCode can route input to a newly evaluated instance
// before storing it. Count arrivals synchronously, including failed lookups.
const key = Symbol.for("squeal.opencode.arrivals");
globalThis[key] ??= new Map();
const arrivals = globalThis[key];
const count = (id) => arrivals.get(id) ?? 0;
export const arrived = (id) => arrivals.set(id, count(id) + 1);
const text = (part) => (part?.type === "text" && typeof part.text === "string" ? part.text : null);
export const stored = (parts) =>
  parts.length > 0 && parts.every((p) => p?.synthetic === true && text(p)?.startsWith("SQUEAL · "));

const WAIT_MS = 3540000;

export function turns(host) {
  const all = new Map();
  let stopping = null;

  function turnOf(id) {
    if (!all.has(id))
      all.set(id, { epoch: 0, held: [], own: null, open: false, continued: false, aborted: false });
    return all.get(id);
  }

  function cancel(turn) {
    turn.waiter?.abort();
    turn.waiter = null;
  }

  function message(id, last, parts) {
    const turn = turnOf(id);
    turn.open = true;
    turn.epoch++;
    turn.last = last;
    // A verdict may already have reached the writer. Take possession before
    // aborting the ACK read, never by asking for the same report again.
    if (turn.wake) turn.held.push(turn.wake);
    turn.wake = null;
    cancel(turn);
    if (turn.own !== null && parts.some((p) => text(p) === turn.own)) {
      turn.held = turn.held.filter((held) => held.news !== turn.own);
      turn.own = null;
      return;
    }
    turn.continued = false;
    turn.aborted = false;
  }

  function aborted(id) {
    const turn = turnOf(id);
    turn.aborted = true;
    turn.epoch++;
  }

  function join(c, delta) {
    if (c.agent !== "main") return delta;
    const turn = all.get(c.session);
    if (!turn?.held.length) return delta;
    const due = turn.held.filter((item) => item.generation === c.generation);
    turn.held = [];
    if (!due.length) return delta;
    const held = due.map((item) => item.news).join("\n\n");
    return delta === null ? held : `${held}\n\n${delta}`;
  }

  async function latest(id, turn, limit) {
    const result = await within(limit, (signal) =>
      host.messages({ path: { id }, query: { limit: 1 }, signal }),
    );
    const info = result?.data?.at(-1)?.info;
    return (
      turn.last != null &&
      (info?.id === turn.last || (info?.role === "assistant" && info.parentID === turn.last))
    );
  }

  async function say(c, turn, epoch, news, limit) {
    const { session: id, generation } = c;
    const store = stopping !== null;
    if (store) limit = stopping;
    const live = () => all.get(id) === turn && turn.epoch === epoch && c.generation === generation;
    if (
      !live() ||
      limit.left() <= 0 ||
      (store && (!(await latest(id, turn, limit)) || count(id) !== turn.arrivals || !live()))
    ) {
      turn.held.push({ news, generation });
      return false;
    }
    // Set these before sending: the echo can precede the SDK response.
    turn.continued = true;
    turn.own = news;
    const path = { id };
    const part = { type: "text", text: news };
    const accepted = await within(limit, (signal) =>
      store
        ? host.prompt({
            path,
            body: { parts: [{ ...part, synthetic: true }], noReply: true },
            signal,
          })
        : host.promptAsync({ path, body: { parts: [part] }, signal }),
    );
    if (accepted !== null) return true;
    if (turn.own === news) turn.held.push({ news, generation });
    return false;
  }

  // One controller covers both the in-flight wait and each re-arm pause.
  async function wait(c, turn, epoch) {
    cancel(turn);
    const waiter = new AbortController();
    turn.waiter = waiter;
    const { signal } = waiter;
    for (let attempt = 0; attempt <= 3; attempt++) {
      // A history binding answers its one wait at once: no re-arm I/O (032-385).
      if (attempt && c.historic?.()) break;
      if (attempt) {
        await new Promise((resolve) => {
          const timer = setTimeout(resolve, 1000);
          timer.unref();
          signal.addEventListener(
            "abort",
            () => {
              clearTimeout(timer);
              resolve();
            },
            { once: true },
          );
        });
      }
      if (signal.aborted) return;
      const limit = deadline(WAIT_MS);
      const answer = await ask(c, ["wait", WAIT_MS], limit, signal, ([, news]) => {
        if (news !== null) turn.wake = { news, generation: c.generation };
      });
      if (signal.aborted) return;
      turn.wake = null;
      const news = answer?.[1];
      if (news != null) {
        turn.waiter = null;
        await say(c, turn, epoch, news, deadline());
        return;
      }
      if (limit.left() <= 0) break;
    }
    turn.waiter = null;
  }

  async function idle(c, limit, arrivalsAtIdle) {
    const id = c.session;
    const turn = all.get(id);
    if (!turn?.open) return;
    turn.open = false;
    turn.arrivals = arrivalsAtIdle;
    const { epoch } = turn;
    if (turn.aborted || turn.continued) {
      turn.aborted = false;
      await ask(c, ["endTurn", turn.continued], limit);
    } else {
      const news = (await ask(c, ["stop", false, false], limit))?.[1];
      if (news != null && (await say(c, turn, epoch, news, limit))) return;
    }
    if (!stopping && all.get(id) === turn && turn.epoch === epoch) void wait(c, turn, epoch);
  }

  return {
    message,
    aborted,
    join,
    idle,
    count,
    forget(id) {
      const turn = all.get(id);
      if (turn) cancel(turn);
      all.delete(id);
    },
    stop(limit) {
      stopping = limit;
      for (const turn of all.values()) cancel(turn);
    },
  };
}
