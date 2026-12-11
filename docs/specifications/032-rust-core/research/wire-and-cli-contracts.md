# Wire and CLI contracts (spec 032 research)

Researcher, 2026-12-11. Source read at `9793c268d6` (`git rev-parse HEAD`). Installed CLI 0.1.796 run read-only in this worktree (Node v26.13.0, load 14 to 21 on 16 vCPUs). Rust 1.99.1 and `serde_json` 1.0.151 for one probe, built offline outside the repository. No daemon socket was opened. Probes: `probes/wire-and-cli-contracts/` (throwaway).

## Questions answered

| # | Question | Answer in one line | Tag |
|---|---|---|---|
| 1 | Runner-host protocol | JSON lines with a `\u0001squeal-runner-host ` marker over the host's stdin and stdout. 20 methods, 2 notices, 7 events. `protocol: 1` never changed; the real gate is an exact Squeal version string match. | read in source code |
| 2 | Daemon socket and hooks | Per-worktree `squeal-<sha256(realpath root)[0..16]>.sock`. One JSON line in, one out, then close. About 30 request types, replies carry `schemaVersion: 1`. Hooks are Node bundles that read the store directly and use the socket only for ping, step-down, stop, nudge, run-slow and the write lease. | verified by experiment (path), read in source code (rest) |
| 3 | What `status`, `ps`, `impact`, `code` read | Only pathless `status --json` and pathless `code --json` answer from the stores alone. `status <path>` and `code <path>` ask a live daemon to sync. `status --at` keys a checkout. `ps` reads `/proc`. `impact` runs `es-module-lexer` and glob matching. | read in source code, shapes captured by experiment |
| 4 | How black-box suites start the CLI | Every helper hard-codes `process.execPath` before a script. No `SQUEAL_BIN`. 173 test files call `main()` in-process, which a binary cannot replace. Only 8 subprocess calls run `status`. | read in source code |
| 5 | Slice 1 scope | `squeal status --json` and `squeal code --json`, pathless, from the stores with no socket. Parity is byte-identical stdout and exit code on fixture stores with a pinned clock. | inferred from 1 to 4 |

## 1. Runner-host protocol

**Framing** (read in source code). Each frame is `MARKER + JSON.stringify(msg) + "\n"`, `MARKER = "\u0001squeal-runner-host "` (`src/core/runner-host/protocol.ts:21,218-220`). Text before the marker on a line is ignored, and lines without it are skipped (`protocol.ts:226-229`). The daemon writes to the host's stdin. The host writes frames only to stdout and moves every other stdout write to stderr (`src/cli/runner-host.ts:202-208`). stderr is free text; the daemon keeps its last 2000 characters (`channel.ts:83`). There is no back-pressure, and `LineReader` buffers without a limit (`protocol.ts:238-257`).

**Version** (read in source code). `RUNNER_HOST_PROTOCOL = 1` (`protocol.ts:18`), unchanged since the protocol landed in `68a196219f` (row 021-11). The host refuses a `start` unless `protocol` and `version` (the Squeal version string) both equal its own (`host.ts:178-182`). The daemon checks only `started.version` (`proxy.ts:201-205`). So any release is a protocol change, and **a Rust daemon must ship and name the exact version of the Node runner-host bundle it starts**. Of the 120 commits since 2026-11-27 under `src/core/runner-host/` and the socket and write protocol files, 4 touched `protocol.ts`.

**Messages.** Requests are `{id, m, a: unknown[]}`, with ids from 1 upward (`connection.ts:78,107`). Replies are `{id, r}` or `{id, e: {message, ends?: true}}`. Events carry `ev` (`connection.ts:196`).

| Kind | Direction | Names |
|---|---|---|
| Methods (`protocol.ts:28-56`) | daemon to host | `start`, `invalidate`, `recheck`, `affected`, `closure`, `enumerate`, `testFiles`, `globalSetups`, `environment`, `run`, `cancel`, `close`. Remote only: `tree`, `write`, `blobs`, `install`, `setup`, `coreEnvironment`, `admit`. Exec: `markDirty`, `sweepDirty`, `envPath` |
| Notices (`protocol.ts:69-71`) | daemon to host | `policy` (`HostPolicy`, sent before a request when it changed), `forced` (`runId`) |
| Events (`protocol.ts:92-104`) | host to daemon | `note`, `optimizer`, `values`, `fileEnded`, `beforeForce`, `coverage` (`WireCoverageRun`, `coverage-wire.ts:18-34`), `alive` |

