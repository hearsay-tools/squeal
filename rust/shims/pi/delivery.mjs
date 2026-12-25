// The resolver and the write gate share the callback's deadline. A resolver
// that ignores cancellation must not be able to resume a timed-out operation.
function bounded(ms, parent, background, work) {
  const startedMs = Date.now();
  const by = startedMs + ms;
  const end = performance.now() + ms;
  const clock = new AbortController();
  const signal = clock.signal;
  const live = () => !signal.aborted && Date.now() < by && performance.now() < end;
  if (parent?.aborted || !live()) return Promise.resolve();
  const abort = () => clock.abort();
  parent?.addEventListener("abort", abort, { once: true });
  const timer = setTimeout(abort, ms);
  if (background) timer.unref();
  const stopped = new Promise((resolve) => {
    signal.addEventListener("abort", () => resolve(), { once: true });
  });
  return Promise.race([stopped, work({ startedMs, by, signal, live })])
    .catch(() => undefined) // Pi treats an unavailable binding or a lost answer as silence.
    .finally(() => {
      // A sent vote keeps its original client deadline even during shutdown.
      parent?.removeEventListener("abort", abort);
      clearTimeout(timer);
    });
}

// One lane per Pi session, local to this extension instance. The host has
// its answer immediately. The next request waits for the sent verdict, not
// forever: like TS daemon-writer's write request, allow at most one second.
export function delivery(session, resolve, client, disposed) {
  let tail = Promise.resolve();
  let location;
  let generation = null;
  let handed = null;
  let turn = 0;
  // The kind of the last binding the owner gave. A history binding answers
  // its one wait at once, so the extension does not re-arm it (032-385).
  let historic = false;

  async function bind(phase, cwd, { by, signal, live }, paired) {
    const facts = await resolve({ session, cwd, phase, by, signal });
    if (!facts || !live()) return;
    const pins = { ...facts, harness: "pi", agent: "main", session };
    if (paired && paired.server !== pins.server) return;
    const connection = client(pins);
    location ??= { root: pins.root, clone: pins.clone };
    if (location.root !== pins.root || location.clone !== pins.clone) return;
    if (phase !== "end") historic = !!connection.history;
    return { connection, server: pins.server };
  }

  // Once more only if the first send was proven unsent, after one resolve
  // in the same budget. Never after a write, never a vote or poll.
  async function retried(phase, cwd, budget, paired, call) {
    const first = await bind(phase, cwd, budget, paired);
    if (!first || !budget.live()) return;
    const result = await call(first);
    if (result?.kind !== "unsent" || !budget.live()) return result;
    const next = await bind(phase, cwd, budget, paired);
    if (next && budget.live()) return call(next);
  }

  async function open(cwd, current, event, budget) {
    let server;
    const opened = await retried("open", cwd, budget, null, (lifecycle) => {
      if (!current()) return;
      server = lifecycle.server;
      return lifecycle.connection.open(event, { by: budget.by, signal: budget.signal });
    });
    if (!budget.live() || !opened) return;
    if (opened.kind !== "opened" && opened.kind !== "kept") return;
    generation = opened.generation;
    if (!current()) return;
    // Pair only this call. Retain the pin, not the disposition, for the next event.
    return { server, kept: opened.kind === "kept" ? generation : null };
  }

  async function prepare(engine, event, budget, current, epoch, paired) {
    const pin = generation;
    const eligible = event[0] === "run" || event[0] === "boundary";
    const live = () => !disposed.aborted && epoch === turn && budget.live() && current();
    if (eligible && !live()) return;
    let renewed;
    const result = await engine.connection.prepare(event, {
      by: budget.by,
      signal: budget.signal,
      startedMs: budget.startedMs,
      generation: pin,
      handed,
      kept: paired?.kept ?? null,
      renew(prior, next) {
        if (
          !eligible ||
          !live() ||
          handed !== null ||
          pin === null ||
          prior !== pin ||
          generation !== pin
        )
          return false;
        generation = next;
        renewed = next;
        return true;
      },
    });
    if (result.kind === "unsent") return result;
    if (result.kind !== "answer" || !budget.live()) return;
    if (renewed !== undefined) {
      if (
        result.renewedFrom !== pin ||
        result.generation !== renewed ||
        generation !== renewed ||
        result.registration !== "included" ||
        !result.vote ||
        !live()
      )
        return;
    } else if (
      result.renewedFrom !== undefined ||
      generation !== pin ||
      (pin !== null && result.generation !== pin)
    )
      return;
    return result;
  }

  function ask({ cwd, current }, event, accept, cancel = disposed) {
    // A newer run may already be queued behind this request's receipt.
    if (event[0] === "run") turn++;
    const epoch = turn;
    const previous = tail;
    const background = event[0] === "wait";
    let sent;
    const response = bounded(background ? event[1] : 2000, cancel, background, async (budget) => {
      await previous;
      if (!budget.live() || !current()) return;
      let paired;
      if (event[0] === "start") {
        paired = await open(cwd, current, event, budget);
        if (!paired) return;
      }
      const result = await retried("prepare", cwd, budget, paired, (engine) =>
        current() ? prepare(engine, event, budget, current, epoch, paired) : undefined,
      );
      if (result?.kind !== "answer" || !budget.live()) return;

      // Only a validated answer can supply the next pin. No parsing mixed
      // news and no inference about header clearance from a verdict reply.
      let accepted = false;
      try {
        if (!current() || (result.renewedFrom !== undefined && epoch !== turn)) return;
        generation ??= result.generation;
        if (result.registration === "cleared") handed = null;
        const output = accept(result.answer);
        if (!budget.live()) return;
        accepted = true;
        if (result.registration === "included") handed = generation;
        return output;
      } finally {
        if (result.vote) {
          sent = bounded(1000, null, true, async () => result.vote(accepted));
        }
      }
    });
    // A cancelled queued wait cannot let a later prompt bypass a prior vote.
    tail = Promise.all([previous, response.then(() => sent)]).then(() => {});
    return response;
  }

  function end(cwd) {
    if (!generation) return;
    return bounded(3000, null, false, async (budget) => {
      await tail;
      if (!budget.live()) return;
      await retried("end", cwd, budget, null, (lifecycle) =>
        lifecycle.connection.end("endSession", {
          by: budget.by,
          signal: budget.signal,
          generation,
        }),
      );
    });
  }
  return { ask, end, historic: () => historic, opened: () => generation !== null };
}
