// Installed in the temporary server's plugin directory, never in the user's.
import { appendFileSync, existsSync, writeFileSync } from "node:fs";

const { shims, binding, home, scenario } = JSON.parse(process.env.PROBE);
const { squealPlugin } = await import(`${shims}/opencode/index.mjs`);
const { createClient } = await import(`${shims}/client/index.mjs`);
const log = (...row) => appendFileSync(`${home}/events`, `${JSON.stringify(row)}\n`);
const failure = (s) => typeof s === "string" && s.includes("PASS -> FAIL");

export default async function install(input) {
  const { directory, worktree } = input;
  const sdk = input.client.session;
  const echo = Promise.withResolvers();
  const rejection = Promise.withResolvers();
  let first = true;
  async function abort(id) {
    while (!existsSync(`${home}/active.done`)) await Bun.sleep(5);
    const result = await sdk.abort({ path: { id } });
    log("abort", result.data, result.response?.status);
    writeFileSync(`${home}/released`, "");
  }
  let sent;
  let idle;
  const elapsed = () => Math.round((performance.now() - idle) * 1000);
  function client(pins) {
    const socket = createClient(pins);
    return {
      ...socket,
      async prepare(event, options) {
        const [tag] = event;
        // After a timing miss, snapshot debt before any fallback wait can pay it.
        if (tag === "wait" && scenario === "timing") {
          while (!existsSync(`${home}/heard.done`) && !options.signal.aborted) await Bun.sleep(5);
        }
        const entry = elapsed();
        const result = await socket.prepare(event, options);
        log(
          "reply",
          tag,
          !!result.vote,
          failure(result.answer?.[1]),
          entry,
          elapsed(),
          options.by - options.startedMs,
          result.kind,
        );
        const vote = result.vote;
        if (!vote) return result;
        const pause = async () => {
          log("blocked");
          await new Promise((done) =>
            options.signal.addEventListener("abort", done, { once: true }),
          );
          log("cancelled");
        };
        if (tag === "wait" && scenario === "before") await pause();
        return {
          ...result,
          async vote(ok) {
            const ack = await vote(ok);
            log("vote", tag, ok, ack.kind, ack.accepted, elapsed());
            if (tag === "wait" && scenario === "after") await pause();
            return ack;
          },
        };
      },
    };
  }
  const session = {
    get: (args) => sdk.get(args),
    async promptAsync(request) {
      sent = request.body.parts[0].text;
      if (scenario === "timing") {
        request.signal.addEventListener("abort", () => log("deadline", elapsed()));
      }
      if (scenario !== "refuse") {
        const result = await sdk.promptAsync(request);
        log("sdk", elapsed(), !result.error, failure(sent), request.signal.aborted);
        if (scenario === "timing") return result;
        if (scenario === "early") await echo.promise;
      }
      // A real rejected SDK response. In the echo cases substitute it for
      // the successful response, as if the first acknowledgement were lost.
      const bad = await sdk.promptAsync({ ...request, body: { parts: null } });
      log("reject", bad.response?.status, !!bad.error);
      request.signal.addEventListener("abort", () => {
        log("aborted");
        rejection.resolve();
      });
      return bad;
    },
  };
  const hooks = await squealPlugin({ directory, worktree, binding, client, bin: home })({
    directory,
    worktree,
    client: { session },
  });
  return {
    ...hooks,
    async event(arg) {
      if (arg.event.type === "session.error") log("error", arg.event.properties.error?.name);
      if (arg.event.type !== "session.idle") return hooks.event(arg);
      idle ??= performance.now();
      await hooks.event(arg);
      log("idle", elapsed());
    },
    async "chat.message"(arg, out) {
      const exact = sent !== undefined && out.parts.some((p) => p.text === sent);
      if (exact && scenario === "late") await rejection.promise;
      await hooks["chat.message"](arg, out);
      log(
        "chat",
        arg.sessionID,
        exact,
        out.parts.filter((p) => p.synthetic && failure(p.text)).length,
      );
      if (first && scenario !== "timing") void abort(arg.sessionID);
      first = false;
      if (exact) echo.resolve();
    },
  };
}
