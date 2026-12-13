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

  async function bind(phase, cwd, { by, signal, live }) {
    const facts = await resolve({ session, cwd, phase, by, signal });
    if (!facts || !live()) return;
    const pins = { ...facts, harness: "pi", agent: "main", session };
    const connection = client(pins);
    location ??= { root: pins.root, clone: pins.clone };
    if (location.root !== pins.root || location.clone !== pins.clone) return;
    return connection;
  }

  async function open(cwd, current, event, budget) {
    const lifecycle = await bind("open", cwd, budget);
    if (!lifecycle || !budget.live() || !current()) return false;
    const opened = await lifecycle.open(event, { by: budget.by, signal: budget.signal });
    if (opened.kind !== "opened" || !budget.live()) return false;
    generation = opened.generation;
    return current();
  }

  function ask({ cwd, current }, event, accept, cancel = disposed) {
    const previous = tail;
    const background = event[0] === "wait";
    let sent;
    const response = bounded(background ? event[1] : 2000, cancel, background, async (budget) => {
      await previous;
      if (!budget.live() || !current()) return;
      const { by, signal, startedMs } = budget;
      if (event[0] === "start" && !(await open(cwd, current, event, budget))) return;
      const engine = await bind("prepare", cwd, budget);
      if (!engine || !budget.live() || !current()) return;
      const pin = generation;
      const result = await engine.prepare(event, {
        by,
        signal,
        startedMs,
        generation: pin,
        handed,
      });
      if (result.kind !== "answer" || !budget.live() || generation !== pin) return;

      // Only a validated answer can supply the next pin. No parsing mixed
      // news and no inference about header clearance from a verdict reply.
      let accepted = false;
      try {
        if (!current()) return;
        generation = result.generation;
        if (generation !== pin || result.registration === "cleared") handed = null;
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
      const lifecycle = await bind("end", cwd, budget);
      if (lifecycle && budget.live())
        await lifecycle.end("endSession", { by: budget.by, signal: budget.signal, generation });
    });
  }
  return { ask, end };
}