`start` carries `HostStart{protocol, version, runner, options: HostAdapterOptions, policy: HostPolicy}` (`protocol.ts:113-159`). Its reply is `HostStarted{host{pid, nodeVersion, platform, arch}, adapter{name, adapterVersion, focuses, members}, values, rootStat?}` (`protocol.ts:174-205`). The payloads embed core types from `src/core/types/runner.ts` (`RunOptions` :308, `RunReport` :544, `RunnerClosure` :60, `EnumeratedCheck` :232) and policy types from `src/core/types/policy.ts`. A Rust daemon must emit these TS shapes, including the runner project entries of the resolved policy (`ProcessHostOptions.project`).

**Start** (read in source code). `[nice -n <delta>] <execPath> [--disable-warning=ExperimentalWarning] <execArgv> <cli> runner-host <root> --runner <vitest|node-test|pytest|jest> [--nice N]` (`channel.ts:118-167`), with stdio all pipes (`channel.ts:179`). The env is the daemon's own, with `VITEST_MAX_WORKERS` moved to `SQUEAL_VITEST_MAX_WORKERS` (`channel.ts:176`). cwd is inherited; the host `chdir`s into the root per call (`src/cli/runner-host.ts:149-169`). Deadlines: `start` and calls 300 s, a run with no timeout 1800 s reset by `fileEnded`, `cancel` 60 s, `close` 30 s (`proxy.ts:75-82`). Heartbeat: the run options carry `alive = aliveMs/4` and the host emits `alive` (`proxy.ts:251`, `host.ts:303`). Shutdown: `close`, end stdin, SIGKILL after `closeMs` (`proxy.ts:307-322`).

**Variants** (read in source code). Container: `docker exec --interactive <id> node ... runner-host ...`, same framing, plus a `rootStat` dev and inode check against the daemon's own stat (`container/manager.ts:242-299`). Remote: `ssh -T -o BatchMode=yes <dest> "exec [nice] <node> ... <cache>/squeal/<version>/<cli> runner-host <tree>/root --runner R --tree"`, same framing (`remote/ssh.ts:44-71`, `remote/connect.ts:202-225`). Before `start`, the remote host takes `tree`, `write`s, `setup`, `install` in that order (`connect.ts` `prepareTree`). Remote shapes are in `remote/tree-wire.ts:14-150`. Planned row 018-106 adds declared inputs to the remote run's proved inputs (`docs/board/active/018-ci-and-shared-results.md:46`); it may extend `RemoteRunOptions` or `RemoteRunReply`.

**Existing pins.** `test/runner-host/protocol.test.ts` (marker, chunking, a 16 MB line), `coverage-wire-dedup.test.ts`, `connection-ends.test.ts`, `host-proxy.test.ts` (version refusal), `start-eof.test.ts`, `container/docker-args.test.ts`. No test pins a full message list or the local spawn argv. No golden frame file exists.

## 2. Daemon socket and hooks

**Path** (verified by experiment). Worktree id = `sha256(realpath(worktree root)).hex[0..16]` (`src/core/fs/git-layout.ts:48-57`). The root is the nearest ancestor with a `.git` entry (`git-layout.ts:21-30`). The id computed in Node for this worktree, `14df1e2f85750d36`, equals `status --json`'s `worktreeId`. The socket at `$XDG_RUNTIME_DIR/squeal-14df1e2f85750d36.sock` exists with mode 0600. The directory is `$XDG_RUNTIME_DIR` when set and absolute, else `/tmp/squeal-<uid>`; above 103 bytes, the path falls back to `/tmp/squeal-<uid>/` (`src/core/daemon/paths.ts:14-41`). A client first tries the socket recorded in the store while its heartbeat is fresh (`ensure.ts:96-110`).

