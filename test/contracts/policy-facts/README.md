# Policy facts contract (spec 032, row 032-15)

`facts.jsonl` pins what the status sections read of a worktree's policy: the facts `squeal_states::PolicyView` exposes, as TypeScript's functions compute them from `squeal.config.json` and the root. TypeScript generates it from the real functions (`policyFacts` in `../status-states/facts.ts`); `policy-facts.test.ts` fails when it drifts. Rust computes the same facts in `squeal-policy` (`facts.rs`, `groups.rs`, `runners.rs`, `glob_match.rs`) and adapts them to `PolicyView` in `squeal-states` (`src/policy_facts.rs`); `rust/crates/squeal-states/tests/policy_facts.rs` must reproduce every line through `PolicyView`.

Regenerate after a deliberate change to one of these functions, in that change's own commit:

```sh
pnpm exec tsx test/contracts/policy-facts/generate.ts --write
```

Then, from `rust/`: `cargo test -p squeal-states --test policy_facts`.

## A line

```json
{"kind":"facts","name":"<case>","input":{"files":{...},"refs":[...]},"output":{...}}
```

`kind` is always `facts`; the Rust test fails on any other. `input.files` holds the files at the case's root that the facts read (`root-files.ts`): `squeal.config.json`, `package.json` and every name starting with `vite`, each as its text, or `null` for a directory. `input.refs` are the test files asked about, `{ project, path }`. The Rust test writes the files into a temporary root, reads its policy with `squeal_policy::load_policy` and computes the facts. A value of the wrong type fails the decoder.

## Facts

| Output key | TypeScript | Rust (`squeal_policy::facts::PolicyFacts`) |
|---|---|---|
| `checks` | `policy.checks.length > 0` | `checks` |
| `slow` | `slowPolicyView(policy)` without `isSlow` (`src/core/state/slow.ts`): `slowGlobs` (`src/core/slow/classify.ts`), `stopSlowWaitMs` (`src/core/slow/stop-wait.ts`), `Math.max(1, stop.maxHolds)`, `slow.trigger === "idle"` | `slow`, `SlowView` |
| `groups` | `groupView(policy).groups` (`src/core/scheduler/slow.ts`) over `resolveGroups` and `defaultGroups` (`src/core/daemon/check-groups.ts`), without limits and description | `groups`, `ResolvedGroup` (`groups.rs`) |
| `files[].group` | `groupView(policy).of(ref).name`: `groupOf`, `selects`, `runnerOf` | `group_of`, `owner_of` |
| `files[].slow` | `slowPolicyView(policy)?.isSlow(ref) ?? false`: `slowFiles` with no `checks`, else the default `slow` group owns it | `is_slow` |
| `stopWaitBoundMs` | `stopWaitBoundMs(policy)` | `stop_wait_bound_ms` |
| `slowMaxParallel` | `policy.slow.maxParallel` | `slow_max_parallel` |
| `listingRunners` | `runsVitest(root, policy)` (`src/core/daemon/runner.ts`, `vitestDetected`) then `listedKinds(policy)` but Jest (`src/core/types/runner-kinds.ts`) | `listing_runners`; `squeal_policy::status::vitest_detected` |
| `onStart`, `timeoutMs`, `slowTrigger` | `policy.baseline.onStart`, `policy.runner.timeoutMs`, `policy.slow.trigger` | `baseline_on_start`, `runner_timeout_ms`, `slow_trigger` |
| `runnerKinds` | `kindOfProject(policy, project)` | `runner_kind`, `Kind` (`runners.rs`) |

## Glob matching

TypeScript tests a path with `new RegExp("^" + source + "$", "s")`, no `u` flag (`globToRegExp`, `createInputMatcher` in `src/core/keys/glob.ts`). Rust does not run a regular-expression engine. `squeal-policy/src/glob.rs` ports the compiler to the same source as a tree of nodes (a code unit, `[^/]*`, `[^/]`, `.+`, `(?:.+/)?`, a class, an alternation), which renders the source for the problem texts row 032-11 pins and builds a Thompson automaton (`glob_match.rs`) run over the path's UTF-16 code units. So:

