# Card 6, wave 2: one RPC adapter, one stopping guard, one socket table (rows 011-454 to 011-456)

Coordinator eca68fd1 (lane B), 2026-11-30. Design: `specifications/011-core/research/request-bridge.md` ("The modules", "Coordinator's calls", "Counts that must move"). Rows in `docs/board/active/011-core.md`, heading "Card 6". Your baseline holds row 011-453: `src/core/daemon/requests-port.ts` (`DaemonRequests`, `PORT_METHODS`, `DeskLifecycle`) and `test/daemon/requests-port.test.ts`, the table that pins what every request answers on both transports today. That table must pass unchanged at the end of each row: it is your proof of no behaviour change. Three rows run in parallel. Workers: `--backend antigravity --model gemini-4-neon --effort high`.

Rules for all three: read `CLAUDE.md`, `docs/styleguide.md`, the design and your row; use /worker; test first; never the full suite; `timeout 600 pnpm exec vitest run <paths>`; `squeal status --wait 60000 <changed paths>` before you finish and report it; `pnpm run lint`, `pnpm run typecheck`; no `pnpm run build`, nothing under `plugins/`; no behaviour change (stop and report if a step needs one); commit with `row 011-NNN` in the subject; final message: changes, done-when evidence, open decisions.

## 011-454: one RPC adapter (slice)

- First edit: `test/daemon/requests-rpc.test.ts` for `rpcClient` and `rpcServer` as the design types them (progress slots, a call with no id, a missing method, a synchronous throw). Then `src/core/daemon/requests-rpc.ts`.
- Then move the worker side (`front-desk.ts`: the 9 pending maps become the client's one) and the main side (`desk.ts`: the 7 posts at 325-426 and `relay` become the server) onto it; `desk-messages.ts` keeps `bind`, `phase`, `commit-state`, `main-step`, `close` and the RPC pair. Keep the drifted run-all text through `LEGACY_STRING_ERROR = ["requestFullSuite"]` in `requests-rpc.ts` (row 011-457 removes it). `onWriteWait` keeps working: either through the design's `onCallWait` recorded for `requestWrite` only, or as today; pick the smaller change and say which.
- Owns: `requests-rpc.ts` and its test, `front-desk.ts`, `desk.ts` (not its `DeskEvents` line), `desk-messages.ts`, and in `daemon.ts` only the `onWriteWait`/`onCallWait` wiring. Leave alone: `handlers.ts`, `protocol.ts`, `requests-port.ts`, the request methods of `daemon.ts`.
- Done when: the row's done-when.

## 011-455: the stopping guard written once (slice)

- First edit: `test/daemon/request-stopping.test.ts` for `running()` as the design types it (refuse, skip, answer, `awaitStart: false`), and a `@ts-expect-error` case for an ask with no rule. Then `src/core/daemon/running.ts`.
- Then in `daemon.ts` (request methods about 1546-1780, and the timer callbacks at about 753-810): `#scheduling()` holds the one copy of `this.#loop === null || this.#phase === "stopping"`; each request method's stopping answer is declared as the design's table says (run-all, run-slow, run-group, sync refuse; retry, promote, focus, the CI import skip; hold answers from the store without awaiting the start, resume calls hold; remote-sleep, write, import, keep, commit ask ungated with a reason comment; keep stays outside `watch`, with its reason). Every call into the scheduler keeps its method and arguments character for character: before you commit, `git diff` every line that calls `loop.` or `this.#loop` and confirm only the surrounding guard moved.
- Owns: `running.ts` and its test, `daemon.ts` request methods and timer guards. Leave alone: `daemon.ts` 1180-1300 (card 10's runner sets), `desk.ts`, `front-desk.ts`, `handlers.ts`, `protocol.ts`.
- Done when: the row's done-when (`grep -c 'this.#loop === null' src/core/daemon/daemon.ts` is 1).

## 011-456: the socket's request table (slice)

- First edit: a test that a `DaemonRequest` type with no entry in `SOCKET_REQUESTS` fails typecheck (`@ts-expect-error`), and that `parseRequest` and the line limit answer as today for every type (add cases to `test/daemon/protocol*.test.ts` or a new `test/daemon/socket-requests.test.ts`). Then `src/core/daemon/socket-requests.ts` as the design types it, with builders that own `MAX_REQUESTS` and today's order (stopping check, capability check, activity, remember, call).
- Then `handlers.ts` dispatches through the table with no per-type `case`, and `protocol.ts` parses from it and takes the 32 MiB limit from entries marked `longLine` (write, keep, commit-ask). `WriteDesk`, `RequestDesk`, `CommitDesk` and ping stay their own sessions.
- Owns: `socket-requests.ts` and its test, `handlers.ts`, `protocol.ts`, `write-protocol.ts` if needed. Leave alone: `desk.ts`, `front-desk.ts`, `desk-messages.ts`, `daemon.ts`, `requests-port.ts`, `src/core/types/daemon.ts` (types stay as they are).
- Done when: the row's done-when.