**Framing** (read in source code). One JSON request line, one reply line, then the server ends the connection (`server.ts:103-134`). The limit is 64 KiB, or 32 MiB for `write`, `keep` and `commit-ask`. These are found by the prefix `{"type":"<t>",`, so **`type` must be the first key** (`protocol.ts:5-28`). The idle timeout is 2 s (`server.ts:16`). Hooks wait 100 ms and the CLI 2 s (`types/daemon.ts:52`, `cli/daemon-access.ts:9`). Replies carry `schemaVersion: 1, ok`. Asynchronous asks return a `requestId` and are polled with `<type>-status`.

**Requests** (`src/core/daemon/socket-requests.ts`, read in source code). Reads: `ping` (`pid, worktreeId, root, squealVersion, phase, startedAt`), `sync` and `sync-status`, `commit-read`, every `*-status`. Mutations: `nudge`, `retry`, `run-all`, `run-slow`, `run-group`, `run-group-paths`, `promote`, `focus`, `stop`, `step-down`, `hold`, `resume`, `lease`, `release`, `write`, `write-status`, `write-cancel`, `import`, `keep`, `commit-ask`, `commit-wake`, `remote-sleep`, `exec-begin`, `exec-end`. The front desk is a worker thread inside each daemon that answers from memory and forwards the rest to the main thread (`front-desk.ts:10-59`). It is not a router between worktrees. `RequestDesk` refuses another worktree's id or another `storeSchema` (`request-desk.ts:61-71`).

**Step-down** (read in source code). A hook pings, then sends `{type:"step-down", version}` only when its version is newer (plain `x.y.z` comparison, `version.ts:64-77`). On `steppingDown` it sends `stop`, then spawns `node <cli> daemon <root> --await-lock 120000` (`harness/shared/ensure.ts:252-320`, `core/daemon/ensure.ts:309-321`). An older daemon answers "unknown request type" and gets `stop`.

**Hooks** (read in source code). Claude Code: `hooks/run [--if-squeal] node dist/<hook>.mjs` for SessionStart, SubagentStart, UserPromptSubmit, PostToolBatch, PreToolUse, Stop, SubagentStop and SessionEnd, plus `waiter.mjs` as `asyncRewake` (`plugins/claude-code/hooks/hooks.json`). Output is `hookSpecificOutput.additionalContext`, `permissionDecision: "deny"` or `{decision:"block"}`, exit 0, or exit 2 for the waiter. Codex: `node dist/<hook>.mjs` for 9 events, output capped at 8000 characters, always exit 0 (`codex/output.ts`). Antigravity: `injectSteps`, `decision: deny|continue`, and silence as empty stdout. Pi: an in-process extension with a worker thread (`pi/extension.ts:194-281`). OpenCode: spawns `node dist/hooks/<kind>.mjs` with one JSON line in and `{"answer":...}` out (`opencode/protocol.ts`). All hooks read `store.sqlite` directly (`harness/shared/context.ts:204`). They use the socket for ping, step-down, stop, nudge and run-slow, and they write through `lease`, `write`, `write-status`, `release` (`delivery/daemon-writer.ts:82-189`). Under ADR 0006 the hooks become the Rust binary and the socket becomes per clone, so this protocol matters for a Rust CLI only before cutover, against TS daemons.

## 3. What each read-only command reads