- every atom reads one code unit: `?` does not match an astral character and `??` does; a class of an astral character is the class of its two surrogates; `.` reads any unit, a newline too (`s`);
- each class is read as irregexp reads its source without the `u` flag (`class_ranges`): a leading `^` negates, so a glob's `[^x]` negates as `[!x]` does but without leaving `/` out, and `[^]` matches any unit; `-` between two atoms makes a range, first or last it is itself; the only escapes are `\\` and `\]`;
- the source has no back-reference or look-around, so whether it matches does not depend on the order a backtracking engine tries it in: the automaton answers what irregexp answers. Its unit tests (`glob_match.rs`) pin answers of Node 26.13.0, lone surrogates in the path included;
- a list with `!` globs lets the last matching glob decide (spec 018 D35). The fields the facts read (`slow.include`, `checks[].tests`) take no `!` glob; the matcher supports it for `inputs`.

## Cases

| Case | What it holds |
|---|---|
| `no-config` | no `squeal.config.json`: the defaults, Vitest run because no other runner is listed |
| `no-checks-slow-include` | slow files by `slow.include` with no `checks`; a path that is a glob's directory only |
| `slow-by-project-every-kind` | `nodeTest` (one slow, with `cwd`), `pytest` (one slow, `include` above and with `./`), `jest` and Vitest projects; `stop.requireSlowSuite` with `slowWaitMs` past the cap; Vitest in `package.json` |
| `checks-groups` | test groups by runner, project and `tests`, `after`, every `at` with `stop` requiring, a fractional `quietMs`, a lint group; files one group selects, two (the first wins), none, a slow-marked file a configured group owns, and one the default `slow` group owns by project |
| `idle-requires-slow-suite` | `slow.trigger: "idle"` with the slow suite required: `slow` at `stop`; `stop.maxHolds` and `runner.timeoutMs` of `1e20`, `slowWaitMs` 4.5, `lookup-then-run-missing` |
| `idle-pauses-only` | `idle` without it: `slow` at `pause`; `slowWaitMs` of `-0` (bound `0`), `runner.timeoutMs` `null` |
| `continuous-requires-slow-suite` | `continuous` with the slow suite required: `slow` at `edit`, `stopRequires`, `slowWaitMs` 0, `slow.quietMs` 0.25 |
| `node-test-only-vitest-not-detected` | `nodeTest` alone, a `vite` dependency and a `vite.config.json`, neither Vitest's: no Vitest |
| `node-test-vitest-config-mts` | `nodeTest` and `pytest` with a `vitest.workspace.mts`: Vitest detected |
| `node-test-vitest-config-directory` | a directory named `vite.config.cjs` is a config; a `package.json` that is not JSON |
| `jest-only` | Jest alone and no Vitest detected: no listing runner |
| `globs-classes-and-escapes` | classes, `[!...]` (never `/`), `[^...]` (`/` too), ranges, `-` last, `]` first, `\`, `.`, `(`, `+`, `$` and nested braces as literals, `?` against an astral and a BMP character, a class of an astral character, `./`, `**` around a dot directory, a newline in a path |
| `globs-lone-surrogates` | globs and a project name holding lone surrogates: the project never equals a well-formed name |
| `checks-bad-glob-left-out` | a group whose glob does not compile and one `after` it, both left out by the loader |

Project names in the cases are never integer-like: `runnerKinds` is built with `Object.fromEntries`, which orders such keys first; the Rust test keeps insertion order.

## Left to row 032-08

- `PolicyFacts::read(root)` reads `squeal.config.json` at each worktree root once per `status` read; 032-08 builds one per root `Inputs::policy` returns, as `snapshot()` does through `readPolicy`.
- A root whose policy cannot be computed (a glob that does not compile, which a settled policy never holds) is an error here; 032-08 decides how `status` prints it, as TypeScript would throw.
- Lint groups resolve to `select: "lint"` without their tools: no fact reads which tools a lint group owns.