| Command and mode | Store reads | Other inputs | Daemon socket | Writes | Keys, hashing, graph |
|---|---|---|---|---|---|
| `status --json` | `store.sqlite` read-only (`status/open.ts:171-190`): `worktrees`, `revisions`, `known_states`+`checks`, `test_file_keys`+`test_files`, `meta`, `runs`, `checkpoints`, `results`, `failure_texts`, `consumers`. `code.sqlite` and `lint.sqlite` via `codeStatusOf` and `lintStatusOf` | `squeal.config.json`, `package.json` (`daemon/runner.ts:342`), `.git/HEAD`, refs, `packed-refs` (`status/git-head.ts:22-34`), daemon lock marks, `/proc/<pid>/stat`, `kill(pid,0)`, a take-and-release of the daemon lock database (`presence/marks.ts:183-191`), `os.loadavg` only with pending retries | none | a `logs/cli-<id>.log` line only past 5 s (`status-timing.ts`, `call-timing.ts:12`); with `--json` that record goes to stderr | none |
| `status` (text) | as above, plus `file_hashes` | with no live daemon, spawns `git status --porcelain=v1 -z` and compares `lstat` to the stat cache (`cli/status-stale.ts:126-160`) | none | as above | stat compare only |
| `status <path>` | plus `test_file_closure_paths`, `test_file_imports` | `statSync` of the paths | `sync` with `read:"snapshot"`, polled up to 750 ms (`cli/wait/snapshot.ts:81-94`) | none | stored closures only |
| `status --wait` | polls the store | git blob hash of named paths (`status-stale.ts:219`) | `sync`, `ping`; with paths `promote`, `focus`, `retry` | store writes via `askNamedRun` | blob hash |
| `status --at` | `results` at computed keys | `git rev-parse`, a temporary checkout and install | only with `--run` or `--wait` | temporary checkout | full keying and a fresh walk |
| `ps --json` | raw SQL on each store: `meta`, `worktrees`, `test_file_keys`, `runs`, `checkpoints`, `consumers` (`ps/work.ts:177-304`), opened read-only or `immutable` (`work.ts:113-133`) | `/proc` scan sampled twice over 2 s (`ps/snapshot.ts:42`), socket and lock files, permit files, `ss -xle`, `docker ps` (`ps/containers.ts:72`); `--locks` reads `/proc/locks` | none | none | none |
| `impact --json` | `test_file_keys`, `results`, closures, walks, the import graph, observed sets, `file_hashes`, edits, the code store (`reach/read.ts:62-160`) | `squeal.config.json` globs, barrel files lexed by `es-module-lexer` (`reach/modules.ts:3,23`) | none | none | graph walks, glob matching, cut simulation (3477 lines in `src/cli/reach*`, `src/core/reach`) |
| `code --json` | `code.sqlite` `files`, `counts`, `states`; `store.sqlite` `worktrees`, `consumers` for `--changed` and `--told` (`cli/code.ts:165-200`) | with paths, the bytes on disk hashed as a git blob, `sha1` or `sha256` by the stored blob length (`cli/code-report.ts:246`, `core/hash/blob.ts:17-18`) | `sync` only when paths are pending and a daemon lives (`code.ts:239-260`) | none | blob hash with paths |

**Payload versions** (verified by experiment, paths in `probes/.../shapes/`). `status`: `schemaVersion: 1` (`PAYLOAD_SCHEMA_VERSION`, `types/common.ts:47`), 112 key paths in this worktree. `ps`: `v: 1`, 139 paths. `impact`: `v: 3`, 41 paths. `code`: `v: 1`, 32 paths. These versions move rarely, but the shapes move often. Since 2026-11-27, 15 commits touched `types/status.ts`, `status-json.ts`, `ps/shape.ts`, `reach/v3-types.ts` or `code-report.ts`, mostly adding optional fields under the same version.

**Traps for byte parity.**

- **Numbers** (verified by experiment, `probes/.../json-numbers/`). `serde_json` 1.0.151 prints `f64` as `3.0`, `-0.0`, `1e+20`, `1.5e-6`, `1797000653556.0` and `1.152921504606847e+18`. `JSON.stringify` prints `3`, `0`, `100000000000000000000`, `0.0000015`, `1797000653556` and `1152921504606847000`. Strings (`é`, `\u0001`, U+2028, `</`), key order with `preserve_order`, and the 2-space pretty layout of empty `[]` and `{}` came out identical. A Rust writer of these payloads needs integer types wherever TS holds an integer, and an ECMAScript `Number::toString` formatter for real floats (`ps` CPU percentages, `impact` seconds).
- **`mtimeMs`** (verified by experiment, `probes/.../mtime-ms.mjs`). Node's `mtimeMs` equals `sec * 1000 + nsec / 1e6` in doubles for 248 of 248 files tried. `file_hashes.mtime_ms` is `REAL` (`store/schema.ts:49`), and `sameStat` compares with `===` (`hash/stat-cache.ts:17-21`). Rust must use the same formula.
- **`code.sqlite` and `lint.sqlite` are opened read-write by readers** (read in source code). `openCodeStore` runs `switchToWal`, connection pragmas and `migrate` even with `create: false` (`code/store/open.ts:73-89`); lint is the same (`lint/store/open.ts:91-107`). So TS `status` can migrate an older code store. A read-only Rust reader cannot, and must decide what an older code or lint schema prints.
- **The clock.** `daemon.state` (alive or stale from heartbeat age), `holds`, `outstanding`, `unknownTestFiles`, `checkpoint` and ps's `at` depend on `now`. The CLI takes `io.now` in process (`cli/main.ts:461`), but no env var sets it for a subprocess. Existing test-only env vars are named `SQUEAL_TEST_*` (for example `SQUEAL_TEST_SLOW_RECHECK_MS`).

**Cost today** (verified by experiment, load 14). `squeal --version` takes 0.15 to 0.22 s and 82 MB max RSS, which is the launcher plus Node. `status --json` takes 0.23 to 0.30 s and 93 to 97 MB. So about 75% of a status call is process start. A Rust `status` would likely take tens of milliseconds (inferred, not measured).

## 4. How the black-box suites start the CLI

| Helper | Spawns | Files | Calls |
|---|---|---|---|
| `test/daemon/helpers.ts:212` `spawnCli` (`buildCli` :101 builds `dist/cli/index.js`) | `node <cli> ...args` | 39 | 58, of which 4 run `status` |
| `test/e2e/harness.ts:290` `#runCli` and `cli()` | `node --disable-warning=... <plugin>/dist/cli/squeal.mjs` | 24 | 4 `status` |
| `test/e2e/at-commit-kit.ts:130` `squeal()` | `node plugins/claude-code/dist/cli/squeal.mjs` | 3 | n/a |
| `test/integration/wait-daemon.ts:75` | `node --import tsx src/cli/index.ts daemon` | 3 | n/a |
| `test/real-cli/machine.ts:173` | the installed `~/.local/bin/squeal` under user `squeal-e2e` | 4 | 8 |
| `bench/lib.mjs:406` `squealCommand` | `<plugin>/bin/squeal` if present, else `node .../squeal.mjs` | `run-cell.mjs:93`; `session.mjs:62` repeats it | n/a |
| In-process `main()` (`src/cli/main.ts:529`) | no process | 173 | about 120 `main([` calls |

There is no `SQUEAL_BIN` (read in source code). `SQUEAL_CLI` replaces only the script a daemon is spawned from, still under node (`core/daemon/ensure.ts:321,361-368`). A toggle must replace the whole argv prefix at the four spawn sites; `bench` already accepts a launcher with no `node` prefix. Counts are from grep and approximate. The main finding: **the existing black-box tests barely exercise `status`, `code`, `ps` or `impact` as a subprocess**. Their behaviour is pinned in-process (`test/status/`, `test/ps/`, `test/reach/command.test.ts`, `test/code/delivery/code-command.test.ts`), so `SQUEAL_BIN` alone would not prove Slice 1.

**Spec 016's pattern** (read in source code). `Gap {spec, fails[]}` (`test/kit/verdicts.ts:8-17`). `verdictOf` (`verdicts.ts:36-46`) returns FAIL on an error; with no gap, PASS or FAIL; with a gap and no failures, UNEXPECTED PASS; KNOWN when every failed line contains a listed text. `accepted` lets only PASS and KNOWN through (`:49`). Packs declare `known: {K4: C12, K5: C12, K10}` (`test/kit/packs/vitest.ts:137`), and the scenarios are `test/kit/scenarios/k1-flip.ts` to `k10-two-worktrees.ts`. The kit drives a `RunnerAdapter` in process and never spawns the CLI (`test/kit/driver.ts:12-21`). A per-binary gap list can reuse `Gap` and `verdictOf` unchanged: `test/contracts/binary-gaps.ts` maps a test id to a `Gap` per binary, and a wrapper fails an UNEXPECTED PASS (inferred).

## 5. Recommendation: Slice 1

**Scope.**

- **1a:** `squeal --version`, and `squeal code [--json] [--changed|--told]` without paths.
- **1b:** `squeal status --json` without paths, `--wait` or `--at`.
- **Later:**
  - text `status`, which needs `format-status.ts` and the `git status` lead;
  - `code <path>`, which needs blob hashing and a `sync`;
  - `ps --json`, behind a `/proc` root option for tests (TS already has `createProcSource({root})`, `ps/proc.ts:29-41`) and with docker off;
  - `status <path>` and `--wait`, which are socket clients;
  - `impact`, last, after the import graph and glob matching exist in Rust.

None of Slice 1 opens a socket, spawns git or hashes files.

**What the Rust side needs.**

- SQLite read-only on `store.sqlite`, `code.sqlite` and `lint.sqlite`, refusing a newer `user_version`, with a busy retry of `CLI_READ_RETRY_MS = 5000` (`status/open.ts:23`).
- `findWorktreeRoot`, `resolveCommonDir` and `worktreeIdFor`.
- `squeal.config.json` policy parsing, at least `complexity`, `coverage`, `vitest.exclude*` and `shared.ref`.
- `.git/HEAD` and refs.
- The presence rules (`presence/decide.ts`, `views.ts`), including the daemon lock probe.
- An ECMAScript number formatter.
- No key computation. Git blob hashing arrives with `code <path>`.

**Parity.**

- **(a) Fixture stores (the gate).** Byte-identical stdout and identical exit code. A Vitest test builds the stores with today's TS fixtures (`test/status/helpers.ts`, `test/code/helpers.ts`) and runs `main([...], {now})` in process. It then runs `$SQUEAL_BIN` with a pinned clock (`SQUEAL_TEST_NOW_MS`, a new test-only variable) and compares the two outputs. It is skipped without `SQUEAL_BIN` and required in the `rust` CI job.
- **(b) Live stores.** On this repository's live stores, a smoke check: the same comparison with the clock-derived fields named above masked, retried once because a daemon may write between the two reads. It is never a CI gate.
- **(c) Behaviour cases.** `test/status/open-readonly.test.ts` (refuse a write, read a killed writer's WAL, leave an older schema untouched) is ported as Rust tests.

**Contract files.**

- `test/contracts/cli/<case>/` holds the fixture recipe and the expected TS stdout.
- `test/contracts/runner-host/frames.jsonl` holds one golden frame per method, notice and event, generated from the TS types. It is checked by a Vitest round trip through `encodeLine` and `LineReader`, and by `cargo test`.
- `SQUEAL_BIN` goes into one helper that returns an argv prefix, used by `spawnCli`, `#runCli`, `at-commit-kit` `squeal()` and `wait-daemon`. A gap list follows spec 016.

## Open questions for the human

1. Should a Rust reader of an older `code.sqlite` or `lint.sqlite` print "unavailable", where TS `status` would migrate it in place? Or should Slice 1 keep the TS behaviour? Cost: either a visible difference on stores no daemon has opened since an upgrade, or a Rust writer before cutover.
2. Are the `status`, `code`, `ps` and `impact` JSON shapes frozen with the stores until cutover? 15 commits in two weeks changed them. Unfrozen, every such change needs a Rust follow-up row, or the parity case carries a KNOWN gap.
3. May the TS CLI read a test-only clock variable (`SQUEAL_TEST_NOW_MS`), so both binaries can be compared as subprocesses on equal terms? Or should only the Rust binary read it?

## Sources

- Source at `9793c268d6`: `src/core/runner-host/{protocol,channel,connection,host,proxy,coverage-wire}.ts`, `container/`, `remote/`; `src/core/daemon/{paths,server,protocol,socket-requests,front-desk,request-desk,ensure,version}.ts`; `src/harness/*`; `plugins/*/hooks*`; `src/cli/{main,status-*,code,code-report,reach,ps}.ts`; `src/core/status/{snapshot,open}.ts`; `src/core/{code,lint}/store/open.ts`; `src/core/ps/*`; `src/core/reach/read.ts`; `test/daemon/helpers.ts`, `test/e2e/*`, `test/kit/{verdicts,driver}.ts`, `bench/lib.mjs`.
- `docs/decisions/0006-rust-core-rewrite.md`; `docs/specifications/021-remote-store-and-execution/tasks/021-34/design.md`; `docs/board/active/018-ci-and-shared-results.md:46`.
- `serde_json` 1.0.151 (with `zmij` 1.0.23), read and run from the local cargo registry, offline; Rust 1.99.1.
- Probes: `probes/wire-and-cli-contracts/README.md`, `json-numbers/`, `mtime-ms.mjs`, `shapes/*.txt`.
